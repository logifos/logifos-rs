#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::{Formula, Length, LengthUnit, PresentationStyle};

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
    let bytes = support::FontBuilder::new(
        &[('x', 1), ('y', 1), ('\u{1d465}', 1), ('\u{1d466}', 1)],
        250,
        true,
    )
    .finish();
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

fn styled(style: PresentationStyle, content: Formula) -> Formula {
    Formula::Styled {
        style,
        content: Box::new(Formula::Style(vec![content])),
    }
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

/// Core 3.1.4: mathsize sets the size the content inherits; a percentage
/// resolves against the inherited size.
#[test]
fn mathsize_sets_the_inherited_font_size() {
    let mut fonts = provider();
    let doubled = layout(
        &styled(
            PresentationStyle {
                math_size: Some(Length {
                    value: 2.0,
                    unit: LengthUnit::Em,
                }),
                ..Default::default()
            },
            symbol("x"),
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(close(doubled.glyphs[0].font_size_px, 36.0));
    let half = layout(
        &styled(
            PresentationStyle {
                math_size: Some(Length {
                    value: 50.0,
                    unit: LengthUnit::Percent,
                }),
                ..Default::default()
            },
            symbol("x"),
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(close(half.glyphs[0].font_size_px, 9.0));
}

/// Core 3.1.4: scriptsizemultiplier replaces the face's MATH constants, so
/// the subscript inherits the base size times the multiplier.
#[test]
fn scriptsizemultiplier_scales_script_levels() {
    let mut fonts = provider();
    let formula = styled(
        PresentationStyle {
            script_size_multiplier: Some(2.0),
            ..Default::default()
        },
        Formula::Subscript(Box::new(symbol("x")), Box::new(symbol("y"))),
    );
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    assert!(close(laid.glyphs[0].font_size_px, 18.0));
    assert!(close(laid.glyphs[1].font_size_px, 36.0));
}
