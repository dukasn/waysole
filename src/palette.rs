use crate::color::Rgb;

#[derive(Clone, Copy, Debug)]
pub struct TerminalPalette {
    pub id: &'static str,
    pub name: &'static str,
    pub bg: Rgb,
    pub fg: Rgb,
    pub swatches: [Rgb; 6],
    pub ansi_colors: Option<[Rgb; 16]>,
}

const fn rgb(hex: u32) -> Rgb {
    Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Terminal ANSI colors from the upstream Catppuccin, Gruvbox and Tokyo Night themes.
const LATTE_ANSI: [Rgb; 16] = [
    rgb(0x5c5f77),
    rgb(0xd20f39),
    rgb(0x40a02b),
    rgb(0xdf8e1d),
    rgb(0x1e66f5),
    rgb(0xea76cb),
    rgb(0x179299),
    rgb(0xacb0be),
    rgb(0x6c6f85),
    rgb(0xde293e),
    rgb(0x49af3d),
    rgb(0xeea02d),
    rgb(0x456eff),
    rgb(0xfe85d8),
    rgb(0x2d9fa8),
    rgb(0xbcc0cc),
];
const GRUVBOX_LIGHT_ANSI: [Rgb; 16] = [
    rgb(0xfbf1c7),
    rgb(0xcc241d),
    rgb(0x98971a),
    rgb(0xd79921),
    rgb(0x458588),
    rgb(0xb16286),
    rgb(0x689d6a),
    rgb(0xa89984),
    rgb(0x928374),
    rgb(0x9d0006),
    rgb(0x79740e),
    rgb(0xb57614),
    rgb(0x076678),
    rgb(0x8f3f71),
    rgb(0x427b58),
    rgb(0x3c3836),
];
const TOKYO_NIGHT_DAY_ANSI: [Rgb; 16] = [
    rgb(0xb4b5b9),
    rgb(0xf52a65),
    rgb(0x587539),
    rgb(0x8c6c3e),
    rgb(0x2e7de9),
    rgb(0x9854f1),
    rgb(0x007197),
    rgb(0x6172b0),
    rgb(0xa1a6c5),
    rgb(0xff4774),
    rgb(0x5c8524),
    rgb(0xa27629),
    rgb(0x358aff),
    rgb(0xa463ff),
    rgb(0x007ea8),
    rgb(0x3760bf),
];

const fn ansi_swatches(ansi: &[Rgb; 16]) -> [Rgb; 6] {
    [ansi[1], ansi[2], ansi[3], ansi[4], ansi[5], ansi[6]]
}

const SOLARIZED_SWATCHES: [Rgb; 6] = [
    Rgb(220, 50, 47),
    Rgb(133, 153, 0),
    Rgb(181, 137, 0),
    Rgb(38, 139, 210),
    Rgb(211, 54, 130),
    Rgb(42, 161, 152),
];

pub const PALETTES: [TerminalPalette; 15] = [
    TerminalPalette {
        id: "gnome",
        name: "GNOME",
        bg: Rgb(30, 30, 30),
        fg: Rgb(208, 207, 204),
        ansi_colors: None,
        swatches: [
            Rgb(192, 28, 40),
            Rgb(38, 162, 105),
            Rgb(162, 115, 76),
            Rgb(18, 72, 139),
            Rgb(163, 71, 186),
            Rgb(42, 161, 179),
        ],
    },
    TerminalPalette {
        id: "campbell",
        name: "Campbell",
        bg: Rgb(12, 12, 12),
        fg: Rgb(204, 204, 204),
        ansi_colors: None,
        swatches: [
            Rgb(197, 15, 31),
            Rgb(19, 161, 14),
            Rgb(193, 156, 0),
            Rgb(0, 55, 218),
            Rgb(136, 23, 152),
            Rgb(58, 150, 221),
        ],
    },
    TerminalPalette {
        id: "dracula",
        name: "Dracula",
        bg: Rgb(40, 42, 54),
        fg: Rgb(248, 248, 242),
        ansi_colors: None,
        swatches: [
            Rgb(255, 85, 85),
            Rgb(80, 250, 123),
            Rgb(241, 250, 140),
            Rgb(189, 147, 249),
            Rgb(255, 121, 198),
            Rgb(139, 233, 253),
        ],
    },
    TerminalPalette {
        id: "high-contrast",
        name: "High Contrast",
        bg: Rgb(0, 0, 0),
        fg: Rgb(255, 255, 255),
        ansi_colors: None,
        swatches: [
            Rgb(192, 28, 40),
            Rgb(38, 162, 105),
            Rgb(162, 115, 76),
            Rgb(18, 72, 139),
            Rgb(163, 71, 186),
            Rgb(42, 161, 179),
        ],
    },
    TerminalPalette {
        id: "horizon",
        name: "Horizon",
        bg: Rgb(28, 30, 38),
        fg: Rgb(213, 216, 218),
        ansi_colors: None,
        swatches: [
            Rgb(233, 86, 120),
            Rgb(41, 211, 152),
            Rgb(250, 183, 149),
            Rgb(38, 187, 217),
            Rgb(238, 100, 174),
            Rgb(89, 225, 227),
        ],
    },
    TerminalPalette {
        id: "linux",
        name: "Linux",
        bg: Rgb(0, 0, 0),
        fg: Rgb(170, 170, 170),
        ansi_colors: None,
        swatches: [
            Rgb(170, 0, 0),
            Rgb(0, 170, 0),
            Rgb(170, 85, 0),
            Rgb(0, 0, 170),
            Rgb(170, 0, 170),
            Rgb(0, 170, 170),
        ],
    },
    TerminalPalette {
        id: "nord",
        name: "Nord",
        bg: Rgb(46, 52, 64),
        fg: Rgb(216, 222, 233),
        ansi_colors: None,
        swatches: [
            Rgb(191, 97, 106),
            Rgb(163, 190, 140),
            Rgb(235, 203, 139),
            Rgb(129, 161, 193),
            Rgb(180, 142, 173),
            Rgb(136, 192, 208),
        ],
    },
    TerminalPalette {
        id: "solarized",
        name: "Solarized Dark",
        bg: Rgb(0, 43, 54),
        fg: Rgb(131, 148, 150),
        ansi_colors: None,
        swatches: SOLARIZED_SWATCHES,
    },
    TerminalPalette {
        id: "tango",
        name: "Tango",
        bg: Rgb(46, 52, 54),
        fg: Rgb(211, 215, 207),
        ansi_colors: None,
        swatches: [
            Rgb(204, 0, 0),
            Rgb(78, 154, 6),
            Rgb(196, 160, 0),
            Rgb(52, 101, 164),
            Rgb(117, 80, 123),
            Rgb(6, 152, 154),
        ],
    },
    TerminalPalette {
        id: "vscode",
        name: "VS Code",
        bg: Rgb(30, 30, 30),
        fg: Rgb(204, 204, 204),
        ansi_colors: None,
        swatches: [
            Rgb(205, 49, 49),
            Rgb(13, 188, 121),
            Rgb(229, 229, 16),
            Rgb(36, 114, 200),
            Rgb(188, 63, 188),
            Rgb(17, 168, 205),
        ],
    },
    TerminalPalette {
        id: "xterm",
        name: "XTerm",
        bg: Rgb(0, 0, 0),
        fg: Rgb(255, 255, 255),
        ansi_colors: None,
        swatches: [
            Rgb(205, 0, 0),
            Rgb(0, 205, 0),
            Rgb(205, 205, 0),
            Rgb(0, 0, 238),
            Rgb(205, 0, 205),
            Rgb(0, 205, 205),
        ],
    },
    TerminalPalette {
        id: "catppuccin-latte",
        name: "Catppuccin Latte",
        bg: rgb(0xeff1f5),
        fg: rgb(0x4c4f69),
        swatches: ansi_swatches(&LATTE_ANSI),
        ansi_colors: Some(LATTE_ANSI),
    },
    TerminalPalette {
        id: "gruvbox-light",
        name: "Gruvbox Light",
        bg: rgb(0xfbf1c7),
        fg: rgb(0x3c3836),
        swatches: ansi_swatches(&GRUVBOX_LIGHT_ANSI),
        ansi_colors: Some(GRUVBOX_LIGHT_ANSI),
    },
    TerminalPalette {
        id: "tokyo-night-day",
        name: "Tokyo Night Day",
        bg: rgb(0xe1e2e7),
        fg: rgb(0x3760bf),
        swatches: ansi_swatches(&TOKYO_NIGHT_DAY_ANSI),
        ansi_colors: Some(TOKYO_NIGHT_DAY_ANSI),
    },
    TerminalPalette {
        id: "solarized-light",
        name: "Solarized Light",
        bg: Rgb(253, 246, 227),
        fg: Rgb(101, 123, 131),
        swatches: SOLARIZED_SWATCHES,
        ansi_colors: None,
    },
];

pub fn find_palette(id: &str) -> &'static TerminalPalette {
    PALETTES
        .iter()
        .find(|palette| palette.id == id)
        .unwrap_or(&PALETTES[0])
}
