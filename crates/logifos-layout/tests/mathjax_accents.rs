//! MathJax's accent geometry (rs#300), against the grading face; skips when
//! the fetched font is absent (the reference harness's skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::{Formula, PresentationStyle};

const FS: f64 = 1000.0;
const SCRIPT_SCALE: f64 = std::f64::consts::FRAC_1_SQRT_2;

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

fn provider(bytes: &[u8], digest: &str, design: Design) -> FontProvider {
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

fn mathjax() -> Design {
    let mut design = Design::new();
    design.set_profile(Profile::Mathjax);
    design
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

fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn text(literal: &str) -> Formula {
    Formula::Text(literal.into())
}

fn styled(formula: Formula, style: PresentationStyle) -> Formula {
    Formula::Styled {
        style,
        content: Box::new(formula),
    }
}

fn formula_variant(formula: Formula, variant: logifos_model::MathVariant) -> Formula {
    Formula::Styled {
        style: PresentationStyle {
            math_variant: Some(variant),
            ..PresentationStyle::default()
        },
        content: Box::new(formula),
    }
}

fn accent(flag: bool) -> PresentationStyle {
    PresentationStyle {
        accent: Some(flag),
        ..PresentationStyle::default()
    }
}

fn stretchy_false() -> PresentationStyle {
    PresentationStyle {
        stretchy: Some(false),
        ..PresentationStyle::default()
    }
}

fn seq(items: Vec<Formula>) -> Formula {
    Formula::Sequence(items)
}

struct Rendered {
    width: f64,
    ascent: f64,
    depth: f64,
    /// (character, x in em, baseline rise above the box baseline in em,
    /// font scale)
    glyphs: Vec<(char, f64, f64, f64)>,
}

fn render(formula: &Formula, display: bool) -> Option<Rendered> {
    let (bytes, digest) = stix()?;
    let mut fonts = provider(&bytes, &digest, mathjax());
    let layout = layout(formula, &mut fonts, options(display)).unwrap();
    let metrics = layout.tree.metrics();
    let glyphs = layout
        .glyphs
        .iter()
        .map(|glyph| {
            (
                glyph.character,
                glyph.origin.x() / FS,
                (metrics.baseline() - glyph.origin.y()) / FS,
                glyph.font_size_px / FS,
            )
        })
        .collect();
    Some(Rendered {
        width: metrics.width() / FS,
        ascent: metrics.height() / FS,
        depth: metrics.depth() / FS,
        glyphs,
    })
}

#[track_caller]
fn expect(
    name: &str,
    formula: &Formula,
    display: bool,
    width: f64,
    ascent: f64,
    depth: f64,
    glyphs: &[(char, f64, f64, f64)],
) {
    let Some(rendered) = render(formula, display) else {
        eprintln!("STIX Two Math not fetched; skipping {name}");
        return;
    };
    close_enough(rendered.width, width);
    close_enough(rendered.ascent, ascent);
    close_enough(rendered.depth, depth);
    assert_eq!(rendered.glyphs.len(), glyphs.len(), "{name}: glyph count");
    for (got, want) in rendered.glyphs.iter().zip(glyphs) {
        assert_eq!(got.0, want.0, "{name}: glyph character");
        close_enough(got.1, want.1);
        close_enough(got.2, want.2);
        close_enough(got.3, want.3);
    }
}

#[test]
fn accent_over_hat_remaps_and_raises_to_x_height() {
    // Vector 1: the dictionary accent, remapped ^ -> U+02C6, keeps the base
    // level; the base bbox rises to x-height, the gap is the accent gap.
    expect(
        "hat stretchy=false",
        &Formula::Over(
            Box::new(symbol("x")),
            Box::new(styled(operator("^"), stretchy_false())),
        ),
        false,
        0.559,
        0.834,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{2c6}', 0.3455 - 0.171, 0.060, 1.0),
        ],
    );
    // Without stretchy=false the dictionary-stretchy hat first reaches a
    // size: target .559, a = min(.559/.901, .859) = .6204, the 1.002 size
    // steps back to the .573 small-op variant.
    expect(
        "hat stretchy",
        &Formula::Over(Box::new(symbol("x")), Box::new(operator("^"))),
        false,
        0.559,
        0.899,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{2c6}', 0.3455 - 0.2865, 0.045, 1.0),
        ],
    );
}

