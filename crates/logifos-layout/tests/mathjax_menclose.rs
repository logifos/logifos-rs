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

/// The vertices of every polygon or polyline shape, made absolute in the
/// enclosure's top-left pixel coordinates.
fn vertices(rendered: &Layout, kind: BoxKind) -> Vec<Vec<(f64, f64)>> {
    shapes(rendered)
        .iter()
        .filter(|shape| shape.node().kind() == kind)
        .map(|shape| {
            let offset = shape.offset();
            shape
                .node()
                .path()
                .iter()
                .map(|point| (offset.x() + point.x(), offset.y() + point.y()))
                .collect()
        })
        .collect()
}

/// The expected vertex list: each point within half a MathJax unit (the
/// oracle vectors are printed to one decimal).
#[track_caller]
fn same_vertices(name: &str, actual: &[(f64, f64)], expected: &[(f64, f64)]) {
    assert_eq!(actual.len(), expected.len(), "{name}: vertex count");
    for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (got.0 - want.0).abs() < 0.6 && (got.1 - want.1).abs() < 0.6,
            "{name}: vertex {index}: {got:?} vs {want:?}"
        );
    }
}

#[test]
fn phasorangle_draws_mathjaxs_stroked_polyline() {
    if skip_unless_font() {
        return;
    }
    // MathJax vector for x: viewBox 0 -679 1026 856; extenders
    // [p, p/2, p/2 + t, 3p/2 + t] = [200, 100, 167, 367]; path
    // `M 1026 -143.5 L 46.2 -143.5 L 357.5 645.5` with round caps and
    // mitre joins.
    let rendered = expect(
        "phasorangle",
        "phasorangle",
        1.026,
        0.679,
        0.177,
        0.367,
        0.200,
    );
    let drawn = shapes(&rendered);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].node().kind(), BoxKind::StrokedPolyline);
    close_enough(drawn[0].node().stroke_width() / FS, 0.067);
    let angle = 856.0_f64.atan2(1.75 * 200.0);
    let slope = angle.cos();
    let expected = [
        (1026.0, 856.0 - 33.5),
        (33.5 + slope * 33.5, 856.0 - 33.5),
        (slope * 856.0 + 33.5, 33.5),
    ];
    let polylines = vertices(&rendered, BoxKind::StrokedPolyline);
    assert_eq!(polylines.len(), 1);
    same_vertices("phasorangle", &polylines[0], &expected);
}

#[test]
fn straight_arrows_draw_mathjaxs_filled_polygons() {
    if skip_unless_font() {
        return;
    }
    // MathJax vectors for `<mi>x</mi>`: each arrow's viewBox (width,
    // ascent, depth), content offset (left, top), and filled polygon after
    // the SVG rotate and the y-flip into the top-left frame.
    type ArrowVector = (&'static str, f64, f64, f64, f64, f64, &'static [(f64, f64)]);
    let cases: [ArrowVector; 6] = [
        (
            "uparrow",
            0.559,
            0.881,
            0.210,
            0.0,
            0.402,
            &[
                (279.5, 0.0),
                (145.5, 335.0),
                (246.0, 268.0),
                (246.0, 1091.0),
                (313.0, 1091.0),
                (313.0, 268.0),
                (413.5, 335.0),
            ],
        ),
        (
            "downarrow",
            0.559,
            0.679,
            0.412,
            0.0,
            0.200,
            &[
                (279.5, 1091.0),
                (413.5, 756.0),
                (313.0, 823.0),
                (313.0, 0.0),
                (246.0, 0.0),
                (246.0, 823.0),
                (145.5, 756.0),
            ],
        ),
        (
            "rightarrow",
            1.161,
            0.479,
            0.010,
            0.200,
            0.0,
            &[
                (1161.0, 244.5),
                (826.0, 110.5),
                (893.0, 211.0),
                (0.0, 211.0),
                (0.0, 278.0),
                (893.0, 278.0),
                (826.0, 378.5),
            ],
        ),
        (
            "leftarrow",
            1.161,
            0.479,
            0.010,
            0.402,
            0.0,
            &[
                (0.0, 244.5),
                (335.0, 378.5),
                (268.0, 278.0),
                (1161.0, 278.0),
                (1161.0, 211.0),
                (268.0, 211.0),
                (335.0, 110.5),
            ],
        ),
        (
            "updownarrow",
            0.559,
            0.881,
            0.412,
            0.0,
            0.402,
            &[
                (279.5, 1293.0),
                (413.5, 958.0),
                (313.0, 1025.0),
                (313.0, 268.0),
                (413.5, 335.0),
                (279.5, 0.0),
                (145.5, 335.0),
                (246.0, 268.0),
                (246.0, 1025.0),
                (145.5, 958.0),
            ],
        ),
        (
            "leftrightarrow",
            1.363,
            0.479,
            0.010,
            0.402,
            0.0,
            &[
                (1363.0, 244.5),
                (1028.0, 110.5),
                (1095.0, 211.0),
                (268.0, 211.0),
                (335.0, 110.5),
                (0.0, 244.5),
                (335.0, 378.5),
                (268.0, 278.0),
                (1095.0, 278.0),
                (1028.0, 378.5),
            ],
        ),
    ];
    for (notation, width, ascent, depth, left, top, expected) in cases {
        let rendered = expect(notation, notation, width, ascent, depth, left, top);
        assert_eq!(shapes(&rendered).len(), 1, "{notation}");
        let polygons = vertices(&rendered, BoxKind::FilledPolygon);
        assert_eq!(polygons.len(), 1, "{notation}");
        same_vertices(notation, &polygons[0], expected);
    }
}

