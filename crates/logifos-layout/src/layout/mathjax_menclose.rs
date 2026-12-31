//! MathJax 4's menclose under the `mathjax` profile (rs#301):
//! `CommonMencloseMixin`'s notation table and `remove` pass, the
//! `thickness + padding` box extenders (`TRBL`), and the SVG renderers'
//! line/rect/ellipse geometry. A notation outside this port (the arrow
//! family, phasorangle's sloped segment, radical's sqrt wrapper) returns
//! `None` so the caller keeps the Core enclosure for the whole element.

use super::{build, child_path, Budget, LayoutError, Node, ResolvedStyle};
use crate::font::FontProvider;
use crate::{ArcCorner, BoxKind, BoxTree, Metrics, Point, PositionedBox};
use logifos_model::Formula;

/// `PADDING`, in em.
const PADDING: f64 = 0.2;
/// `THICKNESS`, in em.
const THICKNESS: f64 = 0.067;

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
}

impl Notation {
    /// One MathJax notation name; `None` for a word MathJax does not know,
    /// `Some(Err(()))` for a known notation this port leaves to the Core
    /// enclosure.
    fn parse(name: &str) -> Option<Result<Self, ()>> {
        Some(match name {
            "top" => Ok(Self::Top),
            "right" => Ok(Self::Right),
            "bottom" => Ok(Self::Bottom),
            "left" => Ok(Self::Left),
            "box" => Ok(Self::Box),
            "roundedbox" => Ok(Self::Roundedbox),
            "circle" => Ok(Self::Circle),
            "updiagonalstrike" => Ok(Self::Updiagonalstrike),
            "downdiagonalstrike" => Ok(Self::Downdiagonalstrike),
            "verticalstrike" => Ok(Self::Verticalstrike),
            "horizontalstrike" => Ok(Self::Horizontalstrike),
            "actuarial" => Ok(Self::Actuarial),
            "madruwb" => Ok(Self::Madruwb),
            "longdiv" => Ok(Self::Longdiv),
            "phasorangle"
            | "radical"
            | "uparrow"
            | "downarrow"
            | "leftarrow"
            | "rightarrow"
            | "updownarrow"
            | "leftrightarrow"
            | "updiagonalarrow"
            | "northeastarrow"
            | "southeastarrow"
            | "northwestarrow"
            | "southwestarrow"
            | "northeastsouthwestarrow"
            | "northwestsoutheastarrow" => Err(()),
            _ => return None,
        })
    }

    /// The notations a notation makes redundant (`remove` in the table):
    /// the box draws its own border, actuarial and madruwb their two lines,
    /// and phasorangle its bottom line.
    fn removes(self) -> &'static [Self] {
        match self {
            Self::Box => &[Self::Left, Self::Right, Self::Top, Self::Bottom],
            Self::Actuarial => &[Self::Top, Self::Right],
            Self::Madruwb => &[Self::Bottom, Self::Right],
            _ => &[],
        }
    }
}

/// MathJax's enclosure for the `mathjax` profile, or `None` when the
/// notation names a construct this port leaves to the Core path.
pub(super) fn enclose<'a>(
    notation: &str,
    content: &'a Formula,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
) -> Result<Option<Node<'a>>, LayoutError> {
    let mut draws: Vec<Notation> = Vec::new();
    for word in notation.split_whitespace() {
        match Notation::parse(word) {
            Some(Ok(notation)) => {
                if !draws.contains(&notation) {
                    draws.push(notation);
                }
            }
            Some(Err(())) => return Ok(None),
            None => {}
        }
    }
    // removeRedundantNotations: each present notation deletes the words of
    // its remove list.
    let removes: Vec<Notation> = draws.iter().flat_map(|n| n.removes()).copied().collect();
    draws.retain(|notation| !removes.contains(notation));
    let inner = build(
        content,
        fonts,
        style,
        budget,
        depth + 1,
        &child_path(path, 0),
    )?;
    if draws.is_empty() {
        return Ok(Some(inner));
    }
    let fs = style.font_size_px;
    let t = THICKNESS * fs;
    let p = PADDING * fs;
    let full = t + p;
    // The box extenders (TRBL), elementwise max over the notations.
    let (mut top, mut right, mut bottom, mut left) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut extend = |trbl: [f64; 4]| {
        top = top.max(trbl[0]);
        right = right.max(trbl[1]);
        bottom = bottom.max(trbl[2]);
        left = left.max(trbl[3]);
    };
    for notation in &draws {
        extend(match notation {
            Notation::Top => [full, 0.0, 0.0, 0.0],
            Notation::Right => [0.0, full, 0.0, 0.0],
            Notation::Bottom => [0.0, 0.0, full, 0.0],
            Notation::Left => [0.0, 0.0, 0.0, full],
            Notation::Box | Notation::Roundedbox | Notation::Circle => [full; 4],
            Notation::Updiagonalstrike | Notation::Downdiagonalstrike => [full; 4],
            Notation::Actuarial => [full, full, 0.0, 0.0],
            Notation::Madruwb => [0.0, full, full, 0.0],
            Notation::Horizontalstrike => [0.0, p, 0.0, p],
            Notation::Verticalstrike => [p, 0.0, p, 0.0],
            Notation::Longdiv => [p + t, p, p, 2.0 * p + t / 2.0],
        });
    }
    let metrics = inner.tree.metrics();
    let width = metrics.width() + left + right;
    let height = metrics.height() + top;
    let depth_out = metrics.depth() + bottom;
    let total = height + depth_out;
    let outer = Metrics::new(width, height, depth_out)?;

    let mut children = Vec::new();
    children.push(PositionedBox::place(Point::new(left, top)?, inner.tree));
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
                let rx = full.min(((width - t) / 2.0).max(0.0));
                let ry = full.min(((total - t) / 2.0).max(0.0));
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
            Notation::Verticalstrike => push_rule(&mut children, width / 2.0 - r, 0.0, t, total)?,
            Notation::Horizontalstrike => push_rule(&mut children, 0.0, total / 2.0 - r, width, t)?,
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
        }
    }
    let tree = BoxTree::composed(BoxKind::HBox, outer, children)?;
    let mut glyphs = inner.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(left, top)?)?;
    }
    Ok(Some(Node {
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
        symmetric: None,
        operator_token: false,
    }))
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
