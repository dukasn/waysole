use crate::color::Rgb;

pub fn resolve_indexed_color(
    idx: u8,
    palette_swatches: &[Rgb; 6],
    fg: Rgb,
    ansi_colors: Option<&[Rgb; 16]>,
) -> Rgb {
    if idx < 16
        && let Some(colors) = ansi_colors
    {
        return colors[idx as usize];
    }
    let ansi_16 = [
        Rgb(36, 36, 40),
        palette_swatches[0],
        palette_swatches[1],
        palette_swatches[2],
        palette_swatches[3],
        palette_swatches[4],
        palette_swatches[5],
        fg,
        Rgb(110, 112, 122),
        brighten(palette_swatches[0]),
        brighten(palette_swatches[1]),
        brighten(palette_swatches[2]),
        brighten(palette_swatches[3]),
        brighten(palette_swatches[4]),
        brighten(palette_swatches[5]),
        Rgb(255, 255, 255),
    ];
    match idx {
        0..=15 => ansi_16[idx as usize],
        16..=231 => {
            let n = idx - 16;
            let r = n / 36;
            let g = (n % 36) / 6;
            let b = n % 6;
            let step = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Rgb(step(r), step(g), step(b))
        }
        232..=255 => {
            let v = 8 + (idx - 232) * 10;
            Rgb(v, v, v)
        }
    }
}

fn brighten(c: Rgb) -> Rgb {
    let _ = c;
    Rgb(
        c.0.saturating_add(38),
        c.1.saturating_add(38),
        c.2.saturating_add(38),
    )
}