#[test]
fn explicit_accent_true_keeps_the_source_caret() {
    // Vector 2: accent="true" disables the remap: the U+005E caret at the
    // accents-1-ref height 272.
    expect(
        "accent=true",
        &styled(
            Formula::Over(
                Box::new(symbol("x")),
                Box::new(styled(operator("^"), stretchy_false())),
            ),
            accent(true),
        ),
        false,
        0.559,
        1.045,
        0.010,
        &[('\u{1d465}', 0.0, 0.0, 1.0), ('^', 0.1055, 0.272, 1.0)],
    );
}

#[test]
fn tilde_sizes_to_the_small_op_variant() {
    // Vector 4b: U+02DC over x stretches to the .573 variant at baseline
    // -10 (y-up), ascent 801.
    expect(
        "tilde",
        &Formula::Over(Box::new(symbol("x")), Box::new(operator("\u{02dc}"))),
        false,
        0.559,
        0.801,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{2dc}', 0.3455 - 0.2865, -0.010, 1.0),
        ],
    );
}

#[test]
fn wide_accents_size_and_step_back() {
    // Vector 5: hat over abc: target 1.487, a 1.650, the 1.931 size steps
    // back to the 1.495 size3 variant at 271.
    expect(
        "hat over abc",
        &Formula::Over(
            Box::new(seq(vec![symbol("a"), symbol("b"), symbol("c")])),
            Box::new(operator("^")),
        ),
        false,
        1.487,
        1.127,
        0.012,
        &[
            ('\u{1d44e}', 0.0, 0.0, 1.0),
            ('\u{1d44f}', 0.555, 0.0, 1.0),
            ('\u{1d450}', 1.073, 0.0, 1.0),
            ('\u{2c6}', 0.7435 - 0.7475, 0.271, 1.0),
        ],
    );
    // The widest hat falls back to the largest fixed variant (2.384).
    expect(
        "widehat xxxxx",
        &Formula::Over(
            Box::new(seq(vec![
                symbol("x"),
                symbol("x"),
                symbol("x"),
                symbol("x"),
                symbol("x"),
            ])),
            Box::new(operator("^")),
        ),
        false,
        2.795,
        0.901,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{1d465}', 0.559, 0.0, 1.0),
            ('\u{1d465}', 1.118, 0.0, 1.0),
            ('\u{1d465}', 1.677, 0.0, 1.0),
            ('\u{1d465}', 2.236, 0.0, 1.0),
            ('\u{2c6}', 1.3975 - 1.192, 0.045, 1.0),
        ],
    );
}

#[test]
fn accents_with_width_draw_the_fixed_variant() {
    // Vector 9: the overbrace (mathaccentsWithWidth) keeps its width and
    // takes the 1.5 size without the step-back, shifting the base 6.5.
    expect(
        "overbrace abc",
        &Formula::Over(
            Box::new(seq(vec![symbol("a"), symbol("b"), symbol("c")])),
            Box::new(operator("\u{23de}")),
        ),
        false,
        1.5,
        1.154,
        0.012,
        &[
            ('\u{1d44e}', 0.0065, 0.0, 1.0),
            ('\u{1d44f}', 0.5615, 0.0, 1.0),
            ('\u{1d450}', 1.0795, 0.0, 1.0),
            ('\u{23de}', 0.0, 0.219, 1.0),
        ],
    );
    // Vector 10: over a digit the normal size .63 is enough.
    expect(
        "overbrace 1",
        &Formula::Over(Box::new(operator("1")), Box::new(operator("\u{23de}"))),
        false,
        0.63,
        1.079,
        0.0,
        &[('1', 0.0675, 0.0, 1.0), ('\u{23de}', 0.0, 0.153, 1.0)],
    );
    // Vector 11: the underbrace below abc at -61.
    expect(
        "underbrace abc",
        &Formula::Under(
            Box::new(seq(vec![symbol("a"), symbol("b"), symbol("c")])),
            Box::new(operator("\u{23df}")),
        ),
        false,
        1.5,
        0.705,
        0.461,
        &[
            ('\u{1d44e}', 0.0065, 0.0, 1.0),
            ('\u{1d44f}', 0.5615, 0.0, 1.0),
            ('\u{1d450}', 1.0795, 0.0, 1.0),
            ('\u{23df}', 0.0, -0.061, 1.0),
        ],
    );
}

