//! MathJax's stretchy fence geometry (rs#298), against the grading face;
//! skips when the fetched font is absent (the reference harness's skip
//! convention).

use logifos_layout::design::Profile;
use logifos_layout::font::math::Direction;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::{Formula, Length, LengthUnit, PresentationStyle};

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

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: FS,
        script_level: 0,
        display: false,
    }
}

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn em(value: f64) -> Option<Length> {
    Some(Length {
        value,
        unit: LengthUnit::Em,
    })
}

/// A zero-width strut of the given height and depth in em.
fn strut(height: f64, depth: f64) -> Formula {
    Formula::Space(em(0.0), em(height), em(depth))
}

fn row(children: Vec<Formula>) -> Formula {
    Formula::Sequence(children)
}

fn hinted(text: &str, style: PresentationStyle) -> Formula {
    Formula::Styled {
        style,
        content: Box::new(operator(text)),
    }
}

/// `(x)`: both parens take the first size variant (0.933 em, the first at or
/// above `max(C * 0.901, C - 0.3)` with C = 2 * max(h - 0.25, d + 0.25) = 0.5
/// em computed from x's box), centred on the axis: the glyph's own 0.736 em
/// ascent and 0.196 em descent become a 0.716/0.216 em box (STIX Two Math
/// parenleft: 736/-196, advance 357).
#[test]
fn centres_the_natural_fence_on_the_axis() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let x = layout(&symbol("x"), &mut fonts, options()).unwrap();
    let x_w = x.tree.metrics().width();

    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &row(vec![operator("("), symbol("x"), operator(")")]),
        &mut fonts,
        options(),
    )
    .unwrap();
    let paren_w = 0.357 * FS;
    close_enough(laid.tree.metrics().width(), 2.0 * paren_w + x_w);
    close_enough(laid.tree.metrics().height(), 0.716 * FS);
    close_enough(laid.tree.metrics().depth(), 0.216 * FS);
    assert_eq!(laid.glyphs.len(), 3);
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    close_enough(laid.glyphs[0].origin.y(), 0.736 * FS);
    close_enough(laid.glyphs[2].origin.x(), paren_w + x_w);
    close_enough(laid.glyphs[2].origin.y(), 0.736 * FS);
}

/// A 3 ex content (h = 3 * 0.431 = 1.293 em): C = 2 * (1.293 - 0.25) = 2.086
/// em, a = max(2.086 * 0.901, 2.086 - 0.3) = 1.8795 em, so the first variant
/// at or above it is parenleft.s4 (1.907 em, ink 1223/-683, advance 450):
/// box (1.906/2 + 0.25, 1.906/2 - 0.25) = 1.203/0.703 em, width 0.450 em.
#[test]
fn picks_the_first_variant_reaching_the_delimiter_target() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let content = 3.0 * 0.431;
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &row(vec![operator("("), strut(content, 0.0), operator(")")]),
        &mut fonts,
        options(),
    )
    .unwrap();
    // The strut (1.293 em) sets the row's ascent; the fences' centred box
    // (1.906/2 +/- 0.25 = 1.203/0.703 em) sets its depth, and each glyph's
    // baseline sits 0.02 em below the row baseline.
    close_enough(laid.tree.metrics().height(), content * FS);
    close_enough(laid.tree.metrics().depth(), (1.906 / 2.0 - 0.25) * FS);
    close_enough(laid.tree.metrics().width(), 2.0 * 0.450 * FS);
    assert_eq!(laid.glyphs.len(), 2);
    close_enough(laid.glyphs[0].origin.y(), (content - 1.203 + 1.223) * FS);
    close_enough(laid.glyphs[1].origin.x(), 0.450 * FS);
}

