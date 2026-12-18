#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::{Formula, PresentationStyle, ScriptLevel};

fn provider() -> FontProvider {
    let bytes = support::FontBuilder::new(
        &[
            ('x', 1),
            ('y', 2),
            ('z', 3),
            ('w', 4),
            ('\u{1d465}', 1),
            ('\u{1d466}', 2),
            ('\u{1d467}', 3),
            ('\u{1d464}', 4),
        ],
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

fn options(script_level: u8, display: bool) -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level,
        display,
    }
}

/// The four branches carry four distinct characters.
fn choice() -> Formula {
    Formula::MathChoice {
        display: Box::new(Formula::Symbol("x".into())),
        text: Box::new(Formula::Symbol("y".into())),
        script: Box::new(Formula::Symbol("z".into())),
        script_script: Box::new(Formula::Symbol("w".into())),
    }
}

fn rendered_character(formula: &Formula, options: LayoutOptions) -> char {
    let mut fonts = provider();
    layout(formula, &mut fonts, options).unwrap().glyphs[0].character
}

#[test]
fn the_style_selects_the_branch() {
    // Each branch is a single-character identifier: the Core italic default
    // renders the scripted character.
    assert_eq!(
        rendered_character(&choice(), options(0, false)),
        '\u{1d466}'
    );
    assert_eq!(rendered_character(&choice(), options(0, true)), '\u{1d465}');
    assert_eq!(rendered_character(&choice(), options(1, true)), '\u{1d467}');
    assert_eq!(
        rendered_character(&choice(), options(2, false)),
        '\u{1d464}'
    );
    assert_eq!(rendered_character(&choice(), options(3, true)), '\u{1d464}');
}

/// An mstyle script level reaches the construct through the wrapper.
#[test]
fn an_authored_script_level_selects_the_branch() {
    let wrapped = Formula::Styled {
        style: PresentationStyle {
            script_level: Some(ScriptLevel::Add(1)),
            ..PresentationStyle::default()
        },
        content: Box::new(Formula::Sequence(vec![choice()])),
    };
    assert_eq!(rendered_character(&wrapped, options(0, false)), '\u{1d467}');
}
