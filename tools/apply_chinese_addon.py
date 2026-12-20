#!/usr/bin/env python3
"""
Semantic patcher for ikenbe/slot-chn (fork of pvaibhav/slot) to implement native
Chinese/Unicode display support using ChillRoundF as a CJK fallback font while
keeping upstream's primary fonts intact for Latin/ASCII text.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

CJK_RS = r'''use std::path::PathBuf;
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
'''

CJK_TEST_RS = r'''use std::path::PathBuf;

use slot_store::{Cart, GuideSpot, Platform};
use slot_ui::{
    bare_face, cart_face_with, cjk, hand_reveal, rom_marking, text, writes_by_hand, Canvas, Guide,
    GuideGlyphs,
};

#[test]
fn primary_font_handles_ascii_and_fallback_handles_chinese() {
    let primary = text::label_font().expect("primary label font");
    assert_ne!(primary.lookup_glyph_index('A'), 0);
    assert_eq!(primary.lookup_glyph_index('口'), 0);

    let chosen_ascii = cjk::font_for(primary, 'A');
    assert!(std::ptr::eq(chosen_ascii, primary));

    let chosen_cjk = cjk::font_for(primary, '口');
    assert!(!std::ptr::eq(chosen_cjk, primary));
    assert_ne!(chosen_cjk.lookup_glyph_index('口'), 0);
}

#[test]
fn chinese_title_renders_ink_and_wraps_without_spaces() {
    let font = text::label_font().expect("primary label font");
    let title = "口袋妖怪叶绿版简体中文汉化版";
    let layout = text::fit_box(font, title, 200.0, 180.0, 3, 28.0, 10.0);
    assert!(
        layout.lines.len() >= 2,
        "expected multi-line CJK wrap, got {:?}",
        layout.lines
    );
    assert!(
        layout.px > 10.0,
        "expected CJK title to wrap at larger px instead of shrinking to min_px, got {}",
        layout.px
    );
    let cov = text::coverage(220, 180, &layout);
    assert!(
        cov.iter().any(|&a| a > 0),
        "expected non-empty glyph coverage"
    );
}

#[test]
fn clean_label_strips_fullwidth_chinese_brackets() {
    let stem = "口袋妖怪 - 叶绿版（简体中文）【汉化v1.1】";
    assert_eq!(slot_ui::clean_label(stem), "口袋妖怪 叶绿版");
    assert_eq!(
        slot_ui::label_tags(stem),
        vec!["简体中文".to_string(), "汉化v1.1".to_string()]
    );
}

#[test]
fn guide_renders_and_wraps_chinese_walkthrough_text() {
    let canvas = Canvas { w: 720.0, h: 480.0 };
    let line = "第一章：真新镇出发前往常磐市，在大木博士研究所领取宝可梦图鉴。".repeat(3);
    let mut g = Guide::new(vec![line], Some(GuideSpot::default()), canvas);
    g.toggle_wrap(canvas);
    assert!(g.visible_text(0).is_some());
    assert!(g.visible_text(1).is_some());
    let cols = g.cols(canvas);
    for row in 0..3 {
        if let Some(t) = g.visible_text(row) {
            assert!(cjk::str_cols(t) <= cols, "row {row} exceeded cols: {t}");
        }
    }
    let face = g.render(canvas, &mut GuideGlyphs::default());
    assert!(face.rgba.chunks_exact(4).any(|p| p[0] > 0));
}

#[test]
fn artless_chinese_cart_falls_back_from_sharpie_to_printed_label() {
    let cart = Cart {
        platform: Platform::Gba,
        stem: "口袋妖怪叶绿版简体中文汉化版".to_string(),
        rom: PathBuf::from("pokemon_lg_cn.gba"),
        label: None,
        title: String::new(),
        code: String::new(),
        shell: None,
        sealed: false,
        tags: Vec::new(),
    };
    assert!(!writes_by_hand(&cart));
    assert!(hand_reveal(&cart, 8).is_none());

    let blank = bare_face(&cart);
    let printed = cart_face_with(&cart, None);
    assert_ne!(blank.rgba, printed.rgba);

    let marking = rom_marking(&cart.stem);
    assert!(
        marking.len() >= 2 && marking.len() <= 3,
        "expected 2-3 ROM marking lines, got {marking:?}"
    );
}
'''


def patch_file(path: Path, transform) -> bool:
    orig = path.read_text(encoding="utf-8")
    updated = transform(orig)
    if updated != orig:
        path.write_text(updated, encoding="utf-8", newline="\n")
        print(f"[patched] {path}")
        return True
    print(f"[ok/unchanged] {path}")
    return False


def require_replace(content: str, old: str, new: str, label: str) -> str:
    if new in content:
        return content
    if old not in content:
        raise RuntimeError(f"Pattern not found for {label}")
    return content.replace(old, new, 1)


def patch_lib_rs(content: str) -> str:
    if "pub mod cjk;" not in content:
        return require_replace(content, "pub mod text;\n", "pub mod cjk;\npub mod text;\n", "lib.rs cjk module")
    return content


def patch_icon_rs(content: str) -> str:
    if "crate::cjk::fallback_font()" not in content:
        return require_replace(
            content,
            "pub fn warm_fonts() {\n    let _ = symbols_font();\n    let _ = crate::text::label_font();\n}",
            "pub fn warm_fonts() {\n    let _ = symbols_font();\n    let _ = crate::text::label_font();\n    let _ = crate::cjk::fallback_font();\n}",
            "icon.rs warm_fonts",
        )
    return content


def patch_text_rs(content: str) -> str:
    content = require_replace(
        content,
        "let (m, cov) = font.rasterize(ch, layout.px);",
        "let (m, cov) = crate::cjk::rasterize(font, ch, layout.px);",
        "text.rs coverage_from rasterize",
    )
    content = require_replace(
        content,
        "w += font.metrics(ch, px).advance_width;",
        "w += crate::cjk::metrics(font, ch, px).advance_width;",
        "text.rs line_width metrics",
    )
    old_fit_even = (
        "pub fn fit_even(font: &Font, text: &str, max_w: f32, max_px: f32, min_px: f32) -> Layout {\n"
        "    let upper = text.to_uppercase();\n"
        "    let words: Vec<&str> = upper.split_whitespace().collect();"
    )
    new_fit_even = (
        "pub fn fit_even(font: &Font, text: &str, max_w: f32, max_px: f32, min_px: f32) -> Layout {\n"
        "    let upper = text.to_uppercase();\n"
        "    if upper.split_whitespace().count() <= 1 && crate::cjk::has_cjk(&upper) {\n"
        "        return fit(font, text, max_w, 2, max_px, min_px);\n"
        "    }\n"
        "    let words: Vec<&str> = upper.split_whitespace().collect();"
    )
    if "crate::cjk::has_cjk(&upper)" not in content:
        content = require_replace(content, old_fit_even, new_fit_even, "text.rs fit_even")

    old_wrap = """fn wrap(
    font: &Font,
    text: &str,
    px: f32,
    tracking: f32,
    max_w: f32,
    break_words: bool,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let parts = if break_words {
            break_word(font, word, px, tracking, max_w)
        } else {
            vec![word.to_string()]
        };
        for part in parts {
            let joined = if line.is_empty() {
                part.clone()
            } else {
                format!("{line} {part}")
            };
            if line.is_empty() || line_width(font, &joined, px, tracking) <= max_w {
                line = joined;
            } else {
                lines.push(std::mem::take(&mut line));
                line = part;
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}"""

    new_wrap = """fn wrap(
    font: &Font,
    text: &str,
    px: f32,
    tracking: f32,
    max_w: f32,
    break_words: bool,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for (wi, word) in text.split_whitespace().enumerate() {
        if crate::cjk::has_cjk(word) {
            let tokens = crate::cjk::tokenize_cjk_word(word);
            for (ti, tok) in tokens.into_iter().enumerate() {
                let subparts = if break_words || line_width(font, &tok, px, tracking) > max_w {
                    break_word(font, &tok, px, tracking, max_w)
                } else {
                    vec![tok]
                };
                for (si, part) in subparts.into_iter().enumerate() {
                    let sep = if wi > 0 && ti == 0 && si == 0 && !line.is_empty() {
                        " "
                    } else {
                        ""
                    };
                    let joined = if line.is_empty() {
                        part.clone()
                    } else {
                        format!("{line}{sep}{part}")
                    };
                    if line.is_empty() || line_width(font, &joined, px, tracking) <= max_w {
                        line = joined;
                    } else {
                        lines.push(std::mem::take(&mut line));
                        line = part;
                    }
                }
            }
            continue;
        }
        let parts = if break_words {
            break_word(font, word, px, tracking, max_w)
        } else {
            vec![word.to_string()]
        };
        for part in parts {
            let joined = if line.is_empty() {
                part.clone()
            } else {
                format!("{line} {part}")
            };
            if line.is_empty() || line_width(font, &joined, px, tracking) <= max_w {
                line = joined;
            } else {
                lines.push(std::mem::take(&mut line));
                line = part;
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}"""

    if "tokenize_cjk_word" not in content:
        content = require_replace(content, old_wrap, new_wrap, "text.rs wrap")
    return content


def patch_guide_rs(content: str) -> str:
    content = require_replace(
        content,
        ".or_insert_with(|| font.rasterize(ch, px))",
        ".or_insert_with(|| crate::cjk::rasterize(font, ch, px))",
        "guide.rs GuideGlyphs::get",
    )

    old_wrap_line = """fn wrap_line(text: &str, cols: usize) -> usize {
    let Some((cut, ch)) = text.char_indices().nth(cols) else {
        return text.len();
    };
    if ch == ' ' {
        return cut;
    }
    match text[..cut].rfind(' ') {
        Some(space) if !text[..space].trim_start().is_empty() => space,
        _ => cut,
    }
}"""

    new_wrap_line = """fn wrap_line(text: &str, cols: usize) -> usize {
    if !crate::cjk::has_wide(text) {
        let Some((cut, ch)) = text.char_indices().nth(cols) else {
            return text.len();
        };
        if ch == ' ' {
            return cut;
        }
        return match text[..cut].rfind(' ') {
            Some(space) if !text[..space].trim_start().is_empty() => space,
            _ => cut,
        };
    }
    let cols = cols.max(1);
    let mut used = 0usize;
    let mut last_break = None;
    for (idx, ch) in text.char_indices() {
        let w = crate::cjk::char_cols(ch);
        if used + w > cols {
            if idx == 0 {
                return idx + ch.len_utf8();
            }
            if ch == ' ' {
                return idx;
            }
            return last_break.unwrap_or(idx);
        }
        if ch == ' ' && !text[..idx].trim_start().is_empty() {
            last_break = Some(idx);
        } else if crate::cjk::is_wide(ch) {
            last_break = Some(idx + ch.len_utf8());
        }
        used += w;
    }
    text.len()
}"""

    if "crate::cjk::has_wide(text)" not in content:
        content = require_replace(content, old_wrap_line, new_wrap_line, "guide.rs wrap_line")

    content = require_replace(
        content,
        "let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);",
        "let widest = lines.iter().map(|l| crate::cjk::str_cols(l)).max().unwrap_or(0);",
        "guide.rs widest",
    )

    old_render_loop = """            for (i, ch) in line.chars().skip(self.col).take(cols + 1).enumerate() {
                if ch == ' ' {
                    continue;
                }
                let (m, cov) = glyphs.get(font, ch, px);
                let x = ((i + indent) as f32 * adv).round() as i32 + m.xmin;
                let y = (baseline - (m.height as f32 + m.ymin as f32)).round() as i32;
                ink(&mut rgba, w, h, x, y, cov, m.width as u32, m.height as u32);
            }"""

    new_render_loop = r"""            let mut col_off = indent;
            for ch in line.chars().skip(self.col) {
                if col_off > indent + cols + 1 {
                    break;
                }
                let cw = crate::cjk::char_cols(ch);
                if ch != ' ' && ch != '\u{3000}' {
                    let (m, cov) = glyphs.get(font, ch, px);
                    let cell_w = cw as f32 * adv;
                    let pad = if cw > 1 {
                        ((cell_w - m.advance_width) * 0.5).max(0.0)
                    } else {
                        0.0
                    };
                    let x = (col_off as f32 * adv + pad).round() as i32 + m.xmin;
                    let y = (baseline - (m.height as f32 + m.ymin as f32)).round() as i32;
                    ink(&mut rgba, w, h, x, y, cov, m.width as u32, m.height as u32);
                }
                col_off += cw;
            }"""

    if "let cw = crate::cjk::char_cols(ch);" not in content:
        content = require_replace(content, old_render_loop, new_render_loop, "guide.rs render loop")
    return content


def patch_receipt_rs(content: str) -> str:
    return require_replace(
        content,
        "let (m, cov) = font.rasterize(ch, px);",
        "let (m, cov) = crate::cjk::rasterize(font, ch, px);",
        "receipt.rs rasterize",
    )


def patch_keyboard_rs(content: str) -> str:
    return require_replace(
        content,
        "pen += font.metrics(ch, FIELD_PX).advance_width;",
        "pen += crate::cjk::metrics(font, ch, FIELD_PX).advance_width;",
        "keyboard.rs metrics",
    )


def patch_scan_rs(content: str) -> str:
    content = require_replace(
        content,
        "'(' | '[' => depth += 1,\n            ')' | ']' => depth = depth.saturating_sub(1),",
        "'(' | '[' | '（' | '【' => depth += 1,\n            ')' | ']' | '）' | '】' => depth = depth.saturating_sub(1),",
        "scan.rs clean_label",
    )
    content = require_replace(
        content,
        "match ch {\n            '(' | '[' => {\n                depth += 1;",
        "match ch {\n            '(' | '[' | '（' | '【' => {\n                depth += 1;",
        "scan.rs label_tags open",
    )
    content = require_replace(
        content,
        "            ')' | ']' => {\n                depth = depth.saturating_sub(1);",
        "            ')' | ']' | '）' | '】' => {\n                depth = depth.saturating_sub(1);",
        "scan.rs label_tags close",
    )
    return content


def patch_hand_rs(content: str) -> str:
    if "pub fn can_write(" in content:
        return content
    return require_replace(
        content,
        "    pub fn line_width(&self, text: &str, px: f32) -> f32 {",
        """    pub fn can_write(&self, text: &str) -> bool {
        text.chars()
            .all(|c| c.is_whitespace() || self.raster.lookup_glyph_index(c) != 0)
    }

    pub fn line_width(&self, text: &str, px: f32) -> f32 {""",
        "hand.rs can_write",
    )


def patch_cart_rs(content: str) -> str:
    if "fn can_handwrite(" not in content:
        content = require_replace(
            content,
            "fn hand_parts(s: &Spec, cart: &Cart) -> Option<(CartFace, crate::hand::Written)> {\n"
            "    let font = crate::hand::hand_font()?;",
            "fn can_handwrite(font: &crate::hand::Hand, cart: &Cart) -> bool {\n"
            "    font.can_write(&label_text(cart)) && cart.tags.iter().all(|t| font.can_write(t))\n"
            "}\n\n"
            "fn hand_parts(s: &Spec, cart: &Cart) -> Option<(CartFace, crate::hand::Written)> {\n"
            "    let font = crate::hand::hand_font()?;\n"
            "    if !can_handwrite(font, cart) {\n"
            "        return None;\n"
            "    }",
            "cart.rs hand_parts",
        )
    content = require_replace(
        content,
        "cart.label.is_none() && crate::hand::hand_font().is_some()",
        "cart.label.is_none() && crate::hand::hand_font().is_some_and(|f| can_handwrite(f, cart))",
        "cart.rs writes_by_hand",
    )
    return content


def patch_board_rs(content: str) -> str:
    old_fn = """pub fn rom_marking(stem: &str) -> Vec<String> {
    let mut title: Vec<String> = Vec::new();
    for word in clean_label(stem).to_uppercase().split_whitespace() {
        match title.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= MARK_LINE_CHARS => {
                line.push(' ');
                line.push_str(word);
            }
            _ => title.push(word.to_string()),
        }
    }
    if title.len() > MARK_LINES {
        let tail = title.split_off(MARK_LINES - 1).join(" ");
        title.push(tail);
    }
    title
}"""

    new_fn = """pub fn rom_marking(stem: &str) -> Vec<String> {
    let cleaned = clean_label(stem).to_uppercase();
    if crate::cjk::has_cjk(&cleaned) {
        let mut title: Vec<String> = Vec::new();
        for word in cleaned.split_whitespace() {
            for tok in crate::cjk::tokenize_cjk_word(word) {
                let tok_cols = crate::cjk::str_cols(&tok);
                match title.last_mut() {
                    Some(line) if crate::cjk::str_cols(line) + tok_cols <= MARK_LINE_CHARS => {
                        line.push_str(&tok);
                    }
                    _ => title.push(tok),
                }
            }
        }
        if title.len() > MARK_LINES {
            let tail = title.split_off(MARK_LINES - 1).concat();
            title.push(tail);
        }
        return title;
    }
    let mut title: Vec<String> = Vec::new();
    for word in cleaned.split_whitespace() {
        match title.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= MARK_LINE_CHARS => {
                line.push(' ');
                line.push_str(word);
            }
            _ => title.push(word.to_string()),
        }
    }
    if title.len() > MARK_LINES {
        let tail = title.split_off(MARK_LINES - 1).join(" ");
        title.push(tail);
    }
    title
}"""
    if "crate::cjk::has_cjk(&cleaned)" not in content:
        content = require_replace(content, old_fn, new_fn, "board.rs rom_marking")
    return content


def patch_update_rs(content: str) -> str:
    content = content.replace(
        'pub const LATEST: &str = "https://github.com/pvaibhav/slot/releases/latest/download/versions.json";',
        'pub const LATEST: &str = "https://github.com/ikenbe/slot-chn/releases/latest/download/versions.json";',
    )
    content = content.replace(
        'const RELEASES: &str = "https://github.com/pvaibhav/slot/releases/download";',
        'const RELEASES: &str = "https://github.com/ikenbe/slot-chn/releases/download";',
    )
    old_fork_ver = """/// An upstream version and this fork's release of it: `1.14.0` is `([1, 14, 0], 0)` and
/// `1.14.0-pvaibhav.2` is `([1, 14, 0], 2)`. Anything else, such as `1.14.0-rc1`, is `None`.
fn fork_version(v: &str) -> Option<(Vec<u64>, u64)> {
    let (base, fork) = match v.split_once('-') {
        None => (v, 0),
        Some((base, suffix)) => {
            let n = suffix.strip_prefix(FORK)?.strip_prefix('.')?;
            (base, n.parse().ok()?)
        }
    };
    Some((parts(base).filter(|p| p.len() == 3)?, fork))
}"""
    new_fork_ver = """/// An upstream version and this fork's release of it: `1.14.0` is `([1, 14, 0], 0, 0)`,
/// `1.14.0-pvaibhav.2` is `([1, 14, 0], 2, 0)`, and `1.14.0-pvaibhav.2-cn.1` is
/// `([1, 14, 0], 2, 1)`. Anything else, such as `1.14.0-rc1`, is `None`.
fn fork_version(v: &str) -> Option<(Vec<u64>, u64, u64)> {
    let (base, fork, cn) = match v.split_once('-') {
        None => (v, 0, 0),
        Some((base, suffix)) => {
            let rest = suffix.strip_prefix(FORK)?.strip_prefix('.')?;
            let (fork_s, cn) = match rest.split_once("-cn.") {
                None => (rest, 0),
                Some((fork_s, cn_s)) => (fork_s, cn_s.parse().ok()?),
            };
            (base, fork_s.parse().ok()?, cn)
        }
    };
    Some((parts(base).filter(|p| p.len() == 3)?, fork, cn))
}"""
    if "split_once(\"-cn.\")" not in content:
        content = require_replace(content, old_fork_ver, new_fork_ver, "update.rs fork_version")
    return content


def patch_update_test_rs(content: str) -> str:
    content = content.replace(
        "https://github.com/pvaibhav/slot/releases/download/",
        "https://github.com/ikenbe/slot-chn/releases/download/",
    )
    old_assert = '    assert!(!newer("1.14.0-pvaibhav.x", "1.14.0"));'
    new_assert = (
        '    assert!(!newer("1.14.0-pvaibhav.x", "1.14.0"));\n'
        '    assert!(newer("1.16.0-pvaibhav.3-cn.1", "1.16.0-pvaibhav.3"));\n'
        '    assert!(newer("1.16.0-pvaibhav.3-cn.2", "1.16.0-pvaibhav.3-cn.1"));\n'
        '    assert!(newer("1.16.0-pvaibhav.4", "1.16.0-pvaibhav.3-cn.1"));\n'
        '    assert!(!newer("1.16.0-pvaibhav.3-cn.x", "1.16.0-pvaibhav.3"));'
    )
    if "1.16.0-pvaibhav.3-cn.1" not in content:
        content = require_replace(content, old_assert, new_assert, "tests/update.rs -cn asserts")
    return content


def apply_addon(slot_dir: Path) -> None:
    ui_dir = slot_dir / "crates" / "slot-ui"
    if not ui_dir.is_dir():
        raise SystemExit(f"Error: {ui_dir} does not exist.")

    (ui_dir / "src" / "cjk.rs").write_text(CJK_RS, encoding="utf-8", newline="\n")
    print(f"[wrote] {ui_dir / 'src' / 'cjk.rs'}")

    (ui_dir / "tests" / "cjk.rs").write_text(CJK_TEST_RS, encoding="utf-8", newline="\n")
    print(f"[wrote] {ui_dir / 'tests' / 'cjk.rs'}")

    patch_file(ui_dir / "src" / "lib.rs", patch_lib_rs)
    patch_file(ui_dir / "src" / "icon.rs", patch_icon_rs)
    patch_file(ui_dir / "src" / "text.rs", patch_text_rs)
    patch_file(ui_dir / "src" / "guide.rs", patch_guide_rs)
    patch_file(ui_dir / "src" / "receipt.rs", patch_receipt_rs)
    patch_file(ui_dir / "src" / "keyboard.rs", patch_keyboard_rs)
    patch_file(slot_dir / "crates" / "slot-store" / "src" / "scan.rs", patch_scan_rs)
    patch_file(ui_dir / "src" / "hand.rs", patch_hand_rs)
    patch_file(ui_dir / "src" / "cart.rs", patch_cart_rs)
    patch_file(ui_dir / "src" / "board.rs", patch_board_rs)
    patch_file(slot_dir / "crates" / "slot" / "src" / "update.rs", patch_update_rs)
    patch_file(slot_dir / "crates" / "slot" / "tests" / "update.rs", patch_update_test_rs)


def main() -> None:
    parser = argparse.ArgumentParser(description="Apply ChillRoundF Chinese/Unicode support to ikenbe/slot-chn.")
    parser.add_argument("--slot-dir", type=Path, default=Path("."), help="Path to slot repository root")
    args = parser.parse_args()
    apply_addon(args.slot_dir.resolve())
    print("Successfully applied ChillRoundF Chinese/Unicode support!")


if __name__ == "__main__":
    main()