/// A 6 ex content (h = 6 * 0.431 = 2.586 em): C = 4.672 em exceeds the
/// largest paren variant (3.821 em), so the STIX Two Math assembly
/// (uni239B top 1272/0, uni239C extender 1250/-1, uni239D bottom 1272/0,
/// advance 484; HDW 736/196/484) assembles: the symmetric box is
/// 4.672/2 +/- 0.25 = 2.586/2.086 em wide 0.484 em; the top piece hangs
/// from the box top (baseline 1.314 em from the top), the bottom piece
/// stands on the box bottom (baseline 4.672 em from the top), and the
/// extender is scaled `L = 1.5 * H / (1250 + 1)` over the gap
/// `H = 4.672 - (1.272 - 0.07) - (1.272 - 0.07) = 2.268 em`.
#[test]
fn assembles_the_paren_like_mathjax() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let content = 6.0 * 0.431;
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &row(vec![operator("("), strut(content, 0.0), operator(")")]),
        &mut fonts,
        options(),
    )
    .unwrap();
    let (h, d) = (2.586 * FS, 2.086 * FS);
    close_enough(laid.tree.metrics().height(), h);
    close_enough(laid.tree.metrics().depth(), d);
    close_enough(laid.tree.metrics().width(), 2.0 * 0.484 * FS);
    // Two parens, three glyphs each: top, bottom, stretched extender.
    assert_eq!(laid.glyphs.len(), 6);
    let glyphs = &laid.glyphs[..3];
    close_enough(glyphs[0].origin.x(), 0.0);
    close_enough(glyphs[0].origin.y(), 1.272 * FS);
    close_enough(glyphs[1].origin.x(), 0.0);
    close_enough(glyphs[1].origin.y(), 4.672 * FS);
    let gap = (4.672 - (1.272 - 0.07) - (1.272 - 0.07)) * FS;
    let scale = 1.5 * gap / 1.251 / FS;
    let offset = (scale * 1.249 * FS - gap) / 2.0;
    let baseline_up = (-0.884 * FS) - offset;
    close_enough(glyphs[2].origin.x(), 0.0);
    close_enough(glyphs[2].origin.y(), h - baseline_up);
    // The extender's outline is scaled in y by `scale`.
    let mut fonts = provider(&bytes, &digest, mathjax());
    let construction = fonts
        .stretch_construction('(', Direction::Vertical)
        .unwrap();
    let extender = construction
        .assembly
        .as_ref()
        .unwrap()
        .parts
        .iter()
        .find(|part| part.extender)
        .unwrap();
    let unscaled = fonts
        .measure_construction_part(&construction, extender.glyph_id, FS)
        .unwrap();
    let original = unscaled.glyph.outline_px.unwrap().contours[0].points[0];
    let scaled = glyphs[2].glyph.outline_px.as_ref().unwrap().contours[0].points[0];
    close_enough(scaled.x, original.x);
    close_enough(scaled.y, original.y * scale);
}

/// `{` with 6 ex content: the four-piece assembly (uni23A7 top 1274/0,
/// uni23AA extender 1000/0, uni23A9 bottom 1274/0, uni23A8 middle 1946/0,
/// advance 600; HDW 736/197/600). The middle piece rides the axis at
/// (0 - 1946)/2 + 0.25 = -0.723 em, leaving 1.223 em above and 0.723 em
/// below the baseline; the two extenders fill 0.159 em each with
/// `L = 0.2385` and `d0 = 0.03975 em`.
#[test]
fn assembles_the_brace_around_its_middle_piece() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let content = 6.0 * 0.431;
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &row(vec![operator("{"), strut(content, 0.0), operator("}")]),
        &mut fonts,
        options(),
    )
    .unwrap();
    let (h, d) = (2.586 * FS, 2.086 * FS);
    close_enough(laid.tree.metrics().height(), h);
    close_enough(laid.tree.metrics().depth(), d);
    close_enough(laid.tree.metrics().width(), 2.0 * 0.600 * FS);
    // Two braces, five glyphs each: top, bottom, middle, two extenders.
    assert_eq!(laid.glyphs.len(), 10);
    let glyphs = &laid.glyphs[..5];
    close_enough(glyphs[0].origin.y(), 1.274 * FS);
    close_enough(glyphs[1].origin.y(), 4.672 * FS);
    close_enough(glyphs[2].origin.y(), (2.586 + 0.723) * FS);
    let gap = 0.159 * FS;
    let offset = (0.2385 * FS - gap) / 2.0;
    close_enough(glyphs[3].origin.y(), h - (1.223 * FS - offset));
    close_enough(glyphs[4].origin.y(), h - (-0.882 * FS - offset));
}

