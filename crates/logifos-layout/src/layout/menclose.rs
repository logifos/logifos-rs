//! MathML-3 enclosures: the content draws inside rule-drawn borders. The
//! box family and the line rules draw as filled rules; circle draws a
//! stroked ellipse; actuarial and phasorangle join their rules with a
//! corner arc; longdiv is a top line with a left half ellipse; radical is
//! the msqrt layout. An empty notation draws nothing (the MathML 4
//! default), and an unknown spelling is ignored as MathML 3 allows.

use super::{build, child_path, radical, LayoutError, Node, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::{ArcCorner, BoxKind, BoxTree, Metrics, Point, PositionedBox};
use logifos_model::Formula;

pub(super) fn enclose<'a>(
    notation: &str,
    content: &'a Formula,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let draws: Vec<Enclosure> = notation
        .split_whitespace()
        .filter_map(Enclosure::parse)
        .collect();
    // The radical notation is the msqrt schema: the content is cramped and
    // wrapped in the stretched surd with its overbar.
    let radical = draws.contains(&Enclosure::Radical);
    let draws: Vec<Enclosure> = draws
        .into_iter()
        .filter(|draw| *draw != Enclosure::Radical)
        .collect();
    if draws.is_empty() && !radical {
        return build(content, fonts, style, budget, depth, &child_path(path, 0));
    }
    let inner = if radical {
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
        radical::sqrt(radicand, fonts, cramped, path)?
    } else {
        build(
            content,
            fonts,
            style,
            budget,
            depth + 1,
            &child_path(path, 0),
        )?
    };
    if draws.is_empty() {
        return Ok(inner);
    }
    let thickness =
        fonts.math_constant_px(MathConstant::FractionRuleThickness, style.font_size_px)?;
    let pad = thickness;
    let inner_w = inner.tree.metrics().width();
    let inner_h = inner.tree.metrics().height();
    let inner_d = inner.tree.metrics().depth();
    let width = inner_w + pad * 2.0;
    let height = inner_h + pad;
    let depth_out = inner_d + pad;
    let metrics = Metrics::new(width, height, depth_out)?;
    let total = height + depth_out;

    let mut children = Vec::new();
    children.push(PositionedBox::place(Point::new(pad, pad)?, inner.tree));
    for draw in &draws {
        draw.draw(width, total, thickness, &mut children)?;
    }
    let tree = BoxTree::composed(BoxKind::HBox, metrics, children)?;

    let mut glyphs = inner.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(pad, pad)?)?;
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

/// One understood enclosure spelling, drawn independently of the others.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Enclosure {
    Box,
    Top,
    Bottom,
    Left,
    Right,
    Circle,
    Actuarial,
    Phasorangle,
    Updiagonalstrike,
    Downdiagonalstrike,
    Verticalstrike,
    Horizontalstrike,
    Roundedbox,
    Longdiv,
    Madruwb,
    Radical,
    Updiagonalarrow,
}

