use gtk::gio;
use gtk::prelude::*;

pub(crate) fn attach_context_menu<W, F>(widget: &W, build_menu: F)
where
    W: IsA<gtk::Widget>,
    F: Fn(&gtk::Widget) -> gtk::PopoverMenu + 'static,
{
    attach_context_menu_at(widget, move |host, _, _| build_menu(host));
}

pub(crate) fn attach_context_menu_at<W, F>(widget: &W, build_menu: F)
where
    W: IsA<gtk::Widget>,
    F: Fn(&gtk::Widget, f64, f64) -> gtk::PopoverMenu + 'static,
{
    let gesture = gtk::GestureClick::builder().button(3).build();
    let target = widget.clone().upcast::<gtk::Widget>().downgrade();
    gesture.connect_pressed(move |gesture, _, x, y| {
        let Some(target) = target.upgrade() else {
            return;
        };
        let mut host = target.clone();
        while host.layout_manager().is_none() {
            let Some(parent) = host.parent() else {
                eprintln!("cannot open context menu without a layout-managed parent");
                return;
            };
            host = parent;
        }
        let Some(point) =
            target.compute_point(&host, &gtk::graphene::Point::new(x as f32, y as f32))
        else {
            eprintln!("cannot position context menu relative to its parent");
            return;
        };
        gesture.set_state(gtk::EventSequenceState::Claimed);
        let popover = build_menu(&host, x, y);
        popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(
            point.x() as i32,
            point.y() as i32,
            1,
            1,
        )));
        popover.popup();
    });
    widget.add_controller(gesture);
}

pub(crate) fn make_context_popover(
    anchor: &gtk::Widget,
    menu: &gio::Menu,
    actions: &gio::SimpleActionGroup,
) -> gtk::PopoverMenu {
    let popover = gtk::PopoverMenu::from_model(None::<&gio::Menu>);
    popover.insert_action_group("context", Some(actions));
    popover.set_parent(anchor);
    popover.set_menu_model(Some(menu));
    popover.set_has_arrow(false);
    popover.set_autohide(true);
    popover.set_position(gtk::PositionType::Right);
    popover.set_valign(gtk::Align::Start);
    popover.connect_closed(move |p| {
        // GTK closes the popover before activating the selected menu action.
        let popover = p.clone();
        gtk::glib::idle_add_local_once(move || {
            if popover.parent().is_some() {
                popover.unparent();
            }
        });
    });
    popover
}

pub(crate) fn append_context_action(
    menu: &gio::Menu,
    actions: &gio::SimpleActionGroup,
    action_name: &str,
    label: &str,
    on_activate: impl Fn() + 'static,
) {
    let action = gio::SimpleAction::new(action_name, None);
    action.connect_activate(move |_, _| on_activate());
    actions.add_action(&action);
    menu.append(Some(label), Some(&format!("context.{action_name}")));
}
