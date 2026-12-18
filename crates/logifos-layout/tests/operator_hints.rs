#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::{Formula, PresentationStyle};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

fn provider() -> FontProvider {
    let mut builder = support::FontBuilder::new(
        &[
            ('x', 1),
            ('y', 1),
            ('∑', 2),
            ('+', 1),
            ('\u{1d465}', 1),
            ('\u{1d466}', 1),
        ],
        250,
        true,
    );
    support::put16(builder.tables.get_mut(b"glyf").unwrap(), 8, 700);
    let bytes = builder.finish();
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

fn under(base: Formula, limit: &str) -> Formula {
    Formula::Under(Box::new(base), Box::new(symbol(limit)))
}

fn styled_operator(text: &str, movable_limits: Option<bool>) -> Formula {
    Formula::Styled {
        style: PresentationStyle {
            movable_limits,
            ..Default::default()
        },
        content: Box::new(operator(text)),
    }
}

/// Core 3.2.4: the sum's dictionary property moves inline limits into
/// scripts; an authored `movablelimits="false"` keeps them beneath.
#[test]
fn authored_movablelimits_false_keeps_inline_limits_under_the_operator() {
    let mut fonts = provider();
    let default = layout(&under(operator("∑"), "y"), &mut fonts, options()).unwrap();
    let authored = layout(
        &under(styled_operator("∑", Some(false)), "y"),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(authored.glyphs[1].origin.x() < default.glyphs[1].origin.x());
    assert!(authored.glyphs[1].origin.y() > authored.glyphs[0].origin.y());
}

/// Core 3.2.4: an operator the dictionary keeps fixed gains movable limits
/// when the author says so.
#[test]
fn authored_movablelimits_true_moves_inline_limits_into_scripts() {
    let mut fonts = provider();
    let default = layout(&under(operator("+"), "y"), &mut fonts, options()).unwrap();
    let authored = layout(
        &under(styled_operator("+", Some(true)), "y"),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(authored.glyphs[1].origin.x() > default.glyphs[1].origin.x());
}