/// `|` (a two-entry stretch: the extender is the whole box, no corner
/// pieces, advance 267, ink 706/-220) around content of h = 1.0 em, d = 0.5
/// em: C = 2 * max(1.0 - 0.25, 0.5 + 0.25) = 1.5 em, the single 0.927 em
/// variant falls short, so the box is 1.0/0.5 em and the bar glyph is
/// scaled over the full 1.5 em with `L = 2.25 / 0.926` and
/// `d0 = (L * 0.486 - 1.5) / 2`.
#[test]
fn stretches_a_bare_bar_from_its_own_glyph() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &row(vec![operator("|"), strut(1.0, 0.5), operator("|")]),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().height(), 1.0 * FS);
    close_enough(laid.tree.metrics().depth(), 0.5 * FS);
    close_enough(laid.tree.metrics().width(), 2.0 * 0.267 * FS);
    assert_eq!(laid.glyphs.len(), 2);
    let scale = 1.5 * 1.5 / 0.926;
    let offset = (scale * 0.486 - 1.5) / 2.0;
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    close_enough(laid.glyphs[0].origin.y(), (1.0 + 0.5 + offset) * FS);
}

/// `⟨` has size variants and no assembly: a 10 em content (C = 19.5 em)
/// takes the largest variant (3.823 em) centred on the axis.
#[test]
fn falls_back_to_the_largest_variant_without_an_assembly() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let construction = fonts
        .stretch_construction('\u{27e8}', Direction::Vertical)
        .unwrap();
    assert!(construction.assembly.is_none());
    let last = *construction.variants.last().unwrap();
    let piece = fonts
        .measure_construction_part(&construction, last.glyph_id, FS)
        .unwrap();
    let total = piece.metrics.height() + piece.metrics.depth();
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &row(vec![operator("\u{27e8}"), strut(10.0, 0.0)]),
        &mut fonts,
        options(),
    )
    .unwrap();
    // The 10 em strut sets the row's ascent; the largest variant's centred
    // box (total/2 +/- 0.25 em) sets its depth.
    close_enough(laid.tree.metrics().height(), 10.0 * FS);
    close_enough(
        laid.tree.metrics().depth(),
        (total / 2.0 - 0.25 * FS).max(0.0),
    );
    close_enough(laid.glyphs[0].glyph.advance_px, piece.glyph.advance_px);
    close_enough(
        laid.glyphs[0].origin.y(),
        (10.0 * FS - (total / 2.0 + 0.25 * FS)) + piece.metrics.height(),
    );
}

/// A `stretchy="false"` paren keeps its glyph and still centres on the axis
/// (the dictionary `symmetric` default): the 0.932 em glyph box becomes
/// 0.716/0.216 em with the glyph baseline 0.736 em below the box top.
#[test]
fn centres_a_fixed_fence_on_the_axis() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let formula = row(vec![
        hinted(
            "(",
            PresentationStyle {
                stretchy: Some(false),
                ..Default::default()
            },
        ),
        symbol("x"),
    ]);
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    close_enough(laid.tree.metrics().height(), 0.716 * FS);
    close_enough(laid.tree.metrics().depth(), 0.216 * FS);
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    close_enough(laid.glyphs[0].origin.y(), 0.736 * FS);
}

/// `symmetric="false"`: the target is h + d (no axis doubling) and the
/// variant keeps its own ink extents: a content of h = 1.0, d = 0.25 em
/// gives C = 1.25, a = max(1.12525, 0.95) = 1.12525 em, so parenleft.s1
/// (1.187 em, 863/-323, advance 381) with a 0.863/0.323 em box.
#[test]
fn keeps_an_asymmetric_fence_uncentred() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let formula = row(vec![
        hinted(
            "(",
            PresentationStyle {
                symmetric: Some(false),
                ..Default::default()
            },
        ),
        strut(1.0, 0.25),
    ]);
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    // The 1 em strut sets the row's ascent; the uncentred variant
    // (0.863/0.323 em) sets its depth and its glyph's baseline rides the
    // row baseline.
    close_enough(laid.tree.metrics().height(), 1.0 * FS);
    close_enough(laid.tree.metrics().depth(), 0.323 * FS);
    close_enough(laid.tree.metrics().width(), 0.381 * FS);
    close_enough(laid.glyphs[0].origin.y(), 1.0 * FS);
}
