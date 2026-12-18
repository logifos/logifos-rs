#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::BoxTree;
use logifos_model::{Formula, MathColor, PresentationStyle, TableStyle};

#[test]
fn colored_rule_constructs_lay_out_with_their_inherited_paint() {
    let bytes = support::FontBuilder::new(
        &[('x', 1), ('q', 1), ('\u{1d465}', 1), ('\u{1d45e}', 1)],
        250,
        false,
    )
    .finish();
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
    // An inherited mathcolor paints the fraction bar in that color and
    // reaches the operands' glyphs.
    let colored = Formula::Styled {
        style: PresentationStyle {
            math_color: Some(MathColor::Red),
            ..Default::default()
        },
        content: Box::new(Formula::Style(vec![Formula::Fraction(
            Box::new(Formula::Symbol("x".into())),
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
        let result = layout(
            &formula,
            &mut fonts,
            LayoutOptions {
                font_size_px: 18.0,
                script_level: 0,
                display: false,
            },
        )
        .unwrap();
        assert!(has_colored_rule(&result.tree, MathColor::Red));
        assert!(result
            .glyphs
            .iter()
            .all(|glyph| glyph.color == Some(MathColor::Red)));
    }
}

fn has_colored_rule(tree: &BoxTree, color: MathColor) -> bool {
    tree.kind() == logifos_layout::BoxKind::ColoredRule(color)
        || tree
            .children()
            .iter()
            .any(|child| has_colored_rule(child.node(), color))
}
