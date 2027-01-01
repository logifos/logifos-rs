//! MathJax's radical geometry (rs#297), against the grading face; skips
//! when the fetched font is absent (the reference harness's skip
//! convention).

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
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

/// Inline `√x`: the first fixed variant (the face's `√`, advance 0.794 em
/// plus MathJax's 0.035 em italic correction), stretched to the radicand's
/// height plus MathJax's rule thickness, `surd_height` and `x_height`/4
/// (the inline clearance is the rule thickness): getPQ centres the
/// overshoot, and the box's ascent is the rule top plus `surd_height`.
#[test]
fn stretches_the_surd_to_the_radicand() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let x = Formula::Symbol("x".into());
    let mut fonts = provider(&bytes, &digest, mathjax());
    let base = layout(&x, &mut fonts, options(false)).unwrap();
    let (base_w, base_h, base_d) = (
        base.tree.metrics().width(),
        base.tree.metrics().height(),
        base.tree.metrics().depth(),
    );
    let t = 0.068 * FS;
    let s = 0.068 * FS;
    let p = t;
    let surd_h = base_h + base_d + t + s + p / 4.0;
    // The first fixed variant (advance 1.188 em) is enough.
    assert!(surd_h < 1.188 * FS);

    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&Formula::Sqrt(Box::new(x)), &mut fonts, options(false)).unwrap();
    // The variant glyph's own ink: 0.922 em above the baseline, 0.265 below.
    let (h, d) = (0.922 * FS, 0.265 * FS);
    let q = (h + d - (surd_h - t - s - p / 2.0)) / 2.0;
    let big_h = base_h + q + t;
    let ascent = big_h + s;
    let descent = base_d.max(h + d - big_h);
    close_enough(laid.tree.metrics().width(), (0.794 + 0.035) * FS + base_w);
    close_enough(laid.tree.metrics().height(), ascent);
    close_enough(laid.tree.metrics().depth(), descent);
    assert_eq!(laid.glyphs.len(), 2);
    // The surd sits at the box's left, its top at the rule top; x follows
    // the surd's advance on the baseline.
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    close_enough(laid.glyphs[0].origin.y(), ascent - big_h + h);
    close_enough(laid.glyphs[1].origin.x(), (0.794 + 0.035) * FS);
    close_enough(laid.glyphs[1].origin.y(), ascent);
}