#[test]
fn diagonal_arrows_draw_mathjaxs_filled_polygons() {
    if skip_unless_font() {
        return;
    }
    // updiagonalarrow over x: viewBox 0 -699.6 1063.3 930.1, content at
    // (252.1, 0); the unrotated arrow rotated by 41.179 degrees about
    // (531.6, 234.5). northeastarrow is the same shape; southeastarrow
    // and its namesakes mirror the rotation.
    let updiagonal = [
        (1063.28, -0.0),
        (722.91, 119.71),
        (839.51, 151.24),
        (-22.06, 904.92),
        (22.06, 955.35),
        (883.62, 201.67),
        (899.36, 321.42),
    ];
    for notation in [
        "updiagonalarrow",
        "northeastarrow",
        "southeastarrow",
        "northwestarrow",
        "southwestarrow",
    ] {
        let rendered = expect(notation, notation, 1.0633, 0.6996, 0.2305, 0.2521, 0.2206);
        assert_eq!(shapes(&rendered).len(), 1, "{notation}");
        let polygons = vertices(&rendered, BoxKind::FilledPolygon);
        assert_eq!(polygons.len(), 1, "{notation}");
        assert_eq!(polygons[0].len(), 7, "{notation}: one head");
        if notation == "updiagonalarrow" {
            same_vertices(notation, &polygons[0], &updiagonal);
        }
    }
    // The double-headed diagonals carry ten vertices (both heads).
    for notation in ["northeastsouthwestarrow", "northwestsoutheastarrow"] {
        let rendered = expect(notation, notation, 1.0633, 0.6996, 0.2305, 0.2521, 0.2206);
        let polygons = vertices(&rendered, BoxKind::FilledPolygon);
        assert_eq!(polygons.len(), 1, "{notation}");
        assert_eq!(polygons[0].len(), 10, "{notation}: two heads");
    }
}

