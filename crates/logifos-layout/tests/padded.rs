#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::BoxKind;
use logifos_model::{Formula, PaddedExtent, PaddedUnit};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn length(value: f64, unit: PaddedUnit) -> Option<PaddedExtent> {
    Some(PaddedExtent {
        value: Some(value),
        unit,
        relative: false,
        word: None,
    })
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

fn provider() -> (Vec<u8>, FontProvider) {
    let bytes = support::font();
    let hash = support::digest(&bytes);
    let fonts = FontProvider::new(
        &[FontResource {
            id: "test",
            sha256: &hash,
            bytes: &bytes,
            face_index: 0,
        }],
        &["test"],
    )
    .unwrap();
    (bytes, fonts)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

/// Core 3.3.6.2: the content lays out unchanged and the box reports the
/// authored metrics; the left space inserts before the content and the
/// vertical offset moves it relative to the box baseline. The fixture glyph
/// advances 10.8px, ascends 12.6px, descends 3.6px and carries a 0.45px
/// italic correction at 18px.
#[test]
fn mpadded_metrics_adjust_the_box_and_keep_the_content() {
    let (_bytes, mut fonts) = provider();
    let formula = Formula::Sequence(vec![Formula::PaddedBox {
        content: vec![symbol("x")],
        width: length(2.0, PaddedUnit::Em),
        height: length(1.0, PaddedUnit::Em),
        depth: length(1.0, PaddedUnit::Em),
        left_space: length(1.0, PaddedUnit::Em),
        right_space: None,
        vertical_offset: length(-1.0, PaddedUnit::Em),
    }]);
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    let metrics = laid.tree.metrics();
    // The 36px authored width: the single-character identifier renders the
    // fixture's italic x (glyph 4), which carries no italic correction.
    assert!(close(metrics.width(), 36.0), "width {}", metrics.width());
    assert!(close(metrics.height(), 18.0));
    assert!(close(metrics.depth(), 18.0));
    assert_eq!(laid.tree.kind(), BoxKind::HBox);
    let glyph = &laid.glyphs[0];
    // 18px of left space, and the baseline 18px below the box baseline.
    assert!(close(glyph.origin.x(), 18.0));
    assert!(close(glyph.origin.y(), 36.0));
}

/// An authored extent shorter than the content keeps the baseline on the box
/// baseline: the content hangs above the box top and stays painted, since the
/// viewport unions the ink bounds.
#[test]
fn an_authored_height_shorter_than_the_content_keeps_the_baseline() {
    let (_bytes, mut fonts) = provider();
    let formula = Formula::Sequence(vec![Formula::PaddedBox {
        content: vec![symbol("x")],
        width: None,
        height: length(0.5, PaddedUnit::Em),
        depth: None,
        left_space: None,
        right_space: None,
        vertical_offset: None,
    }]);
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    let metrics = laid.tree.metrics();
    assert!(close(metrics.height(), 9.0));
    assert!(close(metrics.depth(), 3.6));
    // The glyph baseline sits on the 9px box baseline.
    assert!(close(laid.glyphs[0].origin.y(), 9.0));
}

/// A percentage resolves against the content's own extent, unlike an mspace
/// percentage, and an absent extent resolves to the content's own.
#[test]
fn percentages_resolve_against_the_content_extent() {
    let (_bytes, mut fonts) = provider();
    let formula = Formula::Sequence(vec![Formula::PaddedBox {
        content: vec![symbol("x")],
        width: length(200.0, PaddedUnit::Percent),
        height: None,
        depth: None,
        left_space: None,
        right_space: None,
        vertical_offset: None,
    }]);
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    let metrics = laid.tree.metrics();
    // 200% of the 10.8px glyph advance (the italic x carries no trailing
    // italic correction in the fixture).
    assert!(close(metrics.width(), 21.6), "width {}", metrics.width());
    assert!(close(metrics.height(), 12.6));
    assert!(close(metrics.depth(), 3.6));
}