#[test]
fn accent_under_stretches_the_underscore() {
    // Vector 8: \underline{abc}: the `_` (U+005F) assembles to the base
    // width 1487 with HDW height -77 and depth 128.
    expect(
        "underline abc",
        &Formula::Under(
            Box::new(seq(vec![symbol("a"), symbol("b"), symbol("c")])),
            Box::new(operator("_")),
        ),
        false,
        1.487,
        0.705,
        0.265,
        &[
            ('\u{1d44e}', 0.0, 0.0, 1.0),
            ('\u{1d44f}', 0.555, 0.0, 1.0),
            ('\u{1d450}', 1.073, 0.0, 1.0),
            ('_', 0.0, -0.037, 1.0),
            ('_', 0.512, -0.037, 1.0),
        ],
    );
    // Vector 7: accentunder keeps the level and zeroes the width: the tilde
    // normal glyph at 652 below the baseline.
    expect(
        "munder tilde",
        &Formula::Under(
            Box::new(symbol("x")),
            Box::new(styled(operator("~"), stretchy_false())),
        ),
        false,
        0.559,
        0.479,
        0.321,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{2dc}', 0.2795 - 0.1905, -0.754, 1.0),
        ],
    );
}

#[test]
fn limits_use_big_op_spacing_and_script_level() {
    // Vector 14: display sum with limits i=0 and n at script level 1.
    expect(
        "display sum limits",
        &Formula::UnderOver(
            Box::new(operator("\u{2211}")),
            Box::new(seq(vec![symbol("i"), operator("="), operator("0")])),
            Box::new(symbol("n")),
        ),
        true,
        1.112,
        1.5512,
        1.1575,
        &[
            ('\u{2211}', 0.0, -0.0065, 1.0),
            ('\u{1d456}', 0.0296, -1.0497, SCRIPT_SCALE),
            ('=', 0.2233, -1.0497, SCRIPT_SCALE),
            ('0', 0.7324, -1.0497, SCRIPT_SCALE),
            ('\u{1d45b}', 0.3562, 1.1125, SCRIPT_SCALE),
        ],
    );
    // Vector 15: display sum with the underscript alone.
    expect(
        "display sum under i",
        &Formula::Under(Box::new(operator("\u{2211}")), Box::new(symbol("i"))),
        true,
        1.112,
        0.9125,
        1.1561,
        &[
            ('\u{2211}', 0.0, -0.0065, 1.0),
            ('\u{1d456}', 0.4591, -1.0497, SCRIPT_SCALE),
        ],
    );
    // Vector 18: the underscore under a display sum is a level-0 accent
    // under that stretches to the operator width.
    expect(
        "display sum under _ over n",
        &Formula::UnderOver(
            Box::new(operator("\u{2211}")),
            Box::new(operator("_")),
            Box::new(symbol("n")),
        ),
        true,
        1.112,
        1.5512,
        0.6655,
        &[
            ('\u{2211}', 0.0, -0.0065, 1.0),
            ('_', 0.0, -0.4375, 1.0),
            ('_', 0.512, -0.4375, 1.0),
            ('\u{1d45b}', 0.3562, 1.1125, SCRIPT_SCALE),
        ],
    );
}

#[test]
fn stacked_accents_close_the_gap() {
    // Vector 19: a hat over a hat: the inner accent height 1.045 leaves no
    // gap for the outer accent (baseline 736), ascent 1.509.
    expect(
        "double hat",
        &styled(
            Formula::Over(
                Box::new(styled(
                    Formula::Over(
                        Box::new(symbol("x")),
                        Box::new(styled(operator("^"), stretchy_false())),
                    ),
                    accent(true),
                )),
                Box::new(styled(operator("^"), stretchy_false())),
            ),
            accent(true),
        ),
        false,
        0.559,
        1.509,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('^', 0.1055, 0.272, 1.0),
            ('^', 0.0395, 0.736, 1.0),
        ],
    );
}

