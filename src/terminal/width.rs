use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Terminal cell width and presentation classification for a grapheme cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphemeMetrics {
    /// Number of terminal grid columns occupied by the grapheme (`0`, `1`, or `2`).
    pub width: u8,
    /// Whether the grapheme should be rendered with emoji presentation (e.g. color emoji font).
    pub emoji_presentation: bool,
}

impl GraphemeMetrics {
    pub const ZERO: Self = Self {
        width: 0,
        emoji_presentation: false,
    };

    pub const NARROW_TEXT: Self = Self {
        width: 1,
        emoji_presentation: false,
    };

    pub const WIDE_EMOJI: Self = Self {
        width: 2,
        emoji_presentation: true,
    };
}

/// Classifies a single Unicode scalar value according to Unicode East Asian Width /
/// `wcwidth` and UTS #51 default emoji presentation.
pub fn classify_char(ch: char) -> GraphemeMetrics {
    if ch.is_ascii() {
        return if (0x20..=0x7e).contains(&(ch as u8)) {
            GraphemeMetrics::NARROW_TEXT
        } else {
            GraphemeMetrics::ZERO
        };
    }

    let width = UnicodeWidthChar::width(ch).unwrap_or(0).min(2) as u8;
    let emoji_presentation = width == 2 && is_default_emoji_presentation(ch);
    GraphemeMetrics {
        width,
        emoji_presentation,
    }
}

/// Classifies a complete Unicode grapheme cluster (base scalar plus trailing modifiers,
/// variation selectors, ZWJ sequences, keycaps, or flag regional indicators).
pub fn classify_grapheme(grapheme: &str) -> GraphemeMetrics {
    let mut chars = grapheme.chars();
    let Some(first) = chars.next() else {
        return GraphemeMetrics::ZERO;
    };
    let Some(second) = chars.next() else {
        return classify_char(first);
    };

    let mut has_vs15 = first == '\u{fe0e}' || second == '\u{fe0e}';
    let mut has_vs16 = first == '\u{fe0f}' || second == '\u{fe0f}';
    let mut has_keycap = first == '\u{20e3}' || second == '\u{20e3}';
    let mut has_zwj = first == '\u{200d}' || second == '\u{200d}';
    let mut has_skin_tone = is_skin_tone_modifier(first) || is_skin_tone_modifier(second);
    let mut has_tag_char = is_tag_char(second);
    let mut ri_count =
        usize::from(is_regional_indicator(first)) + usize::from(is_regional_indicator(second));
    let mut max_char_width = UnicodeWidthChar::width(first)
        .unwrap_or(0)
        .max(UnicodeWidthChar::width(second).unwrap_or(0));

    for ch in chars {
        has_vs15 |= ch == '\u{fe0e}';
        has_vs16 |= ch == '\u{fe0f}';
        has_keycap |= ch == '\u{20e3}';
        has_zwj |= ch == '\u{200d}';
        has_skin_tone |= is_skin_tone_modifier(ch);
        has_tag_char |= is_tag_char(ch);
        if is_regional_indicator(ch) {
            ri_count += 1;
        }
        max_char_width = max_char_width.max(UnicodeWidthChar::width(ch).unwrap_or(0));
    }

    if has_keycap || ri_count >= 2 || (first == '\u{1f3f4}' && has_tag_char) || has_skin_tone {
        return GraphemeMetrics::WIDE_EMOJI;
    }

    if has_zwj && grapheme.chars().any(is_emoji_capable) {
        return GraphemeMetrics::WIDE_EMOJI;
    }

    if has_vs15 {
        let width = UnicodeWidthStr::width(grapheme).clamp(1, 2) as u8;
        return GraphemeMetrics {
            width,
            emoji_presentation: false,
        };
    }

    if has_vs16 {
        let str_width = UnicodeWidthStr::width(grapheme).min(2) as u8;
        if str_width == 2 || is_emoji_capable(first) {
            return GraphemeMetrics::WIDE_EMOJI;
        }
        return GraphemeMetrics {
            width: str_width.max(max_char_width.min(2) as u8),
            emoji_presentation: false,
        };
    }

    let width = max_char_width.min(2) as u8;
    GraphemeMetrics {
        width,
        emoji_presentation: width == 2 && is_default_emoji_presentation(first),
    }
}

