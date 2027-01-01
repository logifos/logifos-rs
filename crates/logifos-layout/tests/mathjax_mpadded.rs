//! MathJax's mpadded geometry (rs#301), against the grading face; skips
//! when the fetched font is absent (the reference harness's skip
//! convention). The vectors are MathJax 4.1.3's renders of `<mpadded>`
//! around `<mi>x</mi>` (w .559, ascent .479, depth .010 at 1000 units/em).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutOptions};
use logifos_layout::{BoxKind, BoxTree, Design, Metrics};
use logifos_model::{Formula, MathColor, MathVariant, PaddedExtent, PresentationStyle};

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
        // A signed leading-dot fraction (rs#361).
        ("-.5width", 0.5 * w0),
        ("-.5em", w0 - 500.0),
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
        ("-.5em", -500.0),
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
    for (text, expected) in [
        ("1em", h0 - 1000.0),
        ("+height", 0.0),
        ("-height", 0.0),
        // A signed leading-dot fraction resolves against the named
        // dimension (rs#361): voffset = -0.25 height moves the content
        // down by a quarter of the content's height.
        ("-.25 height", h0 + 0.25 * h0),
    ] {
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

#[test]
fn the_mpadded_box_carries_no_italic_correction() {
    if skip_unless_font() {
        return;
    }
    // MathJax's mpadded wrapper is not a token: its box width is the
    // resolved extent, so the content's italic correction neither leaks
    // into the row nor inflates the box (rs#361).
    let (bytes, digest) = stix().expect("grading face present");
    let mut fonts = provider(&bytes, &digest, mathjax());
    // Upright f: advance 307 units, MathJax italic correction 72 (the
    // math-italic forms carry their ic inside the advance).
    let italic = Formula::Styled {
        style: PresentationStyle {
            math_variant: Some(MathVariant::Normal),
            ..Default::default()
        },
        content: Box::new(Formula::Symbol("f".into())),
    };
    let lone = layout(&italic, &mut fonts, options()).unwrap();
    let outer_width = lone.tree.metrics().width();
    // MathJax's `<mi mathvariant="normal">f</mi>` bbox is 379 units at
    // 1000 units/em: the advance plus its italic correction.
    close_enough(outer_width, 379.0);
    let width = PaddedExtent::parse("2width");
    let mut fonts = provider(&bytes, &digest, mathjax());
    let formula = Formula::Sequence(vec![
        Formula::PaddedBox {
            content: vec![italic],
            width,
            height: None,
            depth: None,
            left_space: None,
            right_space: None,
            vertical_offset: None,
        },
        Formula::Symbol("x".into()),
    ]);
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    // MathJax vector: viewBox width 1317 units; `2width` doubles the
    // child's 379, and x follows at 758.
    close_enough(laid.glyphs[1].origin.x(), 758.0);
    close_enough(laid.tree.metrics().width(), 1317.0);
}

/// Every painted background panel in the tree, in preorder.
fn backgrounds(tree: &BoxTree) -> Vec<(MathColor, Metrics)> {
    let mut out = Vec::new();
    let mut stack = vec![tree];
    while let Some(node) = stack.pop() {
        if let BoxKind::Background(color) = node.kind() {
            out.push((color, node.metrics()));
        }
        for child in node.children().iter().rev() {
            stack.push(child.node());
        }
    }
    out
}

fn panel(color: MathColor, content: Formula) -> Formula {
    Formula::Styled {
        style: PresentationStyle {
            math_background: Some(color),
            ..Default::default()
        },
        content: Box::new(content),
    }
}

#[test]
fn a_phantom_keeps_its_extent_and_paints_only_its_own_panel() {
    if skip_unless_font() {
        return;
    }
    // MathJax's mphantom lays its children out normally (its bbox is
    // theirs), renders none of them, and paints its own mathbackground
    // panel: a child's panel never shows through (rs#361).
    let (bytes, digest) = stix().expect("grading face present");
    let mut fonts = provider(&bytes, &digest, mathjax());
    let formula = panel(
        MathColor::Red,
        Formula::Phantom(vec![panel(MathColor::Blue, symbol())]),
    );
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    assert!(laid.glyphs.is_empty(), "the phantom paints no glyphs");
    let panels = backgrounds(&laid.tree);
    assert_eq!(panels.len(), 1, "only the phantom's own panel survives");
    assert_eq!(panels[0].0, MathColor::Red);
    close_enough(panels[0].1.width(), 559.0);
    close_enough(panels[0].1.height(), 479.0);
    close_enough(panels[0].1.depth(), 10.0);
    // Without a panel the phantom paints nothing at all while keeping the
    // content's extent.
    let mut fonts = provider(&bytes, &digest, mathjax());
    let bare = layout(
        &Formula::Phantom(vec![panel(MathColor::Blue, symbol())]),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(bare.glyphs.is_empty());
    assert!(backgrounds(&bare.tree).is_empty());
    assert!(bare.tree.ink_bounds().is_none());
    close_enough(bare.tree.metrics().width(), 559.0);
    close_enough(bare.tree.metrics().height(), 479.0);
    close_enough(bare.tree.metrics().depth(), 10.0);
}

#[test]
fn an_mpadded_panel_covers_the_resolved_box() {
    if skip_unless_font() {
        return;
    }
    // MathJax's mpadded paints its mathbackground over the resolved box,
    // not the content's shifted bounds; lspace and voffset move only the
    // content (rs#361).
    let (bytes, digest) = stix().expect("grading face present");
    let mut fonts = provider(&bytes, &digest, mathjax());
    let formula = panel(
        MathColor::Red,
        padded(extent("2em"), None, None, extent("0.5em"), extent("0.25em")),
    );
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    let panels = backgrounds(&laid.tree);
    assert_eq!(panels.len(), 1);
    assert_eq!(panels[0].0, MathColor::Red);
    close_enough(panels[0].1.width(), 2000.0);
    close_enough(panels[0].1.height(), 479.0);
    close_enough(panels[0].1.depth(), 10.0);
    close_enough(laid.glyphs[0].origin.x(), 500.0);
    close_enough(laid.glyphs[0].origin.y(), 479.0 - 250.0);
}
