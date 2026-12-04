#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::{ColumnAlign, Formula, PresentationStyle};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

fn provider() -> FontProvider {
    let bytes = support::font();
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

/// Builds a fraction over the given children; the styled wrapper appears
/// only when an alignment is authored.
fn fraction(
    numerator: Formula,
    denominator: Formula,
    numerator_align: Option<ColumnAlign>,
    denominator_align: Option<ColumnAlign>,
) -> Formula {
    let formula = Formula::Fraction(Box::new(numerator), Box::new(denominator));
    if numerator_align.is_none() && denominator_align.is_none() {
        return formula;
    }
    Formula::Styled {
        style: PresentationStyle {
            numerator_align,
            denominator_align,
            ..Default::default()
        },
        content: Box::new(formula),
    }
}

fn wide_numerator() -> Formula {
    Formula::Sequence(vec![symbol("x"), symbol("x")])
}

/// Core 3.3.2: numalign places the numerator on the fraction's grid; the
/// absent attribute centers.
#[test]
fn numalign_places_the_numerator_on_the_fraction_grid() {
    let mut fonts = provider();
    let wide = || wide_numerator();
    let centered = layout(
        &fraction(symbol("x"), wide(), None, None),
        &mut fonts,
        options(),
    )
    .unwrap();
    let left = layout(
        &fraction(symbol("x"), wide(), Some(ColumnAlign::Left), None),
        &mut fonts,
        options(),
    )
    .unwrap();
    let right = layout(
        &fraction(symbol("x"), wide(), Some(ColumnAlign::Right), None),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(left.glyphs[0].origin.x() < centered.glyphs[0].origin.x());
    assert!(right.glyphs[0].origin.x() > centered.glyphs[0].origin.x());
}

/// Core 3.3.2: denomalign places the denominator on the same grid.
#[test]
fn denomalign_places_the_denominator_on_the_fraction_grid() {
    let mut fonts = provider();
    let centered = layout(
        &fraction(wide_numerator(), symbol("x"), None, None),
        &mut fonts,
        options(),
    )
    .unwrap();
    let right = layout(
        &fraction(
            wide_numerator(),
            symbol("x"),
            None,
            Some(ColumnAlign::Right),
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(right.glyphs[2].origin.x() > centered.glyphs[2].origin.x());
}