#[test]
fn large_operator_accents_use_the_centred_box_and_italic_correction() {
    // Vector 20: display sum with a true accent: base box centred at 912.5 /
    // 412.5, caret baseline 705.5, ascent 1.4785.
    expect(
        "display sum hat",
        &styled(
            Formula::Over(
                Box::new(operator("\u{2211}")),
                Box::new(styled(operator("^"), stretchy_false())),
            ),
            accent(true),
        ),
        true,
        1.112,
        1.4785,
        0.4125,
        &[
            ('\u{2211}', 0.0, -0.0065, 1.0),
            ('^', 0.556 - 0.240, 0.7055, 1.0),
        ],
    );
    // Vector 21: display integral: base width .682 + ic .35, the accent
    // shifted by .75 of the ic.
    expect(
        "display int hat",
        &styled(
            Formula::Over(
                Box::new(operator("\u{222b}")),
                Box::new(styled(operator("^"), stretchy_false())),
            ),
            accent(true),
        ),
        true,
        1.032,
        1.989,
        0.923,
        &[
            ('\u{222b}', 0.0, -0.006, 1.0),
            ('^', 0.7785 - 0.240, 1.216, 1.0),
        ],
    );
}

#[test]
fn base_skew_and_italic_correction_shift_the_accent() {
    // Vector 22: upright f: base width .307 + ic .072, the accent shifted
    // by the base's skew .043 and .75 of its ic.
    expect(
        "upright f hat",
        &styled(
            Formula::Over(
                Box::new(formula_variant(
                    symbol("f"),
                    logifos_model::MathVariant::Normal,
                )),
                Box::new(styled(operator("^"), stretchy_false())),
            ),
            accent(true),
        ),
        false,
        0.307,
        1.279,
        0.0,
        &[('f', 0.0, 0.0, 1.0), ('^', 0.2505 - 0.240, 0.506, 1.0)],
    );
    // Vector 24: italic i (sk .083): the accent shifts right by the skew.
    expect(
        "hat over i",
        &Formula::Over(Box::new(symbol("i")), Box::new(operator("^"))),
        false,
        0.274,
        1.020,
        0.009,
        &[
            ('\u{1d456}', 0.0, 0.0, 1.0),
            ('\u{2c6}', 0.220 - 0.171, 0.246, 1.0),
        ],
    );
}

#[test]
fn non_accent_over_uses_spacing1_and_script_scale() {
    // Vector 12: `!` over `=` is not an accent: script level 1, the over gap
    // big_op_spacing3 - the script's signed depth, depth -123 (clamped in
    // the box).
    expect(
        "equals bang",
        &Formula::Over(Box::new(operator("=")), Box::new(operator("!"))),
        false,
        0.720,
        1.1681,
        0.0,
        &[('=', 0.0, 0.0, 1.0), ('!', 0.2599, 0.595, SCRIPT_SCALE)],
    );
    // Vector 13: italic y at script level 1 over italic x.
    expect(
        "x over y",
        &Formula::Over(Box::new(symbol("x")), Box::new(symbol("y"))),
        false,
        0.559,
        1.1864,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{1d466}', 0.0992, 0.7456, SCRIPT_SCALE),
        ],
    );
}

#[test]
fn vector_maps_to_the_combining_arrow_with_dx() {
    // Vector 23: the combining arrow U+20D7 over abc (dictionary accent,
    // not dictionary-stretchy) keeps its accent-map-free form and draws
    // with its dx .221 shifting it right.
    expect(
        "vec",
        &Formula::Over(
            Box::new(seq(vec![symbol("a"), symbol("b"), symbol("c")])),
            Box::new(operator("\u{20d7}")),
        ),
        false,
        1.487,
        1.170,
        0.012,
        &[
            ('\u{1d44e}', 0.0, 0.0, 1.0),
            ('\u{1d44f}', 0.555, 0.0, 1.0),
            ('\u{1d450}', 1.073, 0.0, 1.0),
            ('\u{20d7}', 0.7435 + 0.221, 0.227, 1.0),
        ],
    );
}

