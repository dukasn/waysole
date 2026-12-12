use super::*;

#[derive(PartialEq, Eq)]
struct PreviewStyle {
    fg: Rgb,
    bg: Rgb,
    bold: bool,
    italic: bool,
    underline: bool,
}

fn append_preview_run(markup: &mut String, text: &mut String, style: &PreviewStyle) {
    markup.push_str(&format!(
        "<span foreground=\"{}\" background=\"{}\"{}{}{}>{}</span>",
        style.fg.css(),
        style.bg.css(),
        if style.bold { " weight=\"bold\"" } else { "" },
        if style.italic {
            " style=\"italic\""
        } else {
            ""
        },
        if style.underline {
            " underline=\"single\""
        } else {
            ""
        },
        glib::markup_escape_text(text)
    ));
    text.clear();
}

pub(super) fn preview_markup(rows: &[&[TerminalCell]], theme: &TerminalTheme) -> String {
    let mut markup = String::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            markup.push('\n');
        }
        let len = row
            .iter()
            .rposition(|cell| {
                !cell.is_non_character()
                    && cell.ch != '\0'
                    && (cell.ch != ' ' || !cell.suffix.is_empty())
            })
            .map_or(0, |index| index + 1);
        let mut run = String::new();
        let mut run_style = None;
        for cell in &row[..len] {
            if cell.is_non_character() || cell.ch == '\0' {
                continue;
            }
            let mut fg = theme.resolve_color(cell.fg);
            let mut bg = theme.resolve_color(cell.bg);
            if cell.inverse {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell.dim {
                fg = Rgb(
                    ((fg.0 as u16 + theme.bg.0 as u16) / 2) as u8,
                    ((fg.1 as u16 + theme.bg.1 as u16) / 2) as u8,
                    ((fg.2 as u16 + theme.bg.2 as u16) / 2) as u8,
                );
            }
            let style = PreviewStyle {
                fg,
                bg,
                bold: cell.bold,
                italic: cell.italic,
                underline: cell.underline,
            };
            if let Some(previous) = run_style.as_ref()
                && *previous != style
            {
                append_preview_run(&mut markup, &mut run, previous);
            }
            run_style = Some(style);
            run.push(cell.ch);
            run.push_str(&cell.suffix);
        }
        if let Some(style) = run_style {
            append_preview_run(&mut markup, &mut run, &style);
        }
    }
    markup
}

pub(super) fn refresh_preview(
    area: &TerminalCanvas,
    grid: &TerminalGrid,
    preview: &RefCell<PreviewCache>,
) {
    let theme = area
        .effective_theme()
        .expect("terminal theme must be configured");
    let markup = preview_markup(&grid.preview_rows(7, 54), &theme);
    let mut preview = preview.borrow_mut();
    preview.markup = markup;
    preview.publish();
}