impl Enclosure {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "box" => Some(Self::Box),
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "circle" => Some(Self::Circle),
            "actuarial" => Some(Self::Actuarial),
            "phasorangle" => Some(Self::Phasorangle),
            "updiagonalstrike" => Some(Self::Updiagonalstrike),
            "downdiagonalstrike" => Some(Self::Downdiagonalstrike),
            "verticalstrike" => Some(Self::Verticalstrike),
            "horizontalstrike" => Some(Self::Horizontalstrike),
            "roundedbox" => Some(Self::Roundedbox),
            "longdiv" => Some(Self::Longdiv),
            "madruwb" => Some(Self::Madruwb),
            "radical" => Some(Self::Radical),
            "updiagonalarrow" | "northeastarrow" => Some(Self::Updiagonalarrow),
            _ => None,
        }
    }

    fn draw(
        self,
        width: f64,
        total: f64,
        thickness: f64,
        children: &mut Vec<PositionedBox>,
    ) -> Result<(), LayoutError> {
        match self {
            Self::Box => {
                children.push(rule(0.0, 0.0, width, thickness)?);
                children.push(rule(0.0, total - thickness, width, thickness)?);
                children.push(rule(0.0, thickness, thickness, total - thickness * 2.0)?);
                children.push(rule(
                    width - thickness,
                    thickness,
                    thickness,
                    total - thickness * 2.0,
                )?);
            }
            Self::Top => children.push(rule(0.0, 0.0, width, thickness)?),
            Self::Bottom => children.push(rule(0.0, total - thickness, width, thickness)?),
            Self::Left => children.push(rule(0.0, 0.0, thickness, total)?),
            Self::Right => children.push(rule(width - thickness, 0.0, thickness, total)?),
            Self::Circle => {
                let metrics = Metrics::new(width, total, 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(0.0, 0.0)?,
                    BoxTree::ellipse(metrics, thickness)?,
                ));
            }
            // The actuarial symbol encloses the top and the right, with the
            // shared corner rounded: the arc is centered on the rounded
            // band's inner corner and bulges out to the top right.
            Self::Actuarial => {
                let radius = self.arc_radius(thickness).min(width).min(total);
                children.push(rule(0.0, 0.0, width - radius, thickness)?);
                children.push(rule(width - thickness, radius, thickness, total - radius)?);
                let metrics = Metrics::new(radius, radius, 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(width - radius, 0.0)?,
                    BoxTree::arc(ArcCorner::BottomLeft, metrics, thickness)?,
                ));
            }
            // The phasor angle is a bottom rule with the angle's arc rising
            // from the baseline's left corner.
            Self::Phasorangle => {
                let radius = self.arc_radius(thickness).min(width).min(total);
                children.push(rule(0.0, total - thickness, width, thickness)?);
                let metrics = Metrics::new(radius, radius, 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(0.0, total - radius)?,
                    BoxTree::arc(ArcCorner::BottomLeft, metrics, thickness)?,
                ));
            }
            // The cancellation strikes are strokes across the enclosure:
            // updiagonalstrike is the rising `/`, downdiagonalstrike the
            // falling `\`; the vertical and horizontal strikes cross the
            // centre.
            Self::Updiagonalstrike => {
                let metrics = Metrics::new(width, total, 0.0)?;
                children.push(PositionedBox::place(
                    Point::default(),
                    BoxTree::anti_diagonal(metrics, thickness)?,
                ));
            }
            Self::Downdiagonalstrike => {
                let metrics = Metrics::new(width, total, 0.0)?;
                children.push(PositionedBox::place(
                    Point::default(),
                    BoxTree::diagonal(metrics, thickness)?,
                ));
            }
            Self::Verticalstrike => {
                children.push(rule(width / 2.0 - thickness / 2.0, 0.0, thickness, total)?);
            }
            Self::Horizontalstrike => {
                children.push(rule(0.0, total / 2.0 - thickness / 2.0, width, thickness)?);
            }
            // A box whose four corners round with the arc radius.
            Self::Roundedbox => {
                let radius = self.arc_radius(thickness).min(width / 2.0).min(total / 2.0);
                children.push(rule(
                    radius,
                    0.0,
                    (width - radius * 2.0).max(0.0),
                    thickness,
                )?);
                children.push(rule(
                    radius,
                    total - thickness,
                    (width - radius * 2.0).max(0.0),
                    thickness,
                )?);
                children.push(rule(
                    0.0,
                    radius,
                    thickness,
                    (total - radius * 2.0).max(0.0),
                )?);
                children.push(rule(
                    width - thickness,
                    radius,
                    thickness,
                    (total - radius * 2.0).max(0.0),
                )?);
                let metrics = Metrics::new(radius, radius, 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(0.0, 0.0)?,
                    BoxTree::arc(ArcCorner::BottomRight, metrics, thickness)?,
                ));
                children.push(PositionedBox::place(
                    Point::new(width - radius, 0.0)?,
                    BoxTree::arc(ArcCorner::BottomLeft, metrics, thickness)?,
                ));
                children.push(PositionedBox::place(
                    Point::new(0.0, total - radius)?,
                    BoxTree::arc(ArcCorner::TopRight, metrics, thickness)?,
                ));
                children.push(PositionedBox::place(
                    Point::new(width - radius, total - radius)?,
                    BoxTree::arc(ArcCorner::TopLeft, metrics, thickness)?,
                ));
            }
            // The long division symbol: a top line and a half ellipse on the
            // left, drawn as its two quarter arcs.
            Self::Longdiv => {
                children.push(rule(0.0, 0.0, width, thickness)?);
                let radius = self.arc_radius(thickness).min(width);
                let half = total / 2.0;
                let metrics = Metrics::new(radius, half, 0.0)?;
                children.push(PositionedBox::place(
                    Point::new(0.0, 0.0)?,
                    BoxTree::arc(ArcCorner::BottomRight, metrics, thickness)?,
                ));
                children.push(PositionedBox::place(
                    Point::new(0.0, half)?,
                    BoxTree::arc(ArcCorner::TopRight, metrics, thickness)?,
                ));
            }
            // The Arabic factorial symbol: the bottom and right sides.
            Self::Madruwb => {
                children.push(rule(0.0, total - thickness, width, thickness)?);
                children.push(rule(width - thickness, 0.0, thickness, total)?);
            }
            // The diagonal arrow: the rising strike with a head at its
            // top-right tip.
            Self::Updiagonalarrow => {
                let metrics = Metrics::new(width, total, 0.0)?;
                children.push(PositionedBox::place(
                    Point::default(),
                    BoxTree::anti_diagonal_arrow(metrics, thickness)?,
                ));
            }
            // The radical notation is laid out before the enclosure box is
            // measured, so it never reaches the draw list.
            Self::Radical => {}
        }
        Ok(())
    }

    /// The rounded-corner radius: a multiple of the rule thickness so the
    /// arc reads as a corner and not a seam.
    fn arc_radius(self, thickness: f64) -> f64 {
        match self {
            Self::Actuarial | Self::Phasorangle | Self::Roundedbox | Self::Longdiv => {
                thickness * 3.0
            }
            _ => thickness,
        }
    }
}

fn rule(x: f64, y: f64, width: f64, thickness: f64) -> Result<PositionedBox, LayoutError> {
    Ok(PositionedBox::place(
        Point::new(x, y)?,
        BoxTree::rule(width, thickness, 0.0)?,
    ))
}

use super::Budget;
