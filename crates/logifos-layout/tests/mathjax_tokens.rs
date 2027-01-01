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
fn an_integral_mi_is_an_identifier_and_an_integral_mo_an_operator() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `<mi>∫</mi>` is MathJax's single-character identifier: the face's
    // uni222B advance (0.684 em), the natural ink box (0.727 / 0.226 em),
    // no operator spacing and no display large-operator growth.
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&symbol("∫"), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.684 * FS);
    close_enough(laid.tree.metrics().height(), 0.727 * FS);
    close_enough(laid.tree.metrics().depth(), 0.226 * FS);

    // `∫ x`: Ord → Ord, no thin space (MathJax's canon: x at 684 units).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("∫"), symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.684 + 0.559) * FS);
    close_enough(laid.glyphs[1].origin.x(), 0.684 * FS);

    // Display style keeps the `<mi>` identifier's natural box.
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&symbol("∫"), &mut fonts, options(true)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.684 * FS);

    // `<mo>∫</mo>` is the operator token: inline it centres on the 0.25 em
    // axis ((0.727 + 0.226) / 2 ± 0.25) and takes the Op spacing, and
    // display style grows it to the `.dsp` variant (advance 1.032 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&operator("∫"), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.684 * FS);
    close_enough(
        laid.tree.metrics().height(),
        (0.727 + 0.226) / 2.0 * FS + 0.25 * FS,
    );
    close_enough(
        laid.tree.metrics().depth(),
        (0.727 + 0.226) / 2.0 * FS - 0.25 * FS,
    );
    close_enough(laid.glyphs[0].origin.y(), 0.727 * FS);

    // `x ∫ y`: Op → the thin space on each side (MathJax canon: ∫ at
    // 725.7 units, y at 1576.3, width 2086.3).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("x"), operator("∫"), symbol("y")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), (0.559 + 3.0 / 18.0) * FS);
    close_enough(
        laid.glyphs[2].origin.x(),
        (0.559 + 3.0 / 18.0 + 0.684 + 3.0 / 18.0) * FS,
    );
    close_enough(
        laid.tree.metrics().width(),
        (0.559 + 3.0 / 18.0 + 0.684 + 3.0 / 18.0 + 0.51) * FS,
    );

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
    let int = symbol("∫");
    let sin = Formula::Sequence(vec![symbol("sin")]);
    let cos = Formula::Sequence(vec![symbol("cos")]);
    let inner = Formula::Sequence(vec![int, sin]);
    let row = Formula::Sequence(vec![inner, operator("="), cos]);
    let root = Formula::Sequence(vec![row]);
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(&root, &mut fonts, options(false)).unwrap();

    // MathJax canon: viewBox width 4570.6 units (82.27 px at 18 px; the
    // rounded 4.5706 em is the exact sum below).
    close_enough(
        laid.tree.metrics().width(),
        (0.684 + 1.256 + 5.0 / 18.0 + 0.72 + 5.0 / 18.0 + 1.355) * FS,
    );
    let xs: Vec<f64> = laid.glyphs.iter().map(|glyph| glyph.origin.x()).collect();
    // MathJax canon: = at 2217.8 units, cos at 3215.6 (the exact sums).
    let equals = 0.684 + 1.256 + 5.0 / 18.0;
    let cosine = equals + 0.72 + 5.0 / 18.0;
    let expected = [
        0.0,   // ∫
        0.684, // sin s
        0.684 + 0.395,
        0.684 + 0.395 + 0.285,
        equals, // =
        cosine, // cos c
        cosine + 0.446,
        cosine + 0.446 + 0.514,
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
    // whole `a sin = x` is 65.62 px (3.6456 em rounded).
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
    close_enough(
        laid.tree.metrics().width(),
        (0.555 + 1.256 + 5.0 / 18.0 + 0.72 + 5.0 / 18.0 + 0.559) * FS,
    );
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

fn styled(content: Formula, style: logifos_model::PresentationStyle) -> Formula {
    Formula::Styled {
        style,
        content: Box::new(content),
    }
}

fn space_style(space: logifos_model::MathSpace, left: bool) -> logifos_model::PresentationStyle {
    let mut style = logifos_model::PresentationStyle::default();
    if left {
        style.left_space = Some(space);
    } else {
        style.right_space = Some(space);
    }
    style
}

#[test]
fn mathjax_relations_and_neutral_bars_take_mathjaxs_dictionary_classes() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `a ∈ A`: MathJax's operator dictionary marks ∈ (U+2208) Rel, where
    // the Core categories the profile used before fell back to the range
    // Bin: thick space (5/18 em) on each side. MathJax canon: ∈ at 832.8
    // units, A at 1830.6, width 2511.6 (2.5116 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("a"), operator("\u{2208}"), symbol("A")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(
        laid.tree.metrics().width(),
        (0.555 + 5.0 / 18.0 + 0.72 + 5.0 / 18.0 + 0.681) * FS,
    );
    close_enough(laid.glyphs[1].origin.x(), (0.555 + 5.0 / 18.0) * FS);
    close_enough(
        laid.glyphs[2].origin.x(),
        (0.555 + 5.0 / 18.0 + 0.72 + 5.0 / 18.0) * FS,
    );

    // `A ⊂ B`: the subset relation is Rel as well (thick both sides).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("A"), operator("\u{2282}"), symbol("B")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(
        laid.tree.metrics().width(),
        (0.681 + 5.0 / 18.0 + 0.72 + 5.0 / 18.0 + 0.593) * FS,
    );

    // `a | b`: the infix `|` is MathJax's neutral Ord entry (lspace 5/18
    // applies only to MathML spacing): no TeX space on either side.
    // MathJax canon: b at 822 units (a .555 + | .267), width 1340.
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("a"), operator("|"), symbol("b")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.555 + 0.267 + 0.518) * FS);
    close_enough(laid.glyphs[2].origin.x(), (0.555 + 0.267) * FS);

    // `12 mod 1234 i`: `<mo>mod</mo>` is MathJax's operator-name rule, Op
    // class: a thin space on each side. MathJax canon: mod at 1156.7,
    // 1234 at 3228.3, i at 5208.3, width 5482.3 (5.4823 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![
            symbol("12"),
            operator("mod"),
            symbol("1234"),
            symbol("i"),
        ]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(
        laid.tree.metrics().width(),
        (0.99 + 3.0 / 18.0 + 1.905 + 3.0 / 18.0 + 1.98 + 0.274) * FS,
    );
    close_enough(laid.glyphs[2].origin.x(), (0.99 + 3.0 / 18.0) * FS);
    close_enough(
        laid.glyphs[5].origin.x(),
        (0.99 + 3.0 / 18.0 + 1.905 + 3.0 / 18.0) * FS,
    );
    close_enough(
        laid.glyphs[9].origin.x(),
        (0.99 + 3.0 / 18.0 + 1.905 + 3.0 / 18.0 + 1.98) * FS,
    );
}

