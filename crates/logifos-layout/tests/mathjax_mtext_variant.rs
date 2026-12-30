//! Literal text (`mtext`) and its mathvariant (rs#301 follow-up): the
//! FontStyle wrapper around an mtext token reaches the glyph instead of
//! being overridden by a synthetic normal variant, against the grading
//! face; skips when the fetched font is absent (the reference harness's
//! skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::{Formula, MathVariant, PresentationStyle};

const FS: f64 = 1000.0;

fn stix() -> Option<(Vec<u8>, String)> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf"
    ))
    .ok()?;
    let digest = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        format!("{:x}", hasher.finalize())
    };
    Some((bytes, digest))
}

fn render(formula: &Formula, mathjax: bool) -> Option<Layout> {
    let (bytes, digest) = stix()?;
    let mut design = Design::new();
    if mathjax {
        design.set_profile(Profile::Mathjax);
    }
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "stix",
            bytes: &bytes,
            sha256: &digest,
            face_index: 0,
        }],
        &["stix"],
    )
    .unwrap();
    fonts.set_design(design);
    Some(
        layout(
            formula,
            &mut fonts,
            LayoutOptions {
                font_size_px: FS,
                script_level: 0,
                display: false,
            },
        )
        .unwrap(),
    )
}

fn skip_unless_font() -> bool {
    if stix().is_some() {
        return false;
    }
    eprintln!("STIX Two Math not fetched; skipping");
    true
}

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1.5e-3, "{a} vs {b}");
}

fn styled(variant: MathVariant, content: Formula) -> Formula {
    Formula::Styled {
        style: PresentationStyle {
            math_variant: Some(variant),
            ..PresentationStyle::default()
        },
        content: Box::new(content),
    }
}

#[test]
fn literal_text_is_upright_and_takes_its_enclosing_variant() {
    if skip_unless_font() {
        return;
    }
    // <mtext>A</mtext>: upright, the face's A advance (0.718 em).
    for profile in [false, true] {
        let laid = render(&Formula::Text("A".into()), profile).expect("grading face present");
        assert_eq!(laid.glyphs[0].character, 'A');
        close_enough(laid.tree.metrics().width(), 718.0);
    }
    // <mi>A</mi> keeps the Core single-character identifier italic default.
    let laid = render(&Formula::Symbol("A".into()), false).expect("grading face present");
    assert_eq!(laid.glyphs[0].character, '\u{1d434}');

    // <mtext mathvariant="bold-fraktur">A</mtext> (a FontStyle wrapper
    // around the Text token): the variable glyph U+1D56C, advance 0.771 em.
    let laid = render(
        &styled(MathVariant::BoldFraktur, Formula::Text("A".into())),
        true,
    )
    .expect("grading face present");
    assert_eq!(laid.glyphs[0].character, '\u{1d56c}');
    close_enough(laid.tree.metrics().width(), 771.0);

    // <mtext mathvariant="bold">A</mtext>: U+1D400, advance 0.749 em.
    let laid = render(&styled(MathVariant::Bold, Formula::Text("A".into())), true)
        .expect("grading face present");
    assert_eq!(laid.glyphs[0].character, '\u{1d400}');
    close_enough(laid.tree.metrics().width(), 749.0);

    // A multi-character mtext maps every character of the variant.
    let laid = render(&styled(MathVariant::Bold, Formula::Text("ab".into())), true)
        .expect("grading face present");
    let glyphs: Vec<char> = laid.glyphs.iter().map(|glyph| glyph.character).collect();
    assert_eq!(glyphs, vec!['\u{1d41a}', '\u{1d41b}']);
}
