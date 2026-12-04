/// An RGB color independent of GTK, used by the terminal model and UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn css(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    pub fn foreground(self) -> &'static str {
        let luminance = [self.0, self.1, self.2].map(|value| {
            let channel = value as f64 / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        if 0.2126 * luminance[0] + 0.7152 * luminance[1] + 0.0722 * luminance[2] > 0.42 {
            "#17181c"
        } else {
            "#f4f4f6"
        }
    }
}
