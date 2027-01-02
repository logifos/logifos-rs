//! MathJax 4's menclose under the `mathjax` profile (rs#301, rs#361):
//! `CommonMencloseMixin`'s notation table and `remove` pass, the
//! `thickness + padding` box extenders (`TRBL`), the `SvgMenclose`
//! renderers — lines, stroked shapes, the filled arrows and the
//! phasorangle — and the radical notation's `msqrt` wrapper.

use super::{build, child_path, radical, Budget, LayoutError, Node, ResolvedStyle};
use crate::font::FontProvider;
use crate::{ArcCorner, BoxKind, BoxTree, Metrics, Point, PositionedBox};
use logifos_model::Formula;

/// `PADDING`, in em.
const PADDING: f64 = 0.2;
/// `THICKNESS`, in em: the enclosure lines' stroke width (MathJax's
/// `SvgMenclose` `THICKNESS`, distinct from `rule_thickness`).
const THICKNESS: f64 = 0.067;
/// MathJax's default `arrowhead`: `x` the head's length, `y` its half
/// width, and `dx` its bevel, in thicknesses.
const ARROWHEAD: (f64, f64, f64) = (4.0, 2.0, 1.0);

/// One MathJax `menclose` notation (`SvgMenclose.notations`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notation {
    Top,
    Right,
    Bottom,
    Left,
    Box,
    Roundedbox,
    Circle,
    Updiagonalstrike,
    Downdiagonalstrike,
    Verticalstrike,
    Horizontalstrike,
    Actuarial,
    Madruwb,
    Longdiv,
    Phasorangle,
    Radical,
    Up,
    Down,
    Leftarrow,
    Rightarrow,
    Updown,
    Leftright,
    Updiagonal,
    Northeast,
    Southeast,
    Northwest,
    Southwest,
    Northeastsouthwest,
    Northwestsoutheast,
}

impl Notation {
    /// One MathJax notation name; `None` for a word the table does not
    /// know (ignored, as MathJax's `getNotations` does).
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "top" => Self::Top,
            "right" => Self::Right,
            "bottom" => Self::Bottom,
            "left" => Self::Left,
            "box" => Self::Box,
            "roundedbox" => Self::Roundedbox,
            "circle" => Self::Circle,
            "updiagonalstrike" => Self::Updiagonalstrike,
            "downdiagonalstrike" => Self::Downdiagonalstrike,
            "verticalstrike" => Self::Verticalstrike,
            "horizontalstrike" => Self::Horizontalstrike,
            "actuarial" => Self::Actuarial,
            "madruwb" => Self::Madruwb,
            "longdiv" => Self::Longdiv,
            "phasorangle" => Self::Phasorangle,
            "radical" => Self::Radical,
            "uparrow" => Self::Up,
            "downarrow" => Self::Down,
            "leftarrow" => Self::Leftarrow,
            "rightarrow" => Self::Rightarrow,
            "updownarrow" => Self::Updown,
            "leftrightarrow" => Self::Leftright,
            "updiagonalarrow" => Self::Updiagonal,
            "northeastarrow" => Self::Northeast,
            "southeastarrow" => Self::Southeast,
            "northwestarrow" => Self::Northwest,
            "southwestarrow" => Self::Southwest,
            "northeastsouthwestarrow" => Self::Northeastsouthwest,
            "northwestsoutheastarrow" => Self::Northwestsoutheast,
            _ => return None,
        })
    }

    /// The notation's MathJax name.
    fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Right => "right",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Box => "box",
            Self::Roundedbox => "roundedbox",
            Self::Circle => "circle",
            Self::Updiagonalstrike => "updiagonalstrike",
            Self::Downdiagonalstrike => "downdiagonalstrike",
            Self::Verticalstrike => "verticalstrike",
            Self::Horizontalstrike => "horizontalstrike",
            Self::Actuarial => "actuarial",
            Self::Madruwb => "madruwb",
            Self::Longdiv => "longdiv",
            Self::Phasorangle => "phasorangle",
            Self::Radical => "radical",
            Self::Up => "uparrow",
            Self::Down => "downarrow",
            Self::Leftarrow => "leftarrow",
            Self::Rightarrow => "rightarrow",
            Self::Updown => "updownarrow",
            Self::Leftright => "leftrightarrow",
            Self::Updiagonal => "updiagonalarrow",
            Self::Northeast => "northeastarrow",
            Self::Southeast => "southeastarrow",
            Self::Northwest => "northwestarrow",
            Self::Southwest => "southwestarrow",
            Self::Northeastsouthwest => "northeastsouthwestarrow",
            Self::Northwestsoutheast => "northwestsoutheastarrow",
        }
    }

    /// The notations this notation deletes (`removeRedundantNotations`):
    /// the box, actuarial and madruwb draw their own borders, phasorangle
    /// its bottom line, and each arrow its strike (or the arrow family's
    /// other heads). MathJax's `downarrow` entry spells its removal
    /// `verticakstrike`, which names no notation, so a downarrow keeps a
    /// verticalstrike; the spelling is kept here for the same behavior.
    fn removes(self) -> &'static [&'static str] {
        match self {
            Self::Box => &["left", "right", "top", "bottom"],
            Self::Actuarial => &["top", "right"],
            Self::Madruwb => &["bottom", "right"],
            Self::Phasorangle => &["bottom"],
            Self::Up => &["verticalstrike"],
            Self::Down => &["verticakstrike"],
            Self::Leftarrow | Self::Rightarrow => &["horizontalstrike"],
            Self::Updown => &["verticalstrike", "uparrow", "downarrow"],
            Self::Leftright => &["horizontalstrike", "leftarrow", "rightarrow"],
            Self::Updiagonal => &["updiagonalstrike", "northeastarrow"],
            Self::Northeast => &["updiagonalstrike", "updiagonalarrow"],
            Self::Southeast | Self::Northwest => &["downdiagonalstrike"],
            Self::Southwest => &["updiagonalstrike"],
            Self::Northeastsouthwest => &[
                "updiagonalstrike",
                "northeastarrow",
                "updiagonalarrow",
                "southwestarrow",
            ],
            Self::Northwestsoutheast => &["downdiagonalstrike", "northwestarrow", "southeastarrow"],
            _ => &[],
        }
    }
}