#[test]
fn the_source_arrow_stretches_as_a_delimiter_not_the_accent_map() {
    // U+2192 carries WIDEREL's accent and stretchy flags. MathJax's
    // stretchChildren picks the delimiter's own variant before the output
    // remaps an accent (stretch.c supplies the drawn character, bypassing
    // defaultAccentMap's U+2192 -> U+20D7 rewrite), and checkMathAccent
    // keys the mathaccent property on the source character
    // (mathaccentsWithWidth: false, so the arrow keeps its width).
    expect(
        "arrow over x",
        &Formula::Over(Box::new(symbol("x")), Box::new(operator("\u{2192}"))),
        false,
        1.014,
        1.082,
        0.010,
        &[
            // MathJax centres the base in the wider accent box: x at 194.5
            // units (canon viewBox 0 -1082 1014 1092).
            ('\u{1d465}', 0.1945, 0.0, 1.0),
            ('\u{2192}', 0.066, 0.523, 1.0),
        ],
    );
    // A base wider than the .948 fixed size stretches the arrow through its
    // MATH-table assembly: the extender from the left edge, the head at the
    // right edge, the HDW/hd blend giving the stretched box's ascent and
    // descent.
    expect(
        "arrow over xx",
        &Formula::Over(
            Box::new(seq(vec![symbol("x"), symbol("x")])),
            Box::new(operator("\u{2192}")),
        ),
        false,
        1.118,
        0.9717,
        0.010,
        &[
            ('\u{1d465}', 0.0, 0.0, 1.0),
            ('\u{1d465}', 0.559, 0.0, 1.0),
            ('\u{2192}', 0.613, 0.4673, 1.0),
            ('\u{2192}', 0.0, 0.4673, 1.0),
        ],
    );
}

#[test]
fn an_accent_over_mtext_uses_no_italic_correction() {
    // MathJax adds a token's italic correction to the width only for mi and
    // mo; mtext keeps its bare advance, carries no skew or ic as a base,
    // and is not an isCharBase token.
    expect(
        "hat over mtext f",
        &Formula::Over(Box::new(text("f")), Box::new(operator("^"))),
        false,
        0.307,
        1.068,
        0.0,
        &[('f', 0.0, 0.0, 1.0), ('\u{2c6}', -0.0175, 0.294, 1.0)],
    );
    // Two mtext tokens: the next token starts at the advance, with no
    // italic correction between them (307 + 559 units for mtext f + mi x).
    expect(
        "mtext f then x",
        &seq(vec![text("f"), symbol("x")]),
        false,
        0.866,
        0.713,
        0.010,
        &[('f', 0.0, 0.0, 1.0), ('\u{1d465}', 0.307, 0.0, 1.0)],
    );
}

/// Collects the heights of every mathbackground panel in a box tree.
fn background_heights(tree: &logifos_layout::BoxTree) -> Vec<f64> {
    let mut heights = Vec::new();
    if let logifos_layout::BoxKind::Background(_) = tree.kind() {
        heights.push(tree.metrics().height());
    }
    for child in tree.children() {
        heights.extend(background_heights(child.node()));
    }
    heights
}

#[test]
fn an_accent_over_a_backgrounded_base_raises_its_panel() {
    // MathJax's CommonMover accent raise mutates the base wrapper's outer
    // bbox height to x_height, and the base's SVG mathbackground panel is
    // painted over that bbox: a 2px mspace's panel covers the x-height
    // (479 units at 1000/em), and the arrow stretches to the 22px base.
    let base = Formula::Styled {
        style: PresentationStyle {
            math_background: Some(logifos_model::MathColor::parse("#0000ff").unwrap()),
            ..PresentationStyle::default()
        },
        content: Box::new(Formula::Space(
            Some(logifos_model::Length {
                value: 22.0,
                unit: logifos_model::LengthUnit::Px,
            }),
            Some(logifos_model::Length {
                value: 2.0,
                unit: logifos_model::LengthUnit::Px,
            }),
            None,
        )),
    };
    let Some((bytes, digest)) = stix() else {
        eprintln!("STIX Two Math not fetched; skipping backgrounded base raise");
        return;
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &Formula::Over(Box::new(base), Box::new(operator("\u{2192}"))),
        &mut fonts,
        options(false),
    )
    .unwrap();
    let metrics = laid.tree.metrics();
    close_enough(metrics.width() / FS, 1.3172);
    close_enough(metrics.height() / FS, 0.9718);
    close_enough(metrics.depth() / FS, 0.0);
    let heights = background_heights(&laid.tree);
    assert_eq!(heights.len(), 1, "one background panel");
    close_enough(heights[0] / FS, 0.479);
}
