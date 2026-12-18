#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::Formula;

fn provider() -> FontProvider {
    let bytes = support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1)], 250, true).finish();
    let hash = support::digest(&bytes);
    FontProvider::new(
        &[FontResource {
            id: "test",
            sha256: &hash,
            bytes: &bytes,
            face_index: 0,
        }],
        &["test"],
    )
    .unwrap()
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

fn height(formula: &Formula) -> f64 {
    let mut fonts = provider();
    let laid = layout(formula, &mut fonts, options()).unwrap();
    laid.tree.metrics().height() + laid.tree.metrics().depth()
}

/// The ruleless fraction stacks its children like a fraction's, minus
/// the rule's own extent.
#[test]
fn the_barless_fraction_drops_the_rule() {
    let barred = Formula::Fraction(
        Box::new(Formula::Symbol("x".into())),
        Box::new(Formula::Symbol("x".into())),
    );
    let barless = Formula::FractionNoBar(
        Box::new(Formula::Symbol("x".into())),
        Box::new(Formula::Symbol("x".into())),
    );
    assert!(height(&barless) < height(&barred));
    // Both children still paint.
    let mut fonts = provider();
    let laid = layout(&barless, &mut fonts, options()).unwrap();
    assert_eq!(laid.glyphs.len(), 2);
}