/// The child wrapper's box in em, as MathJax's menclose bbox functions
/// read it: the width carries the content's trailing italic correction
/// (MathJax's token wrapper bbox width includes its `ic`).
#[derive(Debug, Clone, Copy)]
struct Child {
    w: f64,
    h: f64,
    d: f64,
}

/// The straight arrow definitions (`Go` in MathJax): the rotation in
/// radians, whether the head is at both ends, and whether the arrow runs
/// vertically (length the box's height plus depth, offset along X).
struct ArrowSpec {
    angle: f64,
    double: bool,
    vertical: bool,
}

fn straight_arrow(notation: Notation) -> ArrowSpec {
    use std::f64::consts::PI;
    match notation {
        Notation::Up => ArrowSpec {
            angle: -PI / 2.0,
            double: false,
            vertical: true,
        },
        Notation::Down => ArrowSpec {
            angle: PI / 2.0,
            double: false,
            vertical: true,
        },
        Notation::Rightarrow => ArrowSpec {
            angle: 0.0,
            double: false,
            vertical: false,
        },
        Notation::Leftarrow => ArrowSpec {
            angle: PI,
            double: false,
            vertical: false,
        },
        Notation::Updown => ArrowSpec {
            angle: PI / 2.0,
            double: true,
            vertical: true,
        },
        Notation::Leftright => ArrowSpec {
            angle: 0.0,
            double: true,
            vertical: false,
        },
        _ => unreachable!("not a straight arrow"),
    }
}

/// The diagonal arrow definitions (`qo` in MathJax): the direction sign,
/// the base angle subtracted from the diagonal's angle, and whether the
/// head sits at both ends.
fn diagonal_arrow(notation: Notation) -> (f64, f64, bool) {
    use std::f64::consts::PI;
    match notation {
        Notation::Updiagonal | Notation::Northeast => (-1.0, 0.0, false),
        Notation::Southeast => (1.0, 0.0, false),
        Notation::Northwest => (1.0, PI, false),
        Notation::Southwest => (-1.0, PI, false),
        Notation::Northeastsouthwest => (-1.0, 0.0, true),
        Notation::Northwestsoutheast => (1.0, 0.0, true),
        _ => unreachable!("not a diagonal arrow"),
    }
}

