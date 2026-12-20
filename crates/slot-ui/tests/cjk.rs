use std::path::PathBuf;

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
