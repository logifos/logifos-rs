//! The mathjax profile's inline integral sign and function-class tokens
//! (rs#357), against the grading face; skips when the fetched font is
//! absent (the reference harness's skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::Formula;

const FS: f64 = 18.0;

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

fn provider(bytes: &[u8], digest: &str) -> FontProvider {
    let mut design = Design::new();
    design.set_profile(Profile::Mathjax);
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "stix",
            bytes,
            sha256: digest,
            face_index: 0,
        }],
        &["stix"],
    )
    .unwrap();
    fonts.set_design(design);
    fonts
}

fn options(display: bool) -> LayoutOptions {
    LayoutOptions {
        font_size_px: FS,
        script_level: 0,
        display,
    }
}

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.to_owned())
}

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.to_owned())
}

#[test]
fn an_inline_integral_sign_is_an_identifier_atom() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // The face's uni222B advance is 0.684 em; the inline integral is
    // MathJax's single-character `<mi>∫</mi>`: no operator spacing and no
    // axis-centred large-operator box.
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&operator("∫"), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.684 * FS);
    close_enough(laid.tree.metrics().height(), 0.727 * FS);
    close_enough(laid.tree.metrics().depth(), 0.226 * FS);

    // `∫ x`: Ord → Ord, no thin space (MathJax's canon: x at 684 units).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![operator("∫"), symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.684 + 0.559) * FS);
    close_enough(laid.glyphs[1].origin.x(), 0.684 * FS);

    // Display style keeps the large-operator token: the `.dsp` variant
    // (advance 1.032 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&operator("∫"), &mut fonts, options(true)).unwrap();
    close_enough(laid.tree.metrics().width(), 1.032 * FS);
}

#[test]
fn an_operator_name_before_a_relation_turns_ord_across_the_row() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // plurimath-testsuite mathml-tokens-061: `<mrow><mrow><mi>∫</mi>
    // <mi>sin</mi></mrow><mo>=</mo><mi>cos</mi></mrow>`. MathJax's inner
    // row's `sin` (autoOP) is turned Ord by the outer `=`, and the integral
    // mi is Ord, so ∫ and sin sit adjacent (sin at 684 units = 0.684 em).
    let int = Formula::Sequence(vec![operator("∫")]);
    let sin = Formula::Sequence(vec![symbol("sin")]);
    let cos = Formula::Sequence(vec![symbol("cos")]);
    let inner = Formula::Sequence(vec![int, sin]);
    let row = Formula::Sequence(vec![inner, operator("="), cos]);
    let root = Formula::Sequence(vec![row]);
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&root, &mut fonts, options(false)).unwrap();

    // MathJax canon: viewBox width 4570.6 units = 4.5706 em.
    close_enough(laid.tree.metrics().width(), 4.5706 * FS);
    let xs: Vec<f64> = laid.glyphs.iter().map(|glyph| glyph.origin.x()).collect();
    let expected = [
        0.0,   // ∫
        0.684, // sin s
        0.684 + 0.395,
        0.684 + 0.395 + 0.285,
        2.2178, // =
        3.2156, // cos c
        3.2156 + 0.446,
        3.2156 + 0.446 + 0.514,
    ];
    assert_eq!(xs.len(), expected.len());
    for (x, em) in xs.iter().zip(expected) {
        close_enough(*x, em * FS);
    }
}

#[test]
fn a_scripted_integral_keeps_the_operator_class() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `<msubsup><mo>∫</mo>0 1</msubsup> f` (plurimath-testsuite
    // mathml-scripts-005): the scripted operator is MathJax's MmlMo
    // integral, class OP, so the following `f` sits a thin space after it.
    // Only a bare inline integral token is the single-character `<mi>`.
    let scripted = Formula::SubSup(
        Box::new(operator("∫")),
        Box::new(symbol("0")),
        Box::new(symbol("1")),
    );
    let mut fonts = provider(&bytes, &digest);
    let alone = layout(&scripted, &mut fonts, options(false)).unwrap();
    let width = alone.tree.metrics().width();
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![scripted, symbol("f")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let f = laid.glyphs.last().expect("the trailing f glyph");
    close_enough(f.origin.x(), width + 3.0 / 18.0 * FS);
}

#[test]
fn function_class_names_take_mathjax_upright_mi_widths() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // Multi-character mi text is the upright face's glyph advances: sin
    // 1.256 em, cos 1.355 em, max 1.814 em (the last 'x' carries MathJax's
    // 0.003 em ic), arcsin 2.562 em.
    for (text, em) in [
        ("sin", 1.256),
        ("cos", 1.355),
        ("max", 1.814),
        ("arcsin", 2.562),
    ] {
        let mut fonts = provider(&bytes, &digest);
        let laid = layout(&symbol(text), &mut fonts, options(false)).unwrap();
        close_enough(laid.tree.metrics().width(), em * FS);
    }

    // autoOP spacing: `sin x` is Op → Ord, a thin space (MathJax: x at
    // 1422.7 units); `a sin` is Ord → Op, a thin space (sin at 721.7);
    // `a sin` in a nested row followed by `=` is the autoOP adjustment:
    // sin turns Ord, so `a` and `sin` sit adjacent (sin at 555) and the
    // whole `a sin = x` is 3.6456 em.
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("sin"), symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[3].origin.x(), (1.256 + 3.0 / 18.0) * FS);

    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("a"), symbol("sin")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), (0.555 + 3.0 / 18.0) * FS);

    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![
            Formula::Sequence(vec![symbol("a"), symbol("sin")]),
            operator("="),
            symbol("x"),
        ]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 3.6456 * FS);
    close_enough(laid.glyphs[1].origin.x(), 0.555 * FS);

    // A trailing operator takes the dictionary's infix class (the postfix
    // form has no entry): the `+` after an operator name binds nothing, so
    // it sits adjacent (MathJax: `sin +` is 1976 units = 1.976 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("sin"), operator("+")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 1.976 * FS);
    close_enough(laid.glyphs[3].origin.x(), 1.256 * FS);
}