/// MathJax's `arrowData` and the diagonal arrow's bbox: `[c, h, c, h]`,
/// where the head's bevel widens the box when its angle exceeds the
/// content diagonal's. A zero-size child divides by a zero length; the
/// NaN extents never maximize, so the box stays at the child's size.
fn diagonal_arrow_extenders(child: Child) -> [f64; 4] {
    let (p, t) = (PADDING, THICKNESS);
    let (ax, ay, adx) = ARROWHEAD;
    let o = child.h + child.d;
    let r = child.w;
    let a = (o * o + r * r).sqrt();
    if a == 0.0 {
        return [0.0; 4];
    }
    let s = t * (ax + adx.max(1.0));
    let x = p.max(s * r / a);
    let y = p.max(s * o / a);
    let angle = (o + 2.0 * y).atan2(r + 2.0 * x);
    let (a2, l2) = (ay.atan2(ax + adx), (ax + adx).hypot(ay));
    let top = y + if a2 > angle {
        t * l2 * (a2 - angle).sin()
    } else {
        0.0
    };
    let side = x + if a2 > std::f64::consts::FRAC_PI_2 - angle {
        t * l2 * (angle + a2 - std::f64::consts::FRAC_PI_2).sin()
    } else {
        0.0
    };
    [top, side, top, side]
}

/// The enclosure's extenders `[top, right, bottom, left]` in em: the
/// elementwise max of every notation's `bbox` function.
fn extenders(notations: &[Notation], child: Child) -> [f64; 4] {
    let p = PADDING;
    let t = THICKNESS;
    let full = t + p;
    let head = (t * (ARROWHEAD.0 + ARROWHEAD.2 + 1.0)).max(p);
    let half = t * ARROWHEAD.1;
    let vertical = (half - child.w / 2.0).max(0.0);
    let horizontal = (half - (child.h + child.d) / 2.0).max(0.0);
    let mut trbl = [0.0f64; 4];
    for notation in notations {
        let value = match notation {
            Notation::Top => [full, 0.0, 0.0, 0.0],
            Notation::Right => [0.0, full, 0.0, 0.0],
            Notation::Bottom => [0.0, 0.0, full, 0.0],
            Notation::Left => [0.0, 0.0, 0.0, full],
            Notation::Box
            | Notation::Roundedbox
            | Notation::Circle
            | Notation::Updiagonalstrike
            | Notation::Downdiagonalstrike => [full; 4],
            Notation::Actuarial => [full, full, 0.0, 0.0],
            Notation::Madruwb => [0.0, full, full, 0.0],
            Notation::Horizontalstrike => [0.0, p, 0.0, p],
            Notation::Verticalstrike => [p, 0.0, p, 0.0],
            Notation::Longdiv => [p + t, p, p, 2.0 * p + t / 2.0],
            // phasorangle's bbox: `e = padding / 2`, `s = thickness`,
            // `[2e, e, e + s, 3e + s]`.
            Notation::Phasorangle => {
                let e = p / 2.0;
                [2.0 * e, e, e + t, 3.0 * e + t]
            }
            Notation::Up => [head, vertical, p, vertical],
            Notation::Down => [p, vertical, head, vertical],
            Notation::Rightarrow => [horizontal, head, horizontal, p],
            Notation::Leftarrow => [horizontal, p, horizontal, head],
            Notation::Updown => [head, vertical, head, vertical],
            Notation::Leftright => [horizontal, head, horizontal, head],
            Notation::Updiagonal
            | Notation::Northeast
            | Notation::Southeast
            | Notation::Northwest
            | Notation::Southwest
            | Notation::Northeastsouthwest
            | Notation::Northwestsoutheast => diagonal_arrow_extenders(child),
            // The radical notation's extenders come from its msqrt
            // wrapper, combined after the msqrt is laid out.
            Notation::Radical => [0.0; 4],
        };
        for (slot, v) in trbl.iter_mut().zip(value) {
            if *slot < v {
                *slot = v;
            }
        }
    }
    trbl
}

