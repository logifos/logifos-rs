//! MathJax's `merror` box under the `mathjax` profile (rs#315): the yellow
//! panel and red ink of an authored merror, and the placeholder box of the
//! error text MathJax draws for a malformed element.
//!
//! The geometry vectors are MathJax 4.1.3's headless canon: an arity
//! violation's merror is 0.6 em per character of the kind name wide, 0.75 em
//! above the baseline and 0.2 em below it, its label drawn at 0.958 em
//! (`2 x_height`, the STIX Two Math `x_height` .479).

#[allow(dead_code)]
mod support;

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutOptions};
use logifos_layout::{BoxKind, BoxTree, Design};
use logifos_model::{Formula, MathColor};

const FS: f64 = 18.0;
/// MathJax's STIX Two Math `x_height`, the label size's base.
const X_HEIGHT: f64 = 0.479;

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

/// A synthetic face carrying the letters the error labels need, so the
/// geometry tests run without the fetched grading face.
fn synthetic() -> FontProvider {
    let bytes = support::FontBuilder::new(
        &[
            ('m', 1),
            ('r', 2),
            ('o', 3),
            ('t', 4),
            ('x', 1),
            ('\u{1d465}', 1),
            ('A', 1),
        ],
        250,
        true,
    )
    .finish();
    let hash = support::digest(&bytes);
    FontProvider::new(
        &[FontResource {
            id: "test",
            sha256: &hash,
            bytes: &bytes,
            face_index: 0,
        }],
        &["test"],
    )
    .unwrap()
}

fn stix() -> Option<FontProvider> {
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
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "stix",
            sha256: &digest,
            bytes: &bytes,
            face_index: 0,
        }],
        &["stix"],
    )
    .unwrap();
    fonts.set_design(mathjax());
    Some(fonts)
}

fn laid_with(formula: &Formula, mut fonts: FontProvider, design: Option<Design>) -> Layout {
    if let Some(design) = design {
        fonts.set_design(design);
    }
    layout(formula, &mut fonts, options()).unwrap()
}

fn laid(formula: &Formula, design: Option<Design>) -> Layout {
    laid_with(formula, synthetic(), design)
}

/// The background panel the merror wrapper composed behind its content.
fn panel_of(tree: &BoxTree) -> Option<&BoxTree> {
    for child in tree.children() {
        let node = child.node();
        if matches!(node.kind(), BoxKind::Background(color) if color == MathColor::Hex(0xffff00)) {
            return Some(node);
        }
        if let Some(found) = panel_of(node) {
            return Some(found);
        }
    }
    None
}

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

#[test]
fn an_authored_merror_paints_a_yellow_panel_and_red_ink() {
    let plain = Formula::Sequence(vec![Formula::Symbol("x".into())]);
    let merror = Formula::ErrorGroup(vec![Formula::Symbol("x".into())]);
    let laid_plain = laid(&plain, Some(mathjax()));
    let laid_merror = laid(&merror, Some(mathjax()));
    // The box is the content's; the panel spans it and paints first.
    assert_eq!(laid_merror.tree.metrics(), laid_plain.tree.metrics());
    let panel = panel_of(&laid_merror.tree).expect("a yellow panel");
    assert_eq!(panel.metrics(), laid_merror.tree.metrics());
    assert_eq!(laid_merror.glyphs.len(), 1);
    assert_eq!(laid_merror.glyphs[0].color, Some(MathColor::Red));
    // The glyph keeps its place under the panel's red paint.
    assert_eq!(laid_merror.glyphs[0].origin, laid_plain.glyphs[0].origin);

    // The default profile is unchanged: no panel, no paint.
    let laid_plain_default = laid(&plain, None);
    let laid_merror_default = laid(&merror, None);
    assert_eq!(
        laid_merror_default.tree.metrics(),
        laid_plain_default.tree.metrics()
    );
    assert_eq!(laid_merror_default.glyphs, laid_plain_default.glyphs);
    assert!(panel_of(&laid_merror_default.tree).is_none());
}

/// An arity violation's error text: the placeholder box is 0.6 em per
/// character of the kind name wide, 0.75 em high and 0.2 em deep (MathJax's
/// headless `measureTextNode` placeholder), the label drawn red at
/// explicit-font size on the box baseline from the left edge.
#[test]
fn a_merror_text_is_the_mathjax_placeholder_box() {
    let text = Formula::ErrorGroup(vec![Formula::Text("mroot".into())]);
    let laid_merror = laid(&text, Some(mathjax()));
    let metrics = laid_merror.tree.metrics();
    close_enough(metrics.width(), 0.6 * 5.0 * FS);
    close_enough(metrics.height(), 0.75 * FS);
    close_enough(metrics.depth(), 0.2 * FS);
    // The panel spans the box.
    let panel = panel_of(&laid_merror.tree).expect("a yellow panel");
    assert_eq!(panel.metrics(), metrics);
    // Five letters at 2 x_height em, red, on the baseline, left to right.
    assert_eq!(laid_merror.glyphs.len(), 5);
    let label = 2.0 * X_HEIGHT * FS;
    let mut x = 0.0;
    for glyph in &laid_merror.glyphs {
        close_enough(glyph.font_size_px, label);
        assert_eq!(glyph.color, Some(MathColor::Red));
        close_enough(glyph.origin.y(), 0.75 * FS);
        close_enough(glyph.origin.x(), x);
        x += glyph.glyph.advance_px;
    }
    // The label fits inside the placeholder box.
    assert!(x <= metrics.width(), "{x} > {}", metrics.width());
}

