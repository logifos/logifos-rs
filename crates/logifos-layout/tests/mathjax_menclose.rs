//! MathJax's menclose geometry (rs#301), against the grading face; skips
//! when the fetched font is absent (the reference harness's skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutOptions};
use logifos_layout::{ArcCorner, BoxKind, Design};
use logifos_model::Formula;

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

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1.5e-3, "{a} vs {b}");
}

fn render(notation: &str) -> Option<Layout> {
    let (bytes, digest) = stix()?;
    let mut fonts = provider(&bytes, &digest, mathjax());
    let formula = Formula::Menclose {
        notation: notation.into(),
        content: Box::new(Formula::Symbol("x".into())),
    };
    Some(layout(&formula, &mut fonts, options()).unwrap())
}

/// Skips the test when the fetched grading face is absent (CI carries no
/// font for the layout tests).
fn skip_unless_font() -> bool {
    if stix().is_some() {
        return false;
    }
    eprintln!("STIX Two Math not fetched; skipping");
    true
}

/// The rendered enclosure against `<mi>x</mi>`'s MathJax box (w .559,
/// ascent .479, depth .010): the outer width/ascent/depth in em, the
/// content offset `(left, top)` in em, and the layout for further shape
/// assertions.
#[track_caller]
fn expect(
    name: &str,
    notation: &str,
    width: f64,
    ascent: f64,
    depth: f64,
    left: f64,
    top: f64,
) -> Layout {
    let rendered = render(notation).expect("grading face present");
    let metrics = rendered.tree.metrics();
    close_enough(metrics.width() / FS, width);
    close_enough(metrics.height() / FS, ascent);
    close_enough(metrics.depth() / FS, depth);
    assert_eq!(rendered.glyphs.len(), 1, "{name}: glyph count");
    assert_eq!(rendered.glyphs[0].character, '\u{1d465}', "{name}: base");
    // rows::finish wraps the finished node in a row; the enclosure is its
    // first child.
    let enclosure = rendered.tree.children()[0].node();
    let content = &enclosure.children()[0];
    close_enough(content.offset().x() / FS, left);
    close_enough(content.offset().y() / FS, top);
    rendered
}

/// The drawn shapes of the enclosure (the row's first child): everything
/// after the content child.
fn shapes(rendered: &Layout) -> &[logifos_layout::PositionedBox] {
    &rendered.tree.children()[0].node().children()[1..]
}

#[test]
fn box_extends_every_side_by_thickness_plus_padding() {
    if skip_unless_font() {
        return;
    }
    // MathJax vector: box over x -> viewBox 0 -746 1093 1023, content at
    // (267, 267), the rect's stroke as four 0.067 rules at the outer edges.
    let rendered = expect("box", "box", 1.093, 0.746, 0.277, 0.267, 0.267);
    let drawn = shapes(&rendered);
    assert_eq!(drawn.len(), 4);
    assert!(drawn
        .iter()
        .all(|shape| shape.node().kind() == BoxKind::Rule));
    // Top rule: full width, thickness 0.067 at the top edge.
    close_enough(drawn[0].offset().x(), 0.0);
    close_enough(drawn[0].offset().y(), 0.0);
    close_enough(drawn[0].node().metrics().width() / FS, 1.093);
    close_enough(drawn[0].node().metrics().height() / FS, 0.067);
    // Left rule: 0.067 wide, from the top rule's foot to the bottom edge.
    close_enough(drawn[2].offset().x(), 0.0);
    close_enough(drawn[2].offset().y() / FS, 0.067);
    close_enough(drawn[2].node().metrics().width() / FS, 0.067);
    close_enough(drawn[2].node().metrics().height() / FS, 1.023 - 0.134);
}

#[test]
fn single_sided_notations_extend_only_their_side() {
    if skip_unless_font() {
        return;
    }
    expect("top", "top", 0.559, 0.746, 0.010, 0.0, 0.267);
    expect("right", "right", 0.826, 0.479, 0.010, 0.0, 0.0);
    expect("bottom", "bottom", 0.559, 0.479, 0.277, 0.0, 0.0);
    expect("left", "left", 0.826, 0.479, 0.010, 0.267, 0.0);
}