/// MathJax's `SvgMenclose.arrow`: the filled path of a menclose arrow in
/// the outer box's top-left pixel coordinates. `length` is the arrow's
/// span along its own axis and `angle` its MathJax rotation (radians);
/// the SVG transform is `translate(tx, ty) rotate(-angle, w/2, (h-d)/2)`.
#[allow(clippy::too_many_arguments)]
fn arrow_path(
    w: f64,
    h: f64,
    d: f64,
    t: f64,
    length: f64,
    angle: f64,
    double: bool,
    tx: f64,
    ty: f64,
) -> Vec<(f64, f64)> {
    let stroke = t;
    let half = t / 2.0;
    let (head, width, bevel) = (t * ARROWHEAD.0, t * ARROWHEAD.1, t * ARROWHEAD.2);
    let r = w;
    let l = (length - r) / 2.0;
    let c = (h - d) / 2.0;
    // The vertices in MathJax's y-up frame, around the baseline.
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(10);
    let mut x = r + l;
    let mut y = c;
    pts.push((x, y));
    x -= head + bevel;
    y += width;
    pts.push((x, y));
    x += bevel;
    y += half - width;
    pts.push((x, y));
    if double {
        x = head - l;
        y = c + half;
        pts.push((x, y));
        x += bevel;
        y += width - half;
        pts.push((x, y));
        x -= head + bevel;
        y -= width;
        pts.push((x, y));
        x += head + bevel;
        y -= width;
        pts.push((x, y));
        x -= bevel;
        y += width - half;
        pts.push((x, y));
        x = r + l - head;
        y = c - half;
        pts.push((x, y));
        x -= bevel;
        y += half - width;
        pts.push((x, y));
    } else {
        x = -l;
        y = c + half;
        pts.push((x, y));
        y -= stroke;
        pts.push((x, y));
        x = r + l - head;
        y = c - half;
        pts.push((x, y));
        x -= bevel;
        y += half - width;
        pts.push((x, y));
    }
    let (cx, cy) = (r / 2.0, c);
    let (sin, cos) = (-angle).sin_cos();
    let rotate = angle != 0.0;
    pts.into_iter()
        .map(|(mut x, mut y)| {
            if rotate {
                let dx = x - cx;
                let dy = y - cy;
                x = cx + dx * cos - dy * sin;
                y = cy + dx * sin + dy * cos;
            }
            // The outer box is y-down from its top-left corner.
            (x + tx, h - (y + ty))
        })
        .collect()
}