#[test]
fn arrows_remove_the_strikes_they_replace() {
    if skip_unless_font() {
        return;
    }
    // MathJax's remove lists: updiagonalarrow removes updiagonalstrike
    // and northeastarrow. Vector: viewBox 0 -699.6 1063.3 930.1 with one
    // arrow and no strike line.
    let combined = expect(
        "updiagonalstrike updiagonalarrow",
        "updiagonalstrike updiagonalarrow",
        1.0633,
        0.6996,
        0.2305,
        0.2521,
        0.2206,
    );
    assert_eq!(shapes(&combined).len(), 1);
    assert_eq!(shapes(&combined)[0].node().kind(), BoxKind::FilledPolygon);
    // updownarrow removes verticalstrike and the two single arrows.
    let vertical = expect(
        "verticalstrike updownarrow",
        "verticalstrike updownarrow",
        0.559,
        0.881,
        0.412,
        0.0,
        0.402,
    );
    assert_eq!(shapes(&vertical).len(), 1);
    assert_eq!(shapes(&vertical)[0].node().kind(), BoxKind::FilledPolygon);
    // leftrightarrow removes horizontalstrike and the single arrows.
    let horizontal = expect(
        "horizontalstrike leftrightarrow",
        "horizontalstrike leftrightarrow",
        1.363,
        0.479,
        0.010,
        0.402,
        0.0,
    );
    assert_eq!(shapes(&horizontal).len(), 1);
    // MathJax's downarrow remove spelling names no notation: a
    // verticalstrike stays.
    let down = expect(
        "downarrow verticalstrike",
        "downarrow verticalstrike",
        0.559,
        0.679,
        0.412,
        0.0,
        0.200,
    );
    assert_eq!(shapes(&down).len(), 2);
    // The diagonal arrows remove each other: the first-seen survives and
    // the removed one does not remove it back (MathJax walks the table in
    // insertion order).
    for notation in [
        "updiagonalarrow northeastarrow",
        "northeastarrow updiagonalarrow",
    ] {
        let rendered = expect(notation, notation, 1.0633, 0.6996, 0.2305, 0.2521, 0.2206);
        assert_eq!(shapes(&rendered).len(), 1, "{notation}");
        assert_eq!(
            shapes(&rendered)[0].node().kind(),
            BoxKind::FilledPolygon,
            "{notation}"
        );
    }
}

#[test]
fn strike_offsets_follow_mathjaxs_line_data() {
    if skip_unless_font() {
        return;
    }
    // verticalstrike left: TRBL [200, 0, 200, 267]; the vertical strike
    // centres on the content (x 546.5), which in the top-left frame is
    // `w/2 - (right - left)/2`.
    let vertical = expect(
        "verticalstrike left",
        "verticalstrike left",
        0.826,
        0.679,
        0.210,
        0.267,
        0.200,
    );
    let drawn = shapes(&vertical);
    assert_eq!(drawn.len(), 2);
    let strike = drawn
        .iter()
        .find(|shape| shape.node().metrics().height() / FS > 0.8)
        .expect("the vertical strike");
    close_enough(
        (strike.offset().x() + strike.node().metrics().width() / 2.0) / FS,
        0.5465,
    );
    // horizontalstrike top: TRBL [267, 200, 0, 200]; the line sits at
    // `total/2 + (bottom - top)/2` = 0.2445 em in the top-left frame.
    let horizontal = expect(
        "horizontalstrike top",
        "horizontalstrike top",
        0.959,
        0.746,
        0.010,
        0.200,
        0.267,
    );
    let drawn = shapes(&horizontal);
    let strike = drawn
        .iter()
        .find(|shape| shape.node().metrics().width() / FS > 0.9)
        .expect("the horizontal strike");
    close_enough(
        (strike.offset().y() + strike.node().metrics().height() / 2.0) / FS,
        0.2445,
    );
}

#[test]
fn radical_wraps_the_content_in_mathjaxs_msqrt() {
    if skip_unless_font() {
        return;
    }
    // MathJax vector: viewBox 0 -972.5 1388 1255 (surd 829 plus x's 559);
    // the msqrt draws the surd and the radicand, and sits at the box's
    // top-left.
    let rendered = render("radical").expect("grading face present");
    let metrics = rendered.tree.metrics();
    close_enough(metrics.width() / FS, 1.388);
    close_enough(metrics.height() / FS, 0.9725);
    close_enough(metrics.depth() / FS, 0.2825);
    assert_eq!(rendered.glyphs.len(), 2, "surd and radicand");
    let enclosure = rendered.tree.children()[0].node();
    close_enough(enclosure.children()[0].offset().x(), 0.0);
    close_enough(enclosure.children()[0].offset().y(), 0.0);
    assert!(shapes(&rendered).is_empty());
    // radical top combines the msqrt's extenders with the top line: the
    // same box, the line at the outer top edge.
    let combined = render("radical top").expect("grading face present");
    let metrics = combined.tree.metrics();
    close_enough(metrics.width() / FS, 1.388);
    close_enough(metrics.height() / FS, 0.9725);
    close_enough(metrics.depth() / FS, 0.2825);
    let enclosure = combined.tree.children()[0].node();
    close_enough(enclosure.children()[0].offset().x(), 0.0);
    close_enough(enclosure.children()[0].offset().y(), 0.0);
    let drawn = &enclosure.children()[1..];
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].node().kind(), BoxKind::Rule);
    close_enough(drawn[0].offset().x(), 0.0);
    close_enough(drawn[0].offset().y(), 0.0);
    close_enough(drawn[0].node().metrics().width() / FS, 1.388);
    // radical left: the left extender (829) dominates the side line's
    // 267, so the box is the radical's and the line runs its height.
    let left = render("radical left").expect("grading face present");
    let metrics = left.tree.metrics();
    close_enough(metrics.width() / FS, 1.388);
    close_enough(metrics.height() / FS, 0.9725);
    close_enough(metrics.depth() / FS, 0.2825);
    let enclosure = left.tree.children()[0].node();
    let drawn = &enclosure.children()[1..];
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].node().kind(), BoxKind::Rule);
    close_enough(drawn[0].node().metrics().height() / FS, 1.255);
}