#[test]
fn actuarial_and_madruwb_draw_two_straight_borders() {
    if skip_unless_font() {
        return;
    }
    // actuarial: top and right extenders, plain lines (no rounded corner);
    // vector viewBox 0 -746 826 756.
    let actuarial = expect("actuarial", "actuarial", 0.826, 0.746, 0.010, 0.0, 0.267);
    let drawn = shapes(&actuarial);
    assert_eq!(drawn.len(), 2);
    assert!(drawn
        .iter()
        .all(|shape| shape.node().kind() == BoxKind::Rule));
    // Right line sits at the outer right edge, full height.
    close_enough(drawn[1].offset().x() / FS, 0.826 - 0.067);
    close_enough(drawn[1].node().metrics().height() / FS, 0.756);
    // madruwb: bottom and right extenders; vector viewBox 0 -479 826 756.
    let madruwb = expect("madruwb", "madruwb", 0.826, 0.479, 0.277, 0.0, 0.0);
    assert_eq!(shapes(&madruwb).len(), 2);
}

#[test]
fn strikes_span_the_full_box_or_their_own_band() {
    if skip_unless_font() {
        return;
    }
    // horizontalstrike: extenders [0, p, 0, p] only; vector 0 -479 959 489.
    let horizontal = expect(
        "horizontalstrike",
        "horizontalstrike",
        0.959,
        0.479,
        0.010,
        0.200,
        0.0,
    );
    let drawn = shapes(&horizontal);
    assert_eq!(drawn.len(), 1);
    close_enough(drawn[0].offset().y() / FS, 0.489 / 2.0 - 0.067 / 2.0);
    close_enough(drawn[0].node().metrics().width() / FS, 0.959);
    // verticalstrike: extenders [p, 0, p, 0]; vector 0 -679 559 889.
    let vertical = expect(
        "verticalstrike",
        "verticalstrike",
        0.559,
        0.679,
        0.210,
        0.0,
        0.200,
    );
    let drawn = shapes(&vertical);
    assert_eq!(drawn.len(), 1);
    close_enough(drawn[0].offset().x() / FS, 0.559 / 2.0 - 0.067 / 2.0);
    close_enough(drawn[0].node().metrics().height() / FS, 0.889);
    // The diagonal strikes cover the full box; the stroke runs between the
    // endpoints inset by half its thickness.
    let up = expect(
        "updiagonalstrike",
        "updiagonalstrike",
        1.093,
        0.746,
        0.277,
        0.267,
        0.267,
    );
    let drawn = shapes(&up);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].node().kind(), BoxKind::AntiDiagonal);
    close_enough(drawn[0].offset().x() / FS, 0.067 / 2.0);
    close_enough(drawn[0].offset().y() / FS, 0.067 / 2.0);
    close_enough(drawn[0].node().metrics().width() / FS, 1.093 - 0.067);
    close_enough(drawn[0].node().metrics().total_height() / FS, 1.023 - 0.067);
    close_enough(drawn[0].node().stroke_width() / FS, 0.067);
    let down = expect(
        "downdiagonalstrike",
        "downdiagonalstrike",
        1.093,
        0.746,
        0.277,
        0.267,
        0.267,
    );
    assert_eq!(shapes(&down)[0].node().kind(), BoxKind::Diagonal);
}

#[test]
fn circle_and_roundedbox_follow_mathjaxs_stroked_shapes() {
    if skip_unless_font() {
        return;
    }
    // circle: rx (w-t)/2 = .513, ry (total-t)/2 = .478, centred.
    let circle = expect("circle", "circle", 1.093, 0.746, 0.277, 0.267, 0.267);
    let drawn = shapes(&circle);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].node().kind(), BoxKind::Ellipse);
    close_enough(drawn[0].offset().x() / FS, 0.067 / 2.0);
    close_enough(drawn[0].offset().y() / FS, 0.067 / 2.0);
    close_enough(drawn[0].node().metrics().width() / FS, 1.026);
    close_enough(drawn[0].node().metrics().total_height() / FS, 0.956);
    close_enough(drawn[0].node().stroke_width() / FS, 0.067);
    // roundedbox: the same outer box as `box`, corners rounded with
    // radius thickness + padding = .267 on the stroke centreline.
    let rounded = expect(
        "roundedbox",
        "roundedbox",
        1.093,
        0.746,
        0.277,
        0.267,
        0.267,
    );
    let drawn = shapes(&rounded);
    assert_eq!(drawn.len(), 8, "four rules and four corner arcs");
    let arcs: Vec<_> = drawn
        .iter()
        .filter(|shape| matches!(shape.node().kind(), BoxKind::Arc(_)))
        .collect();
    assert_eq!(arcs.len(), 4);
    for arc in &arcs {
        close_enough(arc.node().metrics().width() / FS, 0.267);
        close_enough(arc.node().metrics().height() / FS, 0.267);
        close_enough(arc.node().stroke_width() / FS, 0.067);
    }
    let corners: Vec<ArcCorner> = arcs
        .iter()
        .map(|arc| match arc.node().kind() {
            BoxKind::Arc(corner) => corner,
            _ => unreachable!(),
        })
        .collect();
    assert!(corners.contains(&ArcCorner::TopLeft));
    assert!(corners.contains(&ArcCorner::TopRight));
    assert!(corners.contains(&ArcCorner::BottomLeft));
    assert!(corners.contains(&ArcCorner::BottomRight));
    // The top rule spans between the two top corners' arc ends.
    let top = drawn
        .iter()
        .find(|shape| shape.node().kind() == BoxKind::Rule)
        .unwrap();
    close_enough(top.offset().x() / FS, 0.067 / 2.0 + 0.267);
    close_enough(
        top.node().metrics().width() / FS,
        1.093 - 2.0 * (0.0335 + 0.267),
    );
}