/// MathJax's enclosure for the `mathjax` profile.
#[allow(clippy::too_many_arguments)]
pub(super) fn enclose<'a>(
    notation: &str,
    content: &'a Formula,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let mut draws: Vec<Notation> = Vec::new();
    for word in notation.split_whitespace() {
        if let Some(notation) = Notation::parse(word) {
            if !draws.contains(&notation) {
                draws.push(notation);
            }
        }
    }
    // removeRedundantNotations: walk the notations in their first-seen
    // order; each one still present deletes the names of its remove list,
    // so a notation deleted before its turn does not delete in return
    // (updiagonalarrow and northeastarrow remove each other).
    let snapshot = draws.clone();
    for notation in snapshot {
        if !draws.contains(&notation) {
            continue;
        }
        for name in notation.removes() {
            draws.retain(|kept| kept.name() != *name);
        }
    }

    let fs = style.font_size_px;
    let includes_radical = draws.contains(&Notation::Radical);
    let (inner, child, radical_extenders) = if includes_radical {
        // The radical notation wraps the content in an msqrt: the content
        // is cramped and the surd's extents are the notation's extenders.
        let cramped = ResolvedStyle {
            cramped: true,
            ..style
        };
        let radicand = build(
            content,
            fonts,
            cramped,
            budget,
            depth + 1,
            &child_path(path, 0),
        )?;
        let metrics = radicand.tree.metrics();
        let child = Child {
            w: (metrics.width() + radicand.italic) / fs,
            h: metrics.height() / fs,
            d: metrics.depth() / fs,
        };
        let sqrt = radical::sqrt(radicand, fonts, cramped, path)?;
        let outer = sqrt.tree.metrics();
        let extra = [
            (outer.height() - child.h * fs) / fs,
            0.0,
            (outer.depth() - child.d * fs) / fs,
            (outer.width() - child.w * fs) / fs,
        ];
        (sqrt, child, Some(extra))
    } else {
        let inner = build(
            content,
            fonts,
            style,
            budget,
            depth + 1,
            &child_path(path, 0),
        )?;
        let metrics = inner.tree.metrics();
        let child = Child {
            w: (metrics.width() + inner.italic) / fs,
            h: metrics.height() / fs,
            d: metrics.depth() / fs,
        };
        (inner, child, None)
    };
    if draws.is_empty() {
        return Ok(inner);
    }
    let t = THICKNESS * fs;
    let p = PADDING * fs;
    let mut trbl_em = extenders(&draws, child);
    if let Some(extra) = radical_extenders {
        for (slot, value) in trbl_em.iter_mut().zip(extra) {
            if *slot < value {
                *slot = value;
            }
        }
    }
    let [top_em, right_em, bottom_em, left_em] = trbl_em;
    let (top, right, bottom, left) = (top_em * fs, right_em * fs, bottom_em * fs, left_em * fs);
    let width = child.w * fs + left + right;
    let height = child.h * fs + top;
    let depth_out = child.d * fs + bottom;
    let total = height + depth_out;
    let outer = Metrics::new(width, height, depth_out)?;

    // The content sits at the box's left and top extenders; a radical
    // msqrt already carries its own surd extents, so its node shifts back
    // by them.
    let inner_metrics = inner.tree.metrics();
    let (dx, dy) = if radical_extenders.is_some() {
        (
            left - (inner_metrics.width() - child.w * fs),
            top - (inner_metrics.height() - child.h * fs),
        )
    } else {
        (left, top)
    };
    let mut children = Vec::new();
    children.push(PositionedBox::place(Point::new(dx, dy)?, inner.tree));
    let r = t / 2.0;
    for notation in &draws {
        match notation {
            Notation::Top => push_rule(&mut children, 0.0, 0.0, width, t)?,
            Notation::Bottom => push_rule(&mut children, 0.0, total - t, width, t)?,
            Notation::Left => push_rule(&mut children, 0.0, 0.0, t, total)?,
            Notation::Right => push_rule(&mut children, width - t, 0.0, t, total)?,
            Notation::Box => {
                push_rule(&mut children, 0.0, 0.0, width, t)?;
                push_rule(&mut children, 0.0, total - t, width, t)?;
                push_rule(&mut children, 0.0, t, t, (total - 2.0 * t).max(0.0))?;
                push_rule(&mut children, width - t, t, t, (total - 2.0 * t).max(0.0))?;
            }
            Notation::Roundedbox => {
                // MathJax's `<rect x=t/2 y=t/2 width=w-t height=total-t
                // rx=thickness+padding>`, its stroke centred on the rounded
                // path. SVG clamps the two radii to half the path's extent
                // independently.
                let rx = (t + p).min(((width - t) / 2.0).max(0.0));
                let ry = (t + p).min(((total - t) / 2.0).max(0.0));
                let inset = t / 2.0;
                push_rule(
                    &mut children,
                    inset + rx,
                    0.0,
                    (width - 2.0 * (inset + rx)).max(0.0),
                    t,
                )?;
                push_rule(
                    &mut children,
                    inset + rx,
                    total - t,
                    (width - 2.0 * (inset + rx)).max(0.0),
                    t,
                )?;
                push_rule(
                    &mut children,
                    0.0,
                    inset + ry,
                    t,
                    (total - 2.0 * (inset + ry)).max(0.0),
                )?;
                push_rule(
                    &mut children,
                    width - t,
                    inset + ry,
                    t,
                    (total - 2.0 * (inset + ry)).max(0.0),
                )?;
                if rx > 0.0 && ry > 0.0 {
                    let arc_metrics = Metrics::new(rx, ry, 0.0)?;
                    for (corner, x, y) in [
                        (ArcCorner::BottomRight, inset, inset),
                        (ArcCorner::BottomLeft, width - inset - rx, inset),
                        (ArcCorner::TopRight, inset, total - inset - ry),
                        (ArcCorner::TopLeft, width - inset - rx, total - inset - ry),
                    ] {
                        children.push(PositionedBox::place(
                            Point::new(x, y)?,
                            BoxTree::arc(corner, arc_metrics, t)?,
                        ));
                    }
                }
            }
            Notation::Circle => {
                // `<ellipse rx=(w-t)/2 ry=(h+d-t)/2 cx=w/2 cy=(h-d)/2>`.
                let ellipse_metrics =
                    Metrics::new((width - t).max(0.0), (total - t).max(0.0), 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(t / 2.0, t / 2.0)?,
                    BoxTree::ellipse(ellipse_metrics, t)?,
                ));
            }
            Notation::Updiagonalstrike => {
                let line_metrics = Metrics::new((width - t).max(0.0), (total - t).max(0.0), 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(r, r)?,
                    BoxTree::anti_diagonal(line_metrics, t)?,
                ));
            }
            Notation::Downdiagonalstrike => {
                let line_metrics = Metrics::new((width - t).max(0.0), (total - t).max(0.0), 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(r, r)?,
                    BoxTree::diagonal(line_metrics, t)?,
                ));
            }
            Notation::Verticalstrike => {
                // `lineData("vertical")`: `x = w/2` with the X offset
                // `(right - left)/2` subtracted (the content's centre).
                let x = width / 2.0 - (right - left) / 2.0;
                push_rule(&mut children, x - r, 0.0, t, total)?;
            }
            Notation::Horizontalstrike => {
                // `lineData("horizontal")`: `y_up = (h - d)/2 - (bottom -
                // top)/2`; flipped into the top-left frame that is
                // `total/2 + (bottom - top)/2`.
                let y = total / 2.0 + (bottom - top) / 2.0;
                push_rule(&mut children, 0.0, y - r, width, t)?;
            }
            Notation::Actuarial => {
                push_rule(&mut children, 0.0, 0.0, width, t)?;
                push_rule(&mut children, width - t, 0.0, t, total)?;
            }
            Notation::Madruwb => {
                push_rule(&mut children, 0.0, total - t, width, t)?;
                push_rule(&mut children, width - t, 0.0, t, total)?;
            }
            Notation::Longdiv => {
                // The top bar spans the box inset by t/2; the left bowl is
                // the right half of an ellipse whose top and bottom touch
                // the bar's start and the bottom inset by t/2. MathJax's
                // SVG arc carries radii (p - n/2, total/2 - 4n); when ry is
                // short of the half chord the browser scales the ellipse
                // up by the half chord over ry, so the painted ry is the
                // half chord and rx is scaled by the same factor. The half
                // ellipse is drawn as its two quarter arcs.
                push_rule(&mut children, r, 0.0, (width - t).max(0.0), t)?;
                let chord = total - t;
                let ry = total / 2.0 - 4.0 * r;
                if chord > 0.0 && ry > 0.0 {
                    let half = chord / 2.0;
                    let rx = (p - r / 2.0) * (half / ry);
                    let arc_metrics = Metrics::new(rx, half, 0.0)?;
                    children.push(PositionedBox::place(
                        Point::new(r, r)?,
                        BoxTree::arc(ArcCorner::BottomLeft, arc_metrics, t)?,
                    ));
                    children.push(PositionedBox::place(
                        Point::new(r, r + half)?,
                        BoxTree::arc(ArcCorner::TopLeft, arc_metrics, t)?,
                    ));
                } else if total > 2.0 * r {
                    push_rule(&mut children, r, r, t, (total - 2.0 * r).max(0.0))?;
                }
            }
            Notation::Phasorangle => {
                // `path("mitre", M w (o-d), L o + cos(r) o (o-d),
                // L cos(r) a + o (a-d-o))` with `r = atan2(a, 1.75 p)` and
                // `a = h + d`; round caps, mitre join.
                let o = t / 2.0;
                let angle = total.atan2(1.75 * p);
                let slope = angle.cos();
                let points = [
                    (width, total - o),
                    (o + slope * o, total - o),
                    (slope * total + o, o),
                ];
                push_polyline(&mut children, &points, t)?;
            }
            Notation::Radical => {}
            Notation::Up
            | Notation::Down
            | Notation::Leftarrow
            | Notation::Rightarrow
            | Notation::Updown
            | Notation::Leftright => {
                let spec = straight_arrow(*notation);
                let (length, tx, ty) = if spec.vertical {
                    let offset = (right_em - left_em) / 2.0;
                    let shift = if offset.abs() > 0.001 {
                        -offset * fs
                    } else {
                        0.0
                    };
                    (total, shift, 0.0)
                } else {
                    let offset = (bottom_em - top_em) / 2.0;
                    let shift = if offset.abs() > 0.001 {
                        offset * fs
                    } else {
                        0.0
                    };
                    (width, 0.0, shift)
                };
                let points = arrow_path(
                    width,
                    height,
                    depth_out,
                    t,
                    length,
                    spec.angle,
                    spec.double,
                    tx,
                    ty,
                );
                push_polygon(&mut children, &points)?;
            }
            Notation::Updiagonal
            | Notation::Northeast
            | Notation::Southeast
            | Notation::Northwest
            | Notation::Southwest
            | Notation::Northeastsouthwest
            | Notation::Northwestsoutheast => {
                let (sign, base, double) = diagonal_arrow(*notation);
                let points = if child.w == 0.0 && child.h + child.d == 0.0 {
                    // MathJax's arrowData divides a zero length; the arrow
                    // keeps its default angle and zero length.
                    arrow_path(width, height, depth_out, t, 0.0, 0.0, double, 0.0, 0.0)
                } else {
                    let length = width.hypot(total);
                    let angle = total.atan2(width);
                    arrow_path(
                        width,
                        height,
                        depth_out,
                        t,
                        length,
                        sign * (angle - base),
                        double,
                        0.0,
                        0.0,
                    )
                };
                push_polygon(&mut children, &points)?;
            }
        }
    }
    let tree = BoxTree::composed(BoxKind::HBox, outer, children)?;
    let mut glyphs = inner.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(dx, dy)?)?;
    }
    Ok(Node {
        tree,
        glyphs,
        operator: None,
        operator_font_size_px: None,
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty: false,
        right_space: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: None,
        min_size_em: None,
        symmetric: None,
        operator_token: false,
        trailing_break: false,
        fence: false,
        trailing_class: None,
    })
}

