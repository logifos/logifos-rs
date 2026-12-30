//! MathJax's mpadded geometry (rs#301), against the grading face; skips
//! when the fetched font is absent (the reference harness's skip
//! convention). The vectors are MathJax 4.1.3's renders of `<mpadded>`
//! around `<mi>x</mi>` (w .559, ascent .479, depth .010 at 1000 units/em).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::{Formula, PaddedExtent};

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

fn render(formula: &Formula) -> Option<Layout> {
    let (bytes, digest) = stix()?;
    let mut fonts = provider(&bytes, &digest, mathjax());
    Some(layout(formula, &mut fonts, options()).unwrap())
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

fn extent(text: &str) -> Option<PaddedExtent> {
    Some(PaddedExtent::parse(text).unwrap_or_else(|| panic!("extent {text}")))
}

fn symbol() -> Formula {
    Formula::Symbol("x".into())
}

fn padded(
    width: Option<PaddedExtent>,
    height: Option<PaddedExtent>,
    depth: Option<PaddedExtent>,
    left_space: Option<PaddedExtent>,
    vertical_offset: Option<PaddedExtent>,
) -> Formula {
    Formula::PaddedBox {
        content: vec![symbol()],
        width,
        height,
        depth,
        left_space,
        right_space: None,
        vertical_offset,
    }
}

fn width_of(width: Option<PaddedExtent>) -> f64 {
    let laid = render(&padded(width, None, None, None, None)).expect("grading face present");
    laid.tree.metrics().width()
}

#[test]
fn extents_place_the_content_the_way_mathjax_does() {
    if skip_unless_font() {
        return;
    }
    // lspace inserts before the content, voffset moves it up inside the
    // box, and the box keeps the authored width, height and depth.
    let laid = render(&padded(
        extent("2em"),
        extent("1em"),
        extent("1em"),
        extent("1em"),
        extent("-1em"),
    ))
    .expect("grading face present");
    let metrics = laid.tree.metrics();
    close_enough(metrics.width(), 2000.0);
    close_enough(metrics.height(), 1000.0);
    close_enough(metrics.depth(), 1000.0);
    let glyph = &laid.glyphs[0];
    close_enough(glyph.origin.x(), 1000.0);
    // The box's baseline is 1em from its top; voffset -1em moves the
    // content a further 1em down.
    close_enough(glyph.origin.y(), 2000.0);
}

#[test]
fn signed_extents_add_the_content_dimension() {
    if skip_unless_font() {
        return;
    }
    let control = render(&symbol()).expect("grading face present");
    let w0 = control.tree.metrics().width();
    let h0 = control.tree.metrics().height();
    close_enough(w0, 559.0);
    close_enough(h0, 479.0);
    for (text, expected) in [
        ("1em", 1000.0),
        ("+1em", w0 + 1000.0),
        ("-1em", (w0 - 1000.0).max(0.0)),
        ("width", w0),
        ("0.5width", 0.5 * w0),
        ("+0.5width", 1.5 * w0),
        ("-0.5width", 0.5 * w0),
        // MathJax's quirk: a bare pseudo-unit word resolves to the base,
        // and the leading sign adds it once more.
        ("+width", 2.0 * w0),
        ("-width", 2.0 * w0),
        ("+height", 2.0 * h0),
        ("50%", 0.5 * w0),
        ("50%height", 0.5 * h0),
        ("2", 2.0 * w0),
        ("0", 0.0),
        ("-5em", 0.0),
    ] {
        let width = width_of(extent(text));
        assert!(
            (width - expected).abs() < 1.5e-3,
            "width {text}: {width} vs {expected}"
        );
    }
    // The other two extents take the same rules.
    let laid = render(&padded(None, extent("+1em"), extent("+1em"), None, None))
        .expect("grading face present");
    let metrics = laid.tree.metrics();
    close_enough(metrics.height(), h0 + 1000.0);
    close_enough(metrics.depth(), 10.0 + 1000.0);
    let laid = render(&padded(None, extent("50%"), extent("2"), None, None))
        .expect("grading face present");
    let metrics = laid.tree.metrics();
    close_enough(metrics.height(), 0.5 * h0);
    close_enough(metrics.depth(), 2.0 * 10.0);
    let laid =
        render(&padded(None, extent("-1em"), None, None, None)).expect("grading face present");
    close_enough(laid.tree.metrics().height(), 0.0);
}

#[test]
fn lspace_and_voffset_are_signed_and_leave_the_box_alone() {
    if skip_unless_font() {
        return;
    }
    let control = render(&symbol()).expect("grading face present");
    let w0 = control.tree.metrics().width();
    let h0 = control.tree.metrics().height();
    let d0 = control.tree.metrics().depth();
    for (text, expected) in [
        ("1em", 1000.0),
        ("-1em", -1000.0),
        ("width", w0),
        ("+width", w0),
        ("-width", w0),
        ("0.5width", 0.5 * w0),
        ("+0.5width", 0.5 * w0),
        ("-0.5width", -0.5 * w0),
        ("50%", 0.0),
        ("thin", 2.0 / 3.0 * 0.068 * FS),
        ("negativethickmathspace", -5.0 / 18.0 * 1000.0),
    ] {
        let laid =
            render(&padded(None, None, None, extent(text), None)).expect("grading face present");
        let metrics = laid.tree.metrics();
        close_enough(metrics.width(), w0);
        close_enough(metrics.height(), h0);
        close_enough(metrics.depth(), d0);
        let actual = laid.glyphs[0].origin.x();
        assert!(
            (actual - expected).abs() < 1.5e-3,
            "lspace {text}: {actual} vs {expected}"
        );
    }
    // A bare pseudo-unit word resolves to the base; lspace and voffset take
    // no leading-sign addition.
    for (text, expected) in [("1em", h0 - 1000.0), ("+height", 0.0), ("-height", 0.0)] {
        let laid =
            render(&padded(None, None, None, None, extent(text))).expect("grading face present");
        let metrics = laid.tree.metrics();
        close_enough(metrics.height(), h0);
        close_enough(metrics.depth(), d0);
        let actual = laid.glyphs[0].origin.y();
        assert!(
            (actual - expected).abs() < 1.5e-3,
            "voffset {text}: {actual} vs {expected}"
        );
    }
}

#[test]
fn named_and_physical_lengths_resolve_at_mathjax_constant() {
    if skip_unless_font() {
        return;
    }
    for (text, expected) in [
        ("thin", 2.0 / 3.0 * 0.068 * FS),
        ("medium", 0.068 * FS),
        ("thick", 5.0 / 3.0 * 0.068 * FS),
        ("normal", 1000.0),
        ("big", 2000.0),
        ("small", 1000.0 / 2.0_f64.sqrt()),
        ("veryverythinmathspace", 1000.0 / 18.0),
        ("thinmathspace", 3.0 / 18.0 * 1000.0),
        ("mediummathspace", 4.0 / 18.0 * 1000.0),
        ("thickmathspace", 5.0 / 18.0 * 1000.0),
        ("4mu", 4.0 / 18.0 * 1000.0),
        ("10pt", 1000.0),
        ("1pc", 1200.0),
        ("1ex", 431.0),
        // At the canon page's 16.7015 px/em (x_height .479, 8 px ex).
        ("16px", 958.0),
        ("1in", 5748.0),
        ("1cm", 1000.0 * 96.0 / 2.54 * 0.479 / 8.0),
    ] {
        let width = width_of(extent(text));
        assert!(
            (width - expected).abs() < 1.5e-3,
            "width {text}: {width} vs {expected}"
        );
    }
}
