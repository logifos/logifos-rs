//! The mathjax profile's rs#360 residuals, against the grading face: the
//! absolute CSS lengths of `mspace`/`mpadded` resolving at the call's root
//! size, a scripted operator name keeping its operator class, the number
//! token's hyphen-minus and the operator tokens' quote/prime remaps, the
//! `-tex-variant` glyph set, and an authored `frac` rule thickness
//! (`linethickness`). Skips when the fetched font is absent (the reference
//! harness's skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::{
    Formula, FractionRule, Length, LengthUnit, PaddedExtent, PresentationStyle, RuleThickness,
};

const FS: f64 = 18.0;
/// MathJax's pixel in em: the canon page's 16.7015 px/em.
const PX_EM: f64 = 0.479 / 8.0;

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

fn provider(bytes: &[u8], digest: &str, mathjax: bool) -> FontProvider {
    let mut design = Design::new();
    if mathjax {
        design.set_profile(Profile::Mathjax);
    }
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
    assert!((a - b).abs() < 1.5e-3, "{a} vs {b}");
}

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.to_owned())
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.to_owned())
}

fn styled(content: Formula, style: PresentationStyle) -> Formula {
    Formula::Styled {
        style,
        content: Box::new(content),
    }
}

fn fraction(numerator: Formula, denominator: Formula) -> Formula {
    Formula::Fraction(Box::new(numerator), Box::new(denominator))
}

fn mspace(width_px: f64, height_px: f64) -> Formula {
    Formula::Space(
        Some(Length {
            value: width_px,
            unit: LengthUnit::Px,
        }),
        Some(Length {
            value: height_px,
            unit: LengthUnit::Px,
        }),
        None,
    )
}

#[test]
fn absolute_mspace_lengths_resolve_at_the_root_size() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `50px` × `20px` in MathJax's px: 2.99375 em and 1.1975 em at the root
    // size even inside a text-style fraction's script-scaled numerator.
    let width_em = 50.0 * PX_EM;
    let height_em = 20.0 * PX_EM;
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &fraction(mspace(50.0, 20.0), symbol("x")),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let metrics = laid.tree.metrics();
    close_enough(metrics.width(), (width_em + 0.44) * FS);
    // numerator raise: num2 .394 em beats axis .25 + clearance .102.
    close_enough(metrics.height(), (height_em + 0.394) * FS);

    // `x_{<mspace width="50px" height="20px">}`: the subscript keeps the
    // same root-em width; the italic x (U+1D465, advance .559 em, no MathJax
    // ic) gives a .592 em script column (.559 + extra_ic .033) and the
    // script space is .05 em.
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Subscript(Box::new(symbol("x")), Box::new(mspace(50.0, 20.0))),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.592 + width_em + 0.05) * FS);
}

#[test]
fn absolute_mpadded_lengths_resolve_at_the_root_size() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let padded = Formula::PaddedBox {
        content: vec![symbol("x")],
        width: Some(PaddedExtent::parse("50px").unwrap()),
        height: None,
        depth: None,
        left_space: None,
        right_space: None,
        vertical_offset: None,
    };
    let width_em = 50.0 * PX_EM;
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Subscript(Box::new(symbol("x")), Box::new(padded)),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (0.592 + width_em + 0.05) * FS);
}

