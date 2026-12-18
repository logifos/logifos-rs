#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::Formula;

fn literal(text: &str, left_quote: Option<&str>, right_quote: Option<&str>) -> Formula {
    Formula::StringLiteral {
        text: text.into(),
        left_quote: left_quote.map(Into::into),
        right_quote: right_quote.map(Into::into),
    }
}

fn provider() -> FontProvider {
    let bytes = support::FontBuilder::new(
        &[('"', 1), ('x', 2), ('\'', 3), ('\u{1d465}', 2)],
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

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

/// Core 3.2.3: a string literal renders as its quote characters around the
/// exact text; the default quote is the quotation mark.
#[test]
fn a_string_literal_renders_with_its_quotes() {
    let mut fonts = provider();
    let laid = layout(&literal("x", None, None), &mut fonts, options()).unwrap();
    assert_eq!(laid.glyphs.len(), 3);
    let characters: Vec<char> = laid.glyphs.iter().map(|glyph| glyph.character).collect();
    assert_eq!(characters, ['"', 'x', '"']);
}

/// Core 3.2.3: the authored quote characters replace the default, the
/// empty string included.
#[test]
fn authored_quotes_replace_the_default() {
    let mut fonts = provider();
    let laid = layout(&literal("x", Some("'"), Some("")), &mut fonts, options()).unwrap();
    let characters: Vec<char> = laid.glyphs.iter().map(|glyph| glyph.character).collect();
    assert_eq!(characters, ['\'', 'x']);
}