fn push_rule(
    children: &mut Vec<PositionedBox>,
    x: f64,
    y: f64,
    width: f64,
    thickness: f64,
) -> Result<(), LayoutError> {
    children.push(rule(x, y, width, thickness)?);
    Ok(())
}

fn rule(x: f64, y: f64, width: f64, thickness: f64) -> Result<PositionedBox, LayoutError> {
    Ok(PositionedBox::place(
        Point::new(x, y)?,
        BoxTree::rule(width, thickness, 0.0)?,
    ))
}

/// Places a filled polygon given in the outer box's pixel coordinates: its
/// own box is the vertices' bounding extent.
fn push_polygon(
    children: &mut Vec<PositionedBox>,
    points: &[(f64, f64)],
) -> Result<(), LayoutError> {
    push_vertices(children, points, |metrics, local| {
        Ok(BoxTree::filled_polygon(metrics, local)?)
    })
}

/// Places a stroked open polyline with round caps and mitre joins.
fn push_polyline(
    children: &mut Vec<PositionedBox>,
    points: &[(f64, f64)],
    stroke_width: f64,
) -> Result<(), LayoutError> {
    push_vertices(children, points, |metrics, local| {
        Ok(BoxTree::stroked_polyline(metrics, local, stroke_width)?)
    })
}

fn push_vertices(
    children: &mut Vec<PositionedBox>,
    points: &[(f64, f64)],
    build: impl FnOnce(Metrics, Vec<Point>) -> Result<BoxTree, LayoutError>,
) -> Result<(), LayoutError> {
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for &(x, y) in points {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let metrics = Metrics::new((max_x - min_x).max(0.0), (max_y - min_y).max(0.0), 0.0)?;
    let local = points
        .iter()
        .map(|&(x, y)| Point::new(x - min_x, y - min_y))
        .collect::<Result<Vec<_>, _>>()?;
    children.push(PositionedBox::place(
        Point::new(min_x, min_y)?,
        build(metrics, local)?,
    ));
    Ok(())
}