/// MathJax lays out an empty mtext (and an empty merror) as the zero box.
#[test]
fn an_empty_merror_text_is_the_zero_box() {
    for children in [Vec::new(), vec![Formula::Text(String::new())]] {
        let laid_merror = laid(&Formula::ErrorGroup(children), Some(mathjax()));
        let metrics = laid_merror.tree.metrics();
        assert_eq!(metrics.width(), 0.0);
        assert_eq!(metrics.height(), 0.0);
        assert_eq!(metrics.depth(), 0.0);
        assert!(laid_merror.glyphs.is_empty());
        assert!(laid_merror.tree.ink_bounds().is_none());
    }
}

/// Only a direct mtext child of a merror is explicit-font text: an mtext
/// inside a nested row keeps the ordinary token layout.
#[test]
fn only_a_direct_mtext_child_is_the_explicit_font_text() {
    let nested = Formula::ErrorGroup(vec![Formula::Sequence(vec![Formula::Text("mroot".into())])]);
    let laid_nested = laid(&nested, Some(mathjax()));
    let label = laid(
        &Formula::ErrorGroup(vec![Formula::Text("mroot".into())]),
        Some(mathjax()),
    );
    assert_ne!(laid_nested.tree.metrics(), label.tree.metrics());
    assert!(laid_nested
        .glyphs
        .iter()
        .all(|glyph| glyph.font_size_px == FS));
    assert!(laid_nested
        .glyphs
        .iter()
        .all(|glyph| glyph.color == Some(MathColor::Red)));
}

/// Against the grading face: the exact MathJax 4.1.3 canon geometry.
#[test]
fn the_grading_face_reaches_the_mathjax_canon_geometry() {
    let Some(_) = stix() else {
        eprintln!("STIX Two Math not fetched; skipping");
        return;
    };
    // `<math><mroot></mroot></math>`: viewBox `0 -750 3000 950` at 1000
    // units/em — 54 px wide, 17.1 px high at 18 px/em.
    let text = Formula::ErrorGroup(vec![Formula::Text("mroot".into())]);
    let laid_merror = laid_with(&text, stix().unwrap(), None);
    let metrics = laid_merror.tree.metrics();
    close_enough(metrics.width(), 54.0);
    close_enough(metrics.height(), 13.5);
    close_enough(metrics.depth(), 3.6);
    // The label's glyph advances: m 852, r 380, o 514, t 315 per 1000 em at
    // 0.958 em.
    let label = 2.0 * X_HEIGHT * FS;
    let advance = |em: f64| em * label;
    let expected = [
        0.0,
        advance(0.852),
        advance(0.852 + 0.380),
        advance(0.852 + 0.380 + 0.514),
        advance(0.852 + 0.380 + 0.514 + 0.514),
    ];
    assert_eq!(laid_merror.glyphs.len(), 5);
    for (glyph, x) in laid_merror.glyphs.iter().zip(expected) {
        close_enough(glyph.origin.x(), x);
        close_enough(glyph.font_size_px, label);
        close_enough(glyph.origin.y(), 13.5);
        assert_eq!(glyph.color, Some(MathColor::Red));
    }

    // An authored merror around `<mi>A</mi>`: MathJax's merror rect spans
    // the mi bbox exactly (681 x 661 at 1000 units/em: webkit's issue 387).
    let authored = Formula::ErrorGroup(vec![Formula::Symbol("A".into())]);
    let mut fonts = stix().unwrap();
    let laid = layout(
        &authored,
        &mut fonts,
        LayoutOptions {
            font_size_px: 1000.0,
            script_level: 0,
            display: false,
        },
    )
    .unwrap();
    let metrics = laid.tree.metrics();
    close_enough(metrics.width(), 681.0);
    close_enough(metrics.height(), 661.0);
    close_enough(metrics.depth(), 0.0);
    let panel = panel_of(&laid.tree).expect("a yellow panel");
    assert_eq!(panel.metrics(), metrics);
    assert_eq!(laid.glyphs.len(), 1);
    assert_eq!(laid.glyphs[0].color, Some(MathColor::Red));
}