/// Classifies a stored terminal cell (`ch` + `suffix`) without allocating for single-scalar cells.
pub fn classify_cell(ch: char, suffix: &str) -> GraphemeMetrics {
    if suffix.is_empty() {
        return classify_char(ch);
    }
    let mut buf = String::with_capacity(ch.len_utf8() + suffix.len());
    buf.push(ch);
    buf.push_str(suffix);
    classify_grapheme(&buf)
}

fn is_regional_indicator(ch: char) -> bool {
    matches!(ch as u32, 0x1F1E6..=0x1F1FF)
}

fn is_skin_tone_modifier(ch: char) -> bool {
    matches!(ch as u32, 0x1F3FB..=0x1F3FF)
}

fn is_tag_char(ch: char) -> bool {
    matches!(ch as u32, 0xE0020..=0xE007F)
}

fn is_default_emoji_presentation(ch: char) -> bool {
    let cp = ch as u32;
    let in_emoji_range = matches!(
        cp,
        0x2300..=0x2BFF
            | 0x1F004
            | 0x1F0CF
            | 0x1F18E
            | 0x1F191..=0x1F19A
            | 0x1F201
            | 0x1F21A
            | 0x1F22F
            | 0x1F232..=0x1F236
            | 0x1F238..=0x1F23A
            | 0x1F250..=0x1F251
            | 0x1F300..=0x1FAFF
    );
    let non_emoji_wide = matches!(cp, 0x2329..=0x232A | 0x2630..=0x2637 | 0x268A..=0x268F);
    in_emoji_range && !non_emoji_wide && UnicodeWidthChar::width(ch) == Some(2)
}

fn is_emoji_capable(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x00A9
            | 0x00AE
            | 0x203C
            | 0x2049
            | 0x2122
            | 0x2139
            | 0x2194..=0x2199
            | 0x21A9..=0x21AA
            | 0x2300..=0x23FF
            | 0x24C2
            | 0x25AA..=0x25AB
            | 0x25B6
            | 0x25C0
            | 0x25FB..=0x25FE
            | 0x2600..=0x27BF
            | 0x2934..=0x2935
            | 0x2B05..=0x2B07
            | 0x2B1B..=0x2B1C
            | 0x2B50
            | 0x2B55
            | 0x3030
            | 0x303D
            | 0x3297
            | 0x3299
            | 0x1F000..=0x1FAFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_default_symbols_stay_single_width_and_text_presentation() {
        for ch in ['✔', '✓', '✗', '✘', '±', '→', '★', '♥', '⚙'] {
            assert_eq!(
                classify_char(ch),
                GraphemeMetrics::NARROW_TEXT,
                "expected {ch:?} (U+{:04X}) to be narrow text",
                ch as u32
            );
        }
    }

    #[test]
    fn emoji_presentation_and_variation_selectors_classify_consistently() {
        assert_eq!(classify_char('✅'), GraphemeMetrics::WIDE_EMOJI);
        assert_eq!(classify_char('😀'), GraphemeMetrics::WIDE_EMOJI);
        assert_eq!(classify_grapheme("✔\u{fe0f}"), GraphemeMetrics::WIDE_EMOJI);
        assert_eq!(
            classify_grapheme("✅\u{fe0e}"),
            GraphemeMetrics::NARROW_TEXT
        );
        assert_eq!(
            classify_grapheme("1\u{fe0f}\u{20e3}"),
            GraphemeMetrics::WIDE_EMOJI
        );
        assert_eq!(classify_grapheme("🇺🇸"), GraphemeMetrics::WIDE_EMOJI);
        assert_eq!(classify_grapheme("👍🏽"), GraphemeMetrics::WIDE_EMOJI);
        assert_eq!(classify_grapheme("👨‍👩‍👧‍👦"), GraphemeMetrics::WIDE_EMOJI);
    }

    #[test]
    fn cjk_and_combining_marks_keep_non_emoji_widths() {
        assert_eq!(
            classify_char('中'),
            GraphemeMetrics {
                width: 2,
                emoji_presentation: false,
            }
        );
        assert_eq!(classify_grapheme("e\u{0301}"), GraphemeMetrics::NARROW_TEXT);
        assert_eq!(
            classify_grapheme("中\u{0301}"),
            GraphemeMetrics {
                width: 2,
                emoji_presentation: false,
            }
        );
    }
}