/// A display sum with limits under a radical: the required height passes
/// the face's largest fixed variant (2.892 em) into the assembly, where
/// MathJax's STIX Two font data rounds it up to `2.2 + k * 0.65` em
/// (`fullExt`) — 3.5 em here — takes the stretched box's depth as the
/// normal surd's share (`HDW` .922/.265), hangs the top piece (0.641 em),
/// stands the bottom piece (1.899/.005 em) on the box bottom, and scales
/// the extender glyph (0.650 em) to the gap the `VFUZZ` (0.07 em) overlaps
/// leave.
#[test]
fn assembles_the_surd_like_mathjax() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let sum = Formula::UnderOver(
        Box::new(Formula::Operator("∑".into())),
        Box::new(Formula::Sequence(vec![
            Formula::Symbol("i".into()),
            Formula::Operator("=".into()),
            Formula::Symbol("0".into()),
        ])),
        Box::new(Formula::Symbol("n".into())),
    );
    let mut fonts = provider(&bytes, &digest, mathjax());
    let base = layout(&sum, &mut fonts, options(true)).unwrap();
    let (base_w, base_h, base_d) = (
        base.tree.metrics().width(),
        base.tree.metrics().height(),
        base.tree.metrics().depth(),
    );
    let t = 0.068 * FS;
    let s = 0.068 * FS;
    let p = 0.479 * FS;
    let surd_h = base_h + base_d + t + s + p / 4.0;
    assert!(surd_h > 2.892 * FS);

    let extended_em = 2.2 + ((surd_h / FS - 2.2) / 0.65).ceil() * 0.65;
    close_enough(extended_em, 3.5);
    let extended = extended_em * FS;
    let mut fonts = provider(&bytes, &digest, mathjax());
    let normal = fonts.measure('√', FS).unwrap().metrics;
    let d = normal.depth() * extended / (normal.height() + normal.depth());
    let h = extended - d;
    let q = (extended - (surd_h - t - s - p / 2.0)) / 2.0;
    let big_h = base_h + q + t;
    let ascent = big_h + s;
    let descent = base_d.max(extended - big_h);
    let surd_w = 1.212 * FS;
    let laid = layout(&Formula::Sqrt(Box::new(sum)), &mut fonts, options(true)).unwrap();
    close_enough(laid.tree.metrics().width(), surd_w + base_w);
    close_enough(laid.tree.metrics().height(), ascent);
    close_enough(laid.tree.metrics().depth(), descent);
    assert_eq!(laid.glyphs[0].character, '√');
    assert_eq!(laid.glyphs[1].character, '√');
    assert_eq!(laid.glyphs[2].character, '√');
    let surd_top = ascent - big_h;
    // Top piece: 0.641 em tall, its top on the box top.
    close_enough(laid.glyphs[0].origin.y(), surd_top + 0.641 * FS);
    // Bottom piece: 0.005 em of depth, its bottom on the box bottom.
    close_enough(laid.glyphs[1].origin.y(), surd_top + extended - 0.005 * FS);
    // Extender: scaled 1.5 * gap / 0.650 to fill the fuzzed gap, its
    // unscaled baseline placed where that gap starts.
    let fuzz = 0.07 * FS;
    let top_adjusted = 0.641 * FS - fuzz;
    let bottom_adjusted = (1.899 + 0.005) * FS - fuzz;
    let gap = extended - top_adjusted - bottom_adjusted;
    let scale = 1.5 * gap / (0.650 * FS);
    let offset = (scale * 0.650 * FS - gap) / 2.0;
    let baseline_up = bottom_adjusted - d - offset;
    close_enough(laid.glyphs[2].origin.x(), 0.0);
    close_enough(laid.glyphs[2].origin.y(), surd_top + h - baseline_up);
    // The extender's outline is scaled vertically by `scale`: its 0.650 em
    // glyph reaches 0.650 * scale em above the baseline.
    let outline = laid.glyphs[2].glyph.outline_px.as_ref().unwrap();
    let top = outline
        .contours
        .iter()
        .flat_map(|contour| &contour.points)
        .map(|point| point.y)
        .fold(f64::NEG_INFINITY, f64::max);
    close_enough(top, 0.650 * FS * scale);
}

/// MathJax's radicand bbox width carries the trailing token's italic
/// correction: upright f (advance 0.307 em, ic 0.072 em) makes the msqrt
/// 1.208 em wide (surd 0.829 plus 0.379) with a 0.379 em overbar, where the
/// bare advance would give 1.136 (rs#361).
#[test]
fn the_radicand_italic_correction_widens_the_radical() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    fn has_rule(tree: &logifos_layout::BoxTree, width: f64) -> bool {
        (tree.kind() == logifos_layout::BoxKind::Rule
            && (tree.metrics().width() - width).abs() < 1e-6)
            || tree
                .children()
                .iter()
                .any(|child| has_rule(child.node(), width))
    }
    let radicand = Formula::Styled {
        style: logifos_model::PresentationStyle {
            math_variant: Some(logifos_model::MathVariant::Normal),
            ..Default::default()
        },
        content: Box::new(Formula::Symbol("f".into())),
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &Formula::Sqrt(Box::new(radicand)),
        &mut fonts,
        options(false),
    )
    .unwrap();
    // MathJax vector: viewBox 0 -1094.5 1208 1255, overbar width 379.
    let metrics = laid.tree.metrics();
    assert!(
        (metrics.width() / FS - 1.208).abs() < 1.5e-3,
        "width {}",
        metrics.width() / FS
    );
    assert!(
        (metrics.total_height() / FS - 1.255).abs() < 1.5e-3,
        "total height {}",
        metrics.total_height() / FS
    );
    assert!(has_rule(&laid.tree, 0.379 * FS), "overbar width 0.379 em");
}
