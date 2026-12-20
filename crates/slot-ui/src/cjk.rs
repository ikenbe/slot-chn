use std::path::PathBuf;
use std::sync::OnceLock;

use fontdue::{Font, FontSettings, Metrics};

const CHILL_TTF: &[u8] = include_bytes!("../assets/ChillRoundF.ttf");

fn custom_font_paths() -> Vec<PathBuf> {
    let root = std::env::var("SLOT_ROOT").unwrap_or_else(|_| "/mnt/sdcard".to_string());
    let root = PathBuf::from(root);
    vec![
        root.join("Config").join("font.ttf"),
        root.join("Config").join("ChillRoundF.ttf"),
        root.join("System").join("ChillRoundF.ttf"),
    ]
}

/// Returns the ChillRoundF (or user-supplied Config/font.ttf) fallback font.
pub fn fallback_font() -> Option<&'static Font> {
    static FONT: OnceLock<Option<Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        for path in custom_font_paths() {
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                    return Some(font);
                }
            }
        }
        Font::from_bytes(CHILL_TTF, FontSettings::default()).ok()
    })
    .as_ref()
}

/// Selects `primary` if it contains a glyph for `ch`, otherwise falls back to `ChillRoundF`.
#[inline]
pub fn font_for(primary: &Font, ch: char) -> &Font {
    if primary.lookup_glyph_index(ch) != 0 {
        return primary;
    }
    if let Some(fb) = fallback_font() {
        if fb.lookup_glyph_index(ch) != 0 {
            return fb;
        }
    }
    primary
}

#[inline]
pub fn metrics(primary: &Font, ch: char, px: f32) -> Metrics {
    font_for(primary, ch).metrics(ch, px)
}

#[inline]
pub fn rasterize(primary: &Font, ch: char, px: f32) -> (Metrics, Vec<u8>) {
    font_for(primary, ch).rasterize(ch, px)
}

/// Returns true if `ch` is a CJK ideograph, kana, hangul, or CJK/fullwidth symbol.
#[inline]
pub fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x11FF
            | 0x2E80..=0x303F
            | 0x3040..=0x30FF
            | 0x3100..=0x31FF
            | 0x3200..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7FF
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x20000..=0x2FA1F
            | 0x30000..=0x323AF
    )
}

#[inline]
pub fn has_cjk(text: &str) -> bool {
    text.chars().any(is_cjk)
}

/// Returns true if `ch` occupies 2 monospace columns in the text guide viewer.
#[inline]
pub fn is_wide(ch: char) -> bool {
    ch == '\u{3000}' || is_cjk(ch)
}

#[inline]
pub fn has_wide(text: &str) -> bool {
    text.chars().any(is_wide)
}

#[inline]
pub fn char_cols(ch: char) -> usize {
    if is_wide(ch) {
        2
    } else {
        1
    }
}

#[inline]
pub fn str_cols(text: &str) -> usize {
    text.chars().map(char_cols).sum()
}

#[inline]
fn is_closing_punct(ch: char) -> bool {
    matches!(
        ch,
        '。' | '，'
            | '、'
            | '！'
            | '？'
            | '：'
            | '；'
            | '）'
            | '】'
            | '》'
            | '〉'
            | '」'
            | '』'
            | '〕'
            | '”'
            | '’'
            | ')'
            | ']'
            | '.'
            | ','
            | '!'
            | '?'
    )
}

#[inline]
fn is_opening_punct(ch: char) -> bool {
    matches!(
        ch,
        '（' | '【' | '《' | '〈' | '「' | '『' | '〔' | '“' | '‘'
    )
}

/// Splits a whitespace-free token containing CJK characters into breakable units,
/// keeping contiguous ASCII/Latin runs together and binding opening/closing punctuation.
pub fn tokenize_cjk_word(word: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    let mut ascii_buf = String::new();
    let mut open_prefix = String::new();

    for ch in word.chars() {
        if is_cjk(ch) {
            if !ascii_buf.is_empty() {
                let mut tok = std::mem::take(&mut open_prefix);
                tok.push_str(&ascii_buf);
                ascii_buf.clear();
                units.push(tok);
            }
            if is_opening_punct(ch) {
                open_prefix.push(ch);
            } else if is_closing_punct(ch) && !units.is_empty() && open_prefix.is_empty() {
                if let Some(last) = units.last_mut() {
                    last.push(ch);
                }
            } else {
                let mut tok = std::mem::take(&mut open_prefix);
                tok.push(ch);
                units.push(tok);
            }
        } else if is_closing_punct(ch) && ascii_buf.is_empty() && !units.is_empty() {
            if let Some(last) = units.last_mut() {
                last.push(ch);
            }
        } else {
            ascii_buf.push(ch);
        }
    }

    if !ascii_buf.is_empty() || !open_prefix.is_empty() {
        open_prefix.push_str(&ascii_buf);
        units.push(open_prefix);
    }

    if units.is_empty() {
        vec![word.to_string()]
    } else {
        units
    }
}
