#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutError, LayoutOptions};
use logifos_model::{Formula, MathColor, PresentationStyle, TableStyle};

#[test]
fn colored_rule_constructs_refuse_layout_without_visiting_their_operands() {
    let bytes = support::FontBuilder::new(&[('x', 1)], 250, false).finish();
    let digest = support::digest(&bytes);
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "math",
            bytes: &bytes,
            sha256: &digest,
            face_index: 0,
        }],
        &["math"],
    )
    .unwrap();
    // Rules carry no color, so a colored rule would paint wrongly; the
    // refusal must not visit the operands (the glyphs stay unresolved).
    let colored = Formula::Styled {
        style: PresentationStyle {
            math_color: Some(MathColor::Red),
            ..Default::default()
        },
        content: Box::new(Formula::Style(vec![Formula::Fraction(
            Box::new(Formula::Symbol("private".into())),
            Box::new(Formula::Symbol("q".into())),
        )])),
    };
    for formula in [
        colored.clone(),
        Formula::Sequence(vec![colored.clone()]),
        Formula::Table(
            vec![vec![Formula::Sequence(vec![colored])]],
            TableStyle::default(),
        ),
    ] {
        let error = layout(
            &formula,
            &mut fonts,
            LayoutOptions {
                font_size_px: 18.0,
                script_level: 0,
                display: false,
            },
        )
        .unwrap_err();
        assert_eq!(error, LayoutError::NotLaidOutYet);
        assert_eq!(error.code(), "NOT_IMPLEMENTED");
        assert!(!error.to_string().contains("private"));
    }
}