#[test]
fn content_italic_correction_widens_the_enclosure() {
    if skip_unless_font() {
        return;
    }
    // MathJax's child bbox width carries the token's italic correction:
    // upright f (advance 307, ic 72) in a box is 913 units (379 + 534),
    // not 841 (viewBox 0 -980 913 1247).
    let (bytes, digest) = stix().expect("grading face present");
    let mut fonts = provider(&bytes, &digest, mathjax());
    let formula = Formula::Menclose {
        notation: "box".into(),
        content: Box::new(Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_variant: Some(logifos_model::MathVariant::Normal),
                ..Default::default()
            },
            content: Box::new(Formula::Symbol("f".into())),
        }),
    };
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    let metrics = laid.tree.metrics();
    close_enough(metrics.width() / FS, 0.913);
    close_enough(metrics.height() / FS, 0.980);
    close_enough(metrics.depth() / FS, 0.267);
}

#[test]
fn zero_size_content_keeps_mathjaxs_extenders_and_arrow() {
    if skip_unless_font() {
        return;
    }
    let render_menclose = |notation: &str| -> Layout {
        let (bytes, digest) = stix().expect("grading face present");
        let mut fonts = provider(&bytes, &digest, mathjax());
        let formula = Formula::Menclose {
            notation: notation.into(),
            content: Box::new(Formula::Space(None, None, None)),
        };
        layout(&formula, &mut fonts, options()).unwrap()
    };
    // box over an empty box: full extenders, viewBox 0 -267 534 534 with
    // the content at (267, 0) in MathJax.
    let boxed = render_menclose("box");
    let metrics = boxed.tree.metrics();
    close_enough(metrics.width() / FS, 0.534);
    close_enough(metrics.height() / FS, 0.267);
    close_enough(metrics.depth() / FS, 0.267);
    assert!(boxed.glyphs.is_empty());
    // circle over an empty box: viewBox 0 -267 534 534, ellipse rx 233.5.
    let circle = render_menclose("circle");
    let metrics = circle.tree.metrics();
    close_enough(metrics.width() / FS, 0.534);
    close_enough(metrics.total_height() / FS, 0.534);
    // updiagonalarrow over an empty box: MathJax's arrowData divides a
    // zero length, the NaN extents never maximize, and the arrow keeps its
    // zero length at angle zero (viewBox 0 0 16 16; the path is the only
    // ink and sits left of the viewport origin).
    let arrow = render_menclose("updiagonalarrow");
    let metrics = arrow.tree.metrics();
    close_enough(metrics.width() / FS, 0.0);
    close_enough(metrics.height() / FS, 0.0);
    close_enough(metrics.depth() / FS, 0.0);
    let polygons = vertices(&arrow, BoxKind::FilledPolygon);
    assert_eq!(polygons.len(), 1);
    same_vertices(
        "zero-size updiagonalarrow",
        &polygons[0],
        &[
            (0.0, 0.0),
            (-335.0, -134.0),
            (-268.0, -33.5),
            (0.0, -33.5),
            (0.0, 33.5),
            (-268.0, 33.5),
            (-335.0, 134.0),
        ],
    );
}