#[test]
fn a_stretchy_fenced_row_is_an_inner_atom() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `max {2,3,5}` (plurimath-testsuite mathml-tokens-037): MathJax's
    // markMrows makes the `{...}` row an Inner atom, so the operator name
    // takes a thin space before it. MathJax canon: the row starts at
    // 1980.7 units (max 1814 + 3/18 em), width 4943 (4.943 em).
    let inner = Formula::Sequence(vec![
        operator("{"),
        symbol("2"),
        operator(","),
        symbol("3"),
        operator(","),
        symbol("5"),
        operator("}"),
    ]);
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("max"), inner]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let brace = (1.814 + 3.0 / 18.0) * FS;
    close_enough(laid.glyphs[3].origin.x(), brace);
    close_enough(laid.glyphs[4].origin.x(), brace + 0.327 * FS);
    close_enough(laid.glyphs[5].origin.x(), brace + (0.327 + 0.495) * FS);
    close_enough(
        laid.glyphs[6].origin.x(),
        brace + (0.327 + 0.495 + 0.245 + 3.0 / 18.0) * FS,
    );
    close_enough(
        laid.tree.metrics().width(),
        (1.814
            + 3.0 / 18.0
            + 0.327
            + 0.495
            + 0.245
            + 3.0 / 18.0
            + 0.495
            + 0.245
            + 3.0 / 18.0
            + 0.495
            + 0.327)
            * FS,
    );

    // `sin(x)`: the parenthesized row is Inner: Op → Inner is a thin
    // space. MathJax canon: the row starts at 1422.7 units (sin 1256 +
    // 3/18 em), width 2695.7 (2.6957 em).
    let parens = Formula::Sequence(vec![operator("("), symbol("x"), operator(")")]);
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("sin"), parens]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[3].origin.x(), (1.256 + 3.0 / 18.0) * FS);
    close_enough(
        laid.tree.metrics().width(),
        (1.256 + 3.0 / 18.0 + 0.357 + 0.559 + 0.357) * FS,
    );

    // `stretchy="false"` parentheses are not the fence markMrows tests:
    // the row is not Inner, and Op → Open is no space. MathJax canon:
    // the row starts at 1256 units, width 2529 (2.529 em).
    let fixed = |text: &str| {
        styled(
            operator(text),
            logifos_model::PresentationStyle {
                stretchy: Some(false),
                ..Default::default()
            },
        )
    };
    let parens = Formula::Sequence(vec![fixed("("), symbol("x"), fixed(")")]);
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("sin"), parens]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[3].origin.x(), 1.256 * FS);
    close_enough(
        laid.tree.metrics().width(),
        (1.256 + 0.357 + 0.559 + 0.357) * FS,
    );
}