#[test]
fn longdiv_draws_a_top_bar_and_a_left_half_ellipse() {
    if skip_unless_font() {
        return;
    }
    // MathJax vector: viewBox 0 -746 1192.5 956; TRBL [267, 200, 200,
    // 433.5]; the path's half ellipse is cut into its two quarter arcs.
    let rendered = expect("longdiv", "longdiv", 1.1925, 0.746, 0.210, 0.4335, 0.267);
    let drawn = shapes(&rendered);
    assert_eq!(drawn.len(), 3, "the bar and two arcs");
    let bar = &drawn[0];
    assert_eq!(bar.node().kind(), BoxKind::Rule);
    close_enough(bar.offset().x() / FS, 0.067 / 2.0);
    close_enough(bar.offset().y(), 0.0);
    close_enough(bar.node().metrics().width() / FS, 1.1925 - 0.067);
    close_enough(bar.node().metrics().height() / FS, 0.067);
    assert_eq!(drawn[1].node().kind(), BoxKind::Arc(ArcCorner::BottomLeft));
    assert_eq!(drawn[2].node().kind(), BoxKind::Arc(ArcCorner::TopLeft));
    close_enough(drawn[1].offset().x() / FS, 0.067 / 2.0);
    close_enough(drawn[1].offset().y() / FS, 0.067 / 2.0);
    close_enough(drawn[2].offset().y() / FS, 0.956 / 2.0);
    // The SVG arc's ry is total/2 - 2t = .344, short of the .4445 half
    // chord, so the browser scales the ellipse up: the painted ry is the
    // half chord .4445 and rx = (p - t/4) * .4445 / .344 = .2368. The
    // bowl is the ellipse's right half, bulging toward the content.
    for arc in &drawn[1..] {
        close_enough(arc.node().metrics().height() / FS, 0.4445);
        close_enough(arc.node().metrics().width() / FS, 0.2368);
        close_enough(arc.node().stroke_width() / FS, 0.067);
    }
}

#[test]
fn empty_and_unknown_notations_draw_nothing() {
    if skip_unless_font() {
        return;
    }
    // notation="" and an unknown word leave the bare base: viewBox
    // 0 -479 559 489.
    for notation in ["", "frobnicate"] {
        let rendered = expect(notation, notation, 0.559, 0.479, 0.010, 0.0, 0.0);
        assert!(shapes(&rendered).is_empty(), "{notation:?} draws nothing");
    }
}

#[test]
fn redundant_notations_are_removed_like_mathjax() {
    if skip_unless_font() {
        return;
    }
    // box removes left right top bottom; actuarial removes top right;
    // madruwb removes bottom right.
    let boxed = expect("box left", "box left", 1.093, 0.746, 0.277, 0.267, 0.267);
    assert_eq!(shapes(&boxed).len(), 4);
    let actuarial = expect(
        "actuarial top right",
        "actuarial top right",
        0.826,
        0.746,
        0.010,
        0.0,
        0.267,
    );
    assert_eq!(shapes(&actuarial).len(), 2);
    let madruwb = expect(
        "madruwb bottom right",
        "madruwb bottom right",
        0.826,
        0.479,
        0.277,
        0.0,
        0.0,
    );
    assert_eq!(shapes(&madruwb).len(), 2);
    // A repeated word is one notation (MathJax's map keys).
    let repeated = expect("box box", "box box", 1.093, 0.746, 0.277, 0.267, 0.267);
    assert_eq!(shapes(&repeated).len(), 4);
}

#[test]
fn notations_outside_the_port_fall_back_to_the_core_enclosure() {
    if skip_unless_font() {
        return;
    }
    // phasorangle is a MathJax construct this port leaves to the Core
    // path: its thickness-padded box (0.068 on every side, content at
    // (0.068, 0.068)) rather than MathJax's [200, 100, 167, 367].
    expect(
        "phasorangle",
        "phasorangle",
        0.695,
        0.547,
        0.078,
        0.068,
        0.068,
    );
}