#[test]
fn a_scripted_operator_name_keeps_its_operator_class() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // `sin^2 x`: the scripted operator name is an operator atom (class OP),
    // so the following x sits a thin space (3/18 em) after the msup.
    let superscript = Formula::Superscript(Box::new(symbol("sin")), Box::new(symbol("2")));
    let mut fonts = provider(&bytes, &digest, true);
    let alone = layout(&superscript, &mut fonts, options(false)).unwrap();
    let msup_width = alone.tree.metrics().width();
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Sequence(vec![superscript, symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let x = laid.glyphs.last().expect("the trailing x glyph");
    close_enough(x.origin.x(), msup_width + 3.0 / 18.0 * FS);

    // The wire decode makes a bare `<mi>sin</mi>` a one-child row around
    // the name Symbol (`Math::Function::Sin`); the script wrapper still
    // sees the mi token and takes the thin space.
    let row = Formula::Superscript(
        Box::new(Formula::Sequence(vec![symbol("sin")])),
        Box::new(symbol("2")),
    );
    let mut fonts = provider(&bytes, &digest, true);
    let alone = layout(&row, &mut fonts, options(false)).unwrap();
    let msup_width = alone.tree.metrics().width();
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Sequence(vec![row, symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(
        laid.glyphs.last().unwrap().origin.x(),
        msup_width + 3.0 / 18.0 * FS,
    );

    // An mrow or mstyle around the mi is not itself an mi: MathJax's
    // `Ws.setTeXclass` leaves the script wrapper Ord, so no thin space. The
    // wire decode makes a bare function name (`<mi>sin</mi>`) a one-child
    // row too, so a MathML mrow around the mi is one row deeper.
    let wrapped = Formula::Superscript(
        Box::new(Formula::Sequence(vec![Formula::Sequence(vec![symbol(
            "sin",
        )])])),
        Box::new(symbol("2")),
    );
    let mut fonts = provider(&bytes, &digest, true);
    let alone = layout(&wrapped, &mut fonts, options(false)).unwrap();
    let msup_width = alone.tree.metrics().width();
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Sequence(vec![wrapped, symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs.last().unwrap().origin.x(), msup_width);

    // A scripted single-character base stays Ord: no thin space.
    let superscript = Formula::Superscript(Box::new(symbol("a")), Box::new(symbol("2")));
    let mut fonts = provider(&bytes, &digest, true);
    let alone = layout(&superscript, &mut fonts, options(false)).unwrap();
    let msup_width = alone.tree.metrics().width();
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Sequence(vec![superscript, symbol("x")]),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(laid.glyphs.last().unwrap().origin.x(), msup_width);
}

#[test]
fn script_pseudo_scripts_take_the_tex_variant_glyphs() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let script_fs = FS * std::f64::consts::FRAC_1_SQRT_2;
    // MathJax's `-tex-variant` is scoped to a pseudo-script `mo` inside an
    // msup/msubsup/mmultiscripts wrapper: a bare `<mo>′</mo>` and a relation
    // in a script position keep the normal glyph.
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(&operator("\u{2032}"), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.296 * FS);

    // `<mo>'</mo>` remaps through `remapPrimes` to U+2032, still the normal
    // glyph outside a script position.
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(&operator("'"), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.296 * FS);
    assert_eq!(laid.glyphs[0].character, '\u{2032}');

    // `<msup><mi>f</mi><mo>′</mo></msup>`: the script prime is minute.var
    // (glyph 1450, advance 0.348 em at the script size) after the base f's
    // 0.577 em + 0.033 extra_ic column.
    let layout_prime = |script: Formula| {
        let mut fonts = provider(&bytes, &digest, true);
        layout(
            &Formula::Superscript(Box::new(symbol("f")), Box::new(script)),
            &mut fonts,
            options(false),
        )
        .unwrap()
    };
    let laid = layout_prime(operator("\u{2032}"));
    let prime = laid.glyphs.last().expect("the prime glyph");
    assert_eq!(prime.glyph.glyph_id, 1450);
    close_enough(prime.origin.x(), 0.610 * FS);
    close_enough(prime.glyph.advance_px, 0.348 * script_fs);
    close_enough(
        laid.tree.metrics().width(),
        (0.610 + 0.05) * FS + 0.348 * script_fs,
    );

    // The quote form takes the same variant glyph.
    let laid = layout_prime(operator("'"));
    assert_eq!(laid.glyphs.last().unwrap().glyph.glyph_id, 1450);

    // A plain msub subscript keeps the normal prime glyph (0.296 em).
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::Subscript(Box::new(symbol("x")), Box::new(operator("\u{2032}"))),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let prime = laid.glyphs.last().expect("the prime glyph");
    assert_ne!(prime.glyph.glyph_id, 1450);
    close_enough(prime.glyph.advance_px, 0.296 * script_fs);
    close_enough(
        laid.tree.metrics().width(),
        (0.592 + 0.05) * FS + 0.296 * script_fs,
    );

    // Both children of an msubsup take the variant.
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &Formula::SubSup(
            Box::new(symbol("x")),
            Box::new(operator("\u{2032}")),
            Box::new(symbol("2")),
        ),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let prime = laid
        .glyphs
        .iter()
        .find(|glyph| glyph.character == '\u{2032}')
        .expect("the subscript prime");
    assert_eq!(prime.glyph.glyph_id, 1450);
    close_enough(prime.origin.x(), 0.592 * FS);

    // A relation as a script child is not a pseudo-script: the normal glyph
    // (0.720 em) is drawn.
    let laid = layout_prime(operator("\u{2208}"));
    let glyph = laid.glyphs.last().expect("the relation glyph");
    close_enough(glyph.glyph.advance_px, 0.720 * script_fs);

    // The default profile draws the normal prime glyph in every position.
    let mut fonts = provider(&bytes, &digest, false);
    let laid = layout(&operator("\u{2032}"), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.296 * FS);
}

#[test]
fn an_authored_fraction_rule_thickness_drives_the_mathjax_geometry() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // Text-style `x/x`: the children are script-sized (the italic x U+1D465
    // is .479 em high and .010 em deep at s = 1/sqrt(2)), `num2` .394 em and
    // `denom2` .345 em set the default shifts; the clearance is 1.5 × the
    // rule thickness.
    let script_x_height = 0.479 * std::f64::consts::FRAC_1_SQRT_2;
    let script_x_depth = 0.010 * std::f64::consts::FRAC_1_SQRT_2;
    let hinted = |rule: Option<FractionRule>| {
        let inner = fraction(symbol("x"), symbol("x"));
        if let Some(rule) = rule {
            styled(
                inner,
                PresentationStyle {
                    fraction_rule: Some(rule),
                    ..PresentationStyle::default()
                },
            )
        } else {
            inner
        }
    };
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(&hinted(None), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().height(), (script_x_height + 0.394) * FS);
    close_enough(laid.tree.metrics().depth(), (0.345 + script_x_depth) * FS);

    // thick: 5/3 × the .068 em rule = .11333 em; the clearance .17 em lifts
    // the numerator to axis + clearance + depth = .427 em.
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &hinted(Some(FractionRule::Named(RuleThickness::Thick))),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(
        laid.tree.metrics().height(),
        (script_x_height + 0.25 + 0.17 + script_x_depth) * FS,
    );

    // A unitless linethickness is a multiple of MathJax's .06 em fallback:
    // 5 × .06 = .3 em, clearance .45 em.
    let mut fonts = provider(&bytes, &digest, true);
    let laid = layout(
        &hinted(Some(FractionRule::Multiple(5.0))),
        &mut fonts,
        options(false),
    )
    .unwrap();
    close_enough(
        laid.tree.metrics().height(),
        (script_x_height + 0.25 + 0.45 + script_x_depth) * FS,
    );
    close_enough(
        laid.tree.metrics().depth(),
        (0.45 - 0.25 + script_x_height + script_x_depth) * FS,
    );

    // The default profile ignores the hint: same geometry with or without.
    let mut fonts = provider(&bytes, &digest, false);
    let plain = layout(&hinted(None), &mut fonts, options(false)).unwrap();
    let mut fonts = provider(&bytes, &digest, false);
    let with_hint = layout(
        &hinted(Some(FractionRule::Named(RuleThickness::Thick))),
        &mut fonts,
        options(false),
    )
    .unwrap();
    assert_eq!(plain.tree.metrics(), with_hint.tree.metrics());
}
