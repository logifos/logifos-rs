//! MathJax's display large-operator placement and limit gaps (rs#296),
//! against the grading face; skips when the fetched font is absent (the
//! reference harness's skip convention).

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

#[test]
fn centres_large_operators_on_the_axis() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    // Display sum: the -largeop variant (advance 1.112 em), centred on the
    // 0.25 em axis with the glyph's own ascent from the box top.
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&Formula::Operator("∑".into()), &mut fonts, options(true)).unwrap();
    close_enough(laid.tree.metrics().width(), 1.112 * FS);
    close_enough(
        laid.tree.metrics().height(),
        (0.919 + 0.406) / 2.0 * FS + 0.25 * FS,
    );
    close_enough(
        laid.tree.metrics().depth(),
        (0.919 + 0.406) / 2.0 * FS - 0.25 * FS,
    );
    close_enough(laid.glyphs[0].origin.y(), 0.919 * FS);
    close_enough(laid.glyphs[0].origin.x(), 0.0);

    // Inline: the face's own glyph, still centred on the axis (h .765,
    // d .265 em).
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&Formula::Operator("∑".into()), &mut fonts, options(false)).unwrap();
    close_enough(laid.tree.metrics().width(), 0.936 * FS);
    close_enough(
        laid.tree.metrics().height(),
        (0.782 + 0.248) / 2.0 * FS + 0.25 * FS,
    );
    close_enough(
        laid.tree.metrics().depth(),
        (0.782 + 0.248) / 2.0 * FS - 0.25 * FS,
    );
    close_enough(laid.glyphs[0].origin.y(), 0.782 * FS);

    // Display integral: the .dsp variant (advance 1.032 em, ascent 1.429,
    // descent .917).
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&Formula::Operator("∫".into()), &mut fonts, options(true)).unwrap();
    close_enough(laid.tree.metrics().width(), 1.032 * FS);
    close_enough(
        laid.tree.metrics().height(),
        (1.429 + 0.917) / 2.0 * FS + 0.25 * FS,
    );
    close_enough(
        laid.tree.metrics().depth(),
        (1.429 + 0.917) / 2.0 * FS - 0.25 * FS,
    );
    close_enough(laid.glyphs[0].origin.y(), 1.429 * FS);
}

#[test]
fn places_limits_with_mathjax_gaps() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let script_fs = FS * std::f64::consts::FRAC_1_SQRT_2;
    let mut measure = provider(&bytes, &digest, mathjax());
    let a = measure.measure('\u{1d44e}', script_fs).unwrap().metrics;
    let b = measure.measure('\u{1d44f}', script_fs).unwrap().metrics;

    // Display ∫ with limits: the base is the centred .dsp integral
    // (1.429/0.917 em, ic 0.35 em); MathJax's getOverKU/getUnderKV gaps,
    // 0.1 em big_op_spacing5, and the 0.75 ic skew of the limits.
    let formula = Formula::UnderOver(
        Box::new(Formula::Operator("∫".into())),
        Box::new(Formula::Symbol("a".into())),
        Box::new(Formula::Symbol("b".into())),
    );
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&formula, &mut fonts, options(true)).unwrap();

    let ag = 1.429 * FS;
    let dg = 0.917 * FS;
    let base_h = (ag + dg) / 2.0 + 0.25 * FS;
    let base_d = (ag + dg) / 2.0 - 0.25 * FS;
    let base_w = 1.032 * FS;
    let skew = 0.75 * 0.35 * FS;
    let z = 0.1 * FS;
    let over_k = (0.111 * FS).max(0.2 * FS - b.depth().max(0.0));
    let u = base_h + over_k + b.depth();
    let under_k = (0.167 * FS).max(0.6 * FS - a.height());
    let v = -(base_d + under_k + a.height());
    let width = base_w.max(a.width()).max(b.width());
    let dx_under = (width - a.width()) / 2.0 - skew;
    let dx_over = (width - b.width()) / 2.0 + skew;
    let ascent = base_h.max(u + b.height()) + z;
    let descent = base_d.max(-v + a.depth()) + z;

    close_enough(laid.tree.metrics().width(), width);
    close_enough(laid.tree.metrics().height(), ascent);
    close_enough(laid.tree.metrics().depth(), descent);
    // Glyph order: base, under, over.
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    // The base glyph's own ascent sits ag above its line baseline, which
    // is the box baseline (ascent) in the centred box.
    close_enough(laid.glyphs[0].origin.y(), ascent - base_h + ag);
    close_enough(laid.glyphs[1].origin.x(), dx_under);
    close_enough(laid.glyphs[1].origin.y(), ascent - v);
    close_enough(laid.glyphs[2].origin.x(), dx_over);
    close_enough(laid.glyphs[2].origin.y(), ascent - u);
}