#[test]
fn explicit_lspace_rspace_takes_mathjaxs_mathml_spacing() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `x + y` with `+` authored `lspace="1em"`: the explicit side is the
    // authored space, the other side the dictionary's MathML space (4/18
    // for `+`), and no TeX spacing applies (the chain breaks). MathJax
    // canon: + at 1559 units (x 559 + 1 em), y at 2501.2, width 3011.2.
    let plus = styled(
        operator("+"),
        space_style(logifos_model::MathSpace::Em(1.0), true),
    );
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("x"), plus, symbol("y")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), (0.559 + 1.0) * FS);
    close_enough(
        laid.glyphs[2].origin.x(),
        (0.559 + 1.0 + 0.72 + 4.0 / 18.0) * FS,
    );
    close_enough(
        laid.tree.metrics().width(),
        (0.559 + 1.0 + 0.72 + 4.0 / 18.0 + 0.51) * FS,
    );

    // `x + y` with `+` authored `rspace="2em"`: the unset left side takes
    // the dictionary's 4/18. MathJax canon: + at 781.2 units, y at
    // 3501.2, width 4011.2.
    let plus = styled(
        operator("+"),
        space_style(logifos_model::MathSpace::Em(2.0), false),
    );
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("x"), plus, symbol("y")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), (0.559 + 4.0 / 18.0) * FS);
    close_enough(
        laid.glyphs[2].origin.x(),
        (0.559 + 4.0 / 18.0 + 0.72 + 2.0) * FS,
    );
    close_enough(
        laid.tree.metrics().width(),
        (0.559 + 4.0 / 18.0 + 0.72 + 2.0 + 0.51) * FS,
    );

    // `x ⟨XXX⟩ y` with author `rspace="2em"` on a non-operator symbol (the
    // wire carries the hint on a generic Symbol): the operator is not in
    // the dictionary, so its unset left side takes MathJax's MathML
    // default, thick 5/18 (Zr). MathJax canon: mo at 836.8 units (559 +
    // 277.8), y at 4828.8, width 5338.8.
    let xxx = styled(
        symbol("XXX"),
        space_style(logifos_model::MathSpace::Em(2.0), false),
    );
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("x"), xxx, symbol("y")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), (0.559 + 5.0 / 18.0) * FS);
    close_enough(
        laid.glyphs[4].origin.x(),
        (0.559 + 5.0 / 18.0 + 3.0 * 0.664 + 2.0) * FS,
    );
    close_enough(
        laid.tree.metrics().width(),
        (0.559 + 5.0 / 18.0 + 3.0 * 0.664 + 2.0 + 0.51) * FS,
    );
}

#[test]
fn mathjax_measures_the_faces_unicode_space_glyphs() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // MathJax's STIX Two Math font data gives U+2009 the face's 0.125 em
    // advance (the hair space U+200A 0.063 em, U+00A0 0.235 em); the default
    // profile's blank fallback stays the 3/18 thin space.
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Text("\u{2009}".to_owned()),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 0.125 * FS);

    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Text("a\u{2009}b".to_owned()),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.48 + 0.125 + 0.522) * FS);

    // The default profile keeps its blank-space fallback.
    let expected = 3.0 / 18.0 * FS;
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "stix",
            bytes: &bytes[..],
            sha256: &digest[..],
            face_index: 0,
        }],
        &["stix"],
    )
    .unwrap();
    fonts.set_design(Design::new());
    let laid = layout(
        &Formula::Text("\u{2009}".to_owned()),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), expected);
}

#[test]
fn mathjax_pseudoscripts_take_zero_spacing_and_break_the_class_chain() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `a * b` (the wire carries the generic `<mo>*</mo>` as a Symbol): the
    // pseudo-script rule gives it zero lspace/rspace and breaks the class
    // chain, so no Bin spacing on either side. MathJax canon: b at 965
    // units, width 1483 (1.483 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("a"), symbol("*"), symbol("b")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.555 + 0.41 + 0.518) * FS);
    close_enough(laid.glyphs[2].origin.x(), (0.555 + 0.41) * FS);

    // The chain break also suppresses the Ord → Inner thin space a fenced
    // row would otherwise take: `* (x)` is 1.683 em (MathJax 1683 units),
    // the row starting at 410.
    let parens = Formula::Sequence(vec![operator("("), symbol("x"), operator(")")]);
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("*"), parens]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), 0.41 * FS);
    close_enough(
        laid.tree.metrics().width(),
        (0.41 + 0.357 + 0.559 + 0.357) * FS,
    );

    // `* = x`: the trailing relation sees no previous class, so no Ord →
    // Rel thick space before `=`. MathJax canon: `=` at 410, x at 1407.8,
    // width 1966.8 (1.9668 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("*"), operator("="), symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs[1].origin.x(), 0.41 * FS);
    close_enough(
        laid.tree.metrics().width(),
        (0.41 + 0.72 + 5.0 / 18.0 + 0.559) * FS,
    );

    // A prime reaches the engine as an operator token: `a ′ b` sits
    // adjacent, width 1.369 em (MathJax 1369 units, ′ advance 0.296 em).
    let mut fonts = provider(&bytes, &digest);
    let laid = layout(
        &Formula::Sequence(vec![symbol("a"), operator("\u{2032}"), symbol("b")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.555 + 0.296 + 0.518) * FS);
    close_enough(laid.glyphs[2].origin.x(), (0.555 + 0.296) * FS);
}
