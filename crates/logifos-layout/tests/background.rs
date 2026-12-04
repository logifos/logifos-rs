#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::BoxKind;
use logifos_model::{Formula, MathColor, PresentationStyle};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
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

/// Core 3.3.6.2 mathbackground: a painted panel of the content's metrics sits
/// behind it, painted before the content. The SVG emission proof lives in the
/// corpus pipeline test, where the emitter is in scope.
#[test]
fn a_mathbackground_panel_sits_behind_the_content() {
    let mut fonts = provider();
    let formula = Formula::Sequence(vec![Formula::Styled {
        style: PresentationStyle {
            math_background: Some(MathColor::Red),
            ..Default::default()
        },
        content: Box::new(Formula::Style(vec![symbol("x")])),
    }]);
    let laid = layout(
        &formula,
        &mut fonts,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display: false,
        },
    )
    .unwrap();
    let inner = &laid.tree.children()[0].node();
    let panel = &inner.children()[0].node();
    assert_eq!(panel.kind(), BoxKind::Background(MathColor::Red));
    assert_eq!(panel.metrics(), inner.metrics());
    let content = &inner.children()[1].node();
    assert_ne!(content.kind(), BoxKind::Background(MathColor::Red));
}
