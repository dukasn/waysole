use crate::palette::PALETTES;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

type PaletteCard = (
    &'static str,
    gtk::glib::WeakRef<gtk::ToggleButton>,
    gtk::glib::WeakRef<gtk::Image>,
);

pub(crate) fn make_palette_grid(
    selected: Option<&str>,
    on_select: impl Fn(&'static str) + 'static,
) -> gtk::FlowBox {
    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_min_children_per_line(1);
    flow.set_max_children_per_line(3);
    flow.set_column_spacing(10);
    flow.set_row_spacing(10);
    flow.set_homogeneous(true);

    let cards: Rc<RefCell<Vec<PaletteCard>>> = Rc::new(RefCell::new(Vec::new()));
    let on_select = Rc::new(on_select);
    for palette in &PALETTES {
        let is_selected = Some(palette.id) == selected;
        let card = gtk::ToggleButton::new();
        card.add_css_class("palette-card");
        card.add_css_class(&format!("palette-card-{}", palette.id));
        card.set_active(is_selected);

        let inner = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title = gtk::Label::new(Some(palette.name));
        title.add_css_class("heading");
        title.set_halign(gtk::Align::Fill);
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_wrap(true);
        title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        title.set_max_width_chars(10);
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.add_css_class("palette-check");
        // Reserve badge space even when the card is not selected.
        check.set_opacity(if is_selected { 1.0 } else { 0.0 });
        top.append(&title);
        top.append(&check);

        let sample = gtk::Label::new(Some("The quick brown\nfox jumps over\nthe lazy dog"));
        sample.add_css_class("monospace");
        sample.add_css_class("palette-sample");
        sample.set_halign(gtk::Align::Start);
        sample.set_justify(gtk::Justification::Left);

        let swatches = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        swatches.set_homogeneous(true);
        for idx in 0..6 {
            let pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            pill.add_css_class("palette-pill");
            pill.add_css_class(&format!("palette-swatch-{}-{idx}", palette.id));
            swatches.append(&pill);
        }

        inner.append(&top);
        inner.append(&sample);
        inner.append(&swatches);
        card.set_child(Some(&inner));
        flow.insert(&card, -1);
        cards
            .borrow_mut()
            .push((palette.id, card.downgrade(), check.downgrade()));

        let cards = cards.clone();
        let on_select = on_select.clone();
        let palette_id = palette.id;
        card.connect_clicked(move |_| {
            for (id, button, badge) in cards.borrow().iter() {
                if let (Some(button), Some(badge)) = (button.upgrade(), badge.upgrade()) {
                    let active = *id == palette_id;
                    button.set_active(active);
                    badge.set_opacity(if active { 1.0 } else { 0.0 });
                }
            }
            on_select(palette_id);
        });
    }

    flow
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a graphical display"]
    fn palette_grid_keeps_one_card_selected() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let selected = Rc::new(RefCell::new(Vec::new()));
        let grid = make_palette_grid(Some("gnome"), {
            let selected = selected.clone();
            move |id| selected.borrow_mut().push(id)
        });
        let card = |index| {
            grid.child_at_index(index)
                .unwrap()
                .child()
                .unwrap()
                .downcast::<gtk::ToggleButton>()
                .unwrap()
        };
        let gnome = card(0);
        let dracula = card(2);
        assert!(gnome.is_active());
        assert!(!dracula.is_active());
        dracula.emit_clicked();
        assert!(!gnome.is_active());
        assert!(dracula.is_active());
        dracula.emit_clicked();
        assert!(dracula.is_active());
        assert_eq!(&*selected.borrow(), &["dracula", "dracula"]);
    }
}
