//! Immutable boxes and explicit ordered stacking operations.

use crate::geometry::{add, extent, finite, subtract};
use crate::{Bounds, GeometryError, Metrics, Point};

/// A finite signed gap in CSS pixels. Negative gaps move the stack cursor back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kern(f64);

impl Kern {
    /// Validates a signed gap, normalizing negative zero.
    pub fn new(amount: f64) -> Result<Self, GeometryError> {
        Ok(Self(finite(amount)?))
    }

    /// The signed cursor movement.
    pub fn amount(self) -> f64 {
        self.0
    }
}

/// One input to a stack; a kern applies along that stack's axis.
#[derive(Debug, Clone, PartialEq)]
pub enum StackItem {
    /// A child to place at the current cursor.
    Box(BoxTree),
    /// Cursor movement with no ink or cross-axis extent.
    Kern(Kern),
}

impl From<BoxTree> for StackItem {
    fn from(value: BoxTree) -> Self {
        Self::Box(value)
    }
}

impl From<Kern> for StackItem {
    fn from(value: Kern) -> Self {
        Self::Kern(value)
    }
}

/// The geometric role of a box; resolved presentation stays within layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// An externally measured leaf with optional ink.
    Leaf,
    /// A filled rectangle covering the logical box.
    Rule,
    /// A filled rectangle covering the logical box in its own paint: a
    /// fraction bar or radical vinculum under an inherited mathcolor.
    ColoredRule(logifos_model::MathColor),
    /// A dashed stroke along the logical box's long axis, as wide as the
    /// box is thick: a table's dashed rule.
    DashedRule,
    /// A dashed stroked rectangle along the logical box's perimeter: a
    /// table's dashed frame, drawn as one closed path so the dash pattern
    /// runs continuously around the four sides from the top-left corner.
    DashedFrame,
    /// A filled panel covering the logical box in its own paint: the
    /// mathbackground panel behind a container's content.
    Background(logifos_model::MathColor),
    /// A baseline-aligned horizontal stack.
    HBox,
    /// A left-aligned vertical stack with an explicit parent baseline.
    VBox,
    /// A stroked ellipse inscribed in the logical box.
    Ellipse,
    /// A stroked quarter ellipse centered at the corner, spanning between
    /// the two edges adjacent to that corner.
    Arc(ArcCorner),
    /// A stroked diagonal strike across the logical box, from the top-left
    /// corner to the bottom-right corner.
    Diagonal,
    /// A stroked diagonal strike across the logical box, from the
    /// bottom-left corner to the top-right corner.
    AntiDiagonal,
    /// A stroked diagonal from the bottom-left corner to the top-right
    /// corner whose top-right end carries an arrowhead.
    AntiDiagonalArrow,
    /// A filled polygon whose vertices live in [`BoxTree::path`], in the
    /// box's local top-left coordinates: a MathJax menclose arrow's shaft
    /// and head (rs#361).
    FilledPolygon,
    /// A stroked open polyline whose vertices live in [`BoxTree::path`],
    /// in the box's local top-left coordinates, with round caps and mitre
    /// joins: the MathJax menclose phasorangle (rs#361).
    StrokedPolyline,
}

/// The corner an [`BoxKind::Arc`] is centered on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// The two barb ends of the anti-diagonal arrow's head, in the box's
/// top-left coordinate space: the head opens from the top-right tip back
/// along the shaft at thirty degrees to either side, four strokes long and
/// at most half the shaft.
pub fn anti_diagonal_arrow_barbs(
    width: f64,
    height: f64,
    stroke_width: f64,
) -> ((f64, f64), (f64, f64)) {
    let diagonal = (width * width + height * height).sqrt();
    let head = (stroke_width * 4.0).min(diagonal / 2.0);
    let (cos, sin) = (0.866_025_403_784_438_6, 0.5);
    let (back_x, back_y) = if diagonal > 0.0 {
        (-width / diagonal, height / diagonal)
    } else {
        (0.0, 0.0)
    };
    let left = (
        width + head * (back_x * cos - back_y * sin),
        head * (back_x * sin + back_y * cos),
    );
    let right = (
        width + head * (back_x * cos + back_y * sin),
        head * (-back_x * sin + back_y * cos),
    );
    (left, right)
}

/// A child's top-left position relative to its parent's top-left origin.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedBox {
    offset: Point,
    node: BoxTree,
}

impl PositionedBox {
    /// Places a child at a top-left offset over the parent's logical box.
    pub fn place(offset: Point, node: BoxTree) -> Self {
        Self { offset, node }
    }

    /// The child's local-to-parent translation.
    pub fn offset(&self) -> Point {
        self.offset
    }

    /// The placed child, retaining its own baseline and local ink bounds.
    pub fn node(&self) -> &BoxTree {
        &self.node
    }
}

/// A validated geometric tree, independent of syntax, font loading, and output.
///
/// Constructors consume signed kerns into child positions and final advance.
/// Intermediate cursor positions can be negative; final logical dimensions
/// must be nonnegative. Ink union retains overhangs and overlapping children.
/// Empty stacks have no ink. Child order is input order with kerns removed.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxTree {
    kind: BoxKind,
    metrics: Metrics,
    ink_bounds: Option<Bounds>,
    children: Vec<PositionedBox>,
    stroke_width: f64,
    /// The vertices of a polygon or polyline paint, relative to the box's
    /// top-left corner; empty for every other kind.
    path: Vec<Point>,
}

impl BoxTree {
    /// Constructs a measured leaf; ink may overhang any logical edge.
    pub fn leaf(metrics: Metrics, ink_bounds: Option<Bounds>) -> Self {
        Self {
            kind: BoxKind::Leaf,
            metrics,
            ink_bounds,
            children: Vec::new(),
            stroke_width: 0.0,
            path: Vec::new(),
        }
    }

    /// Constructs a stroked ellipse inscribed in the logical box; the stroke
    /// band is the node's ink.
    pub fn ellipse(metrics: Metrics, stroke_width: f64) -> Result<Self, GeometryError> {
        let stroke_width = finite(stroke_width)?;
        if stroke_width <= 0.0 {
            return Err(GeometryError::ZeroStroke);
        }
        Ok(Self {
            kind: BoxKind::Ellipse,
            ink_bounds: Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?),
            stroke_width,
            ..Self::leaf(metrics, None)
        })
    }

    /// Constructs a stroked diagonal strike across the logical box; the
    /// stroke band is the node's ink.
    pub fn diagonal(metrics: Metrics, stroke_width: f64) -> Result<Self, GeometryError> {
        let stroke_width = finite(stroke_width)?;
        if stroke_width <= 0.0 {
            return Err(GeometryError::ZeroStroke);
        }
        Ok(Self {
            kind: BoxKind::Diagonal,
            ink_bounds: Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?),
            stroke_width,
            ..Self::leaf(metrics, None)
        })
    }

    /// Constructs a stroked anti-diagonal strike across the logical box;
    /// the stroke band is the node's ink.
    pub fn anti_diagonal(metrics: Metrics, stroke_width: f64) -> Result<Self, GeometryError> {
        let stroke_width = finite(stroke_width)?;
        if stroke_width <= 0.0 {
            return Err(GeometryError::ZeroStroke);
        }
        Ok(Self {
            kind: BoxKind::AntiDiagonal,
            ink_bounds: Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?),
            stroke_width,
            ..Self::leaf(metrics, None)
        })
    }

    /// Constructs a stroked anti-diagonal arrow across the logical box,
    /// pointing at the top-right corner; the shaft and the head's barbs are
    /// the node's ink.
    pub fn anti_diagonal_arrow(metrics: Metrics, stroke_width: f64) -> Result<Self, GeometryError> {
        let stroke_width = finite(stroke_width)?;
        if stroke_width <= 0.0 {
            return Err(GeometryError::ZeroStroke);
        }
        let width = metrics.width();
        let height = metrics.total_height();
        let (left, right) = anti_diagonal_arrow_barbs(width, height, stroke_width);
        let mut ink = Bounds::new(0.0, 0.0, width, height)?;
        for (x, y) in [left, right] {
            let x0 = x.min(0.0);
            let y0 = y.min(0.0);
            ink = ink.union(Bounds::new(x0, y0, x.max(0.0) - x0, y.max(0.0) - y0)?)?;
        }
        Ok(Self {
            kind: BoxKind::AntiDiagonalArrow,
            ink_bounds: Some(ink),
            stroke_width,
            ..Self::leaf(metrics, None)
        })
    }

    /// Constructs a filled polygon from its vertices, in the box's local
    /// top-left coordinates; the vertices' bounding extent is the ink.
    pub fn filled_polygon(metrics: Metrics, points: Vec<Point>) -> Result<Self, GeometryError> {
        for point in &points {
            finite(point.x())?;
            finite(point.y())?;
        }
        let ink_bounds = vertex_bounds(&points, 0.0)?;
        Ok(Self {
            kind: BoxKind::FilledPolygon,
            path: points,
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Constructs a stroked open polyline from its vertices, in the box's
    /// local top-left coordinates, with round caps and mitre joins; the
    /// stroke band around the vertices is the ink.
    pub fn stroked_polyline(
        metrics: Metrics,
        points: Vec<Point>,
        stroke_width: f64,
    ) -> Result<Self, GeometryError> {
        let stroke_width = finite(stroke_width)?;
        if stroke_width <= 0.0 {
            return Err(GeometryError::ZeroStroke);
        }
        for point in &points {
            finite(point.x())?;
            finite(point.y())?;
        }
        let ink_bounds = vertex_bounds(&points, stroke_width / 2.0)?;
        Ok(Self {
            kind: BoxKind::StrokedPolyline,
            path: points,
            stroke_width,
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Constructs a stroked quarter ellipse centered at `corner`, spanning
    /// between the two edges adjacent to it; the stroke band is the node's
    /// ink.
    pub fn arc(
        corner: ArcCorner,
        metrics: Metrics,
        stroke_width: f64,
    ) -> Result<Self, GeometryError> {
        let stroke_width = finite(stroke_width)?;
        if stroke_width <= 0.0 {
            return Err(GeometryError::ZeroStroke);
        }
        Ok(Self {
            kind: BoxKind::Arc(corner),
            ink_bounds: Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?),
            stroke_width,
            ..Self::leaf(metrics, None)
        })
    }

    /// Constructs a dashed rule along the box's long axis: a stroke as
    /// thick as the box is thin, in dashes and gaps two strokes wide. Like
    /// a filled rule, one with either zero width or zero total height has no
    /// ink.
    pub fn dashed_rule(width: f64, height: f64, depth: f64) -> Result<Self, GeometryError> {
        let metrics = Metrics::new(width, height, depth)?;
        let ink_bounds = if metrics.width() == 0.0 || metrics.total_height() == 0.0 {
            None
        } else {
            Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?)
        };
        Ok(Self {
            kind: BoxKind::DashedRule,
            stroke_width: metrics.width().min(metrics.total_height()),
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Constructs a dashed frame: one closed rectangular stroke around the
    /// box's perimeter, as thick as `stroke`, in dashes and gaps two strokes
    /// wide (MathJax's `.mjx-dashed` table frame). Like a filled rule, one
    /// with either zero width or zero total height has no ink.
    pub fn dashed_frame(
        width: f64,
        height: f64,
        depth: f64,
        stroke: f64,
    ) -> Result<Self, GeometryError> {
        let metrics = Metrics::new(width, height, depth)?;
        let stroke = extent(stroke)?;
        let ink_bounds = if metrics.width() == 0.0 || metrics.total_height() == 0.0 {
            None
        } else {
            Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?)
        };
        Ok(Self {
            kind: BoxKind::DashedFrame,
            stroke_width: stroke,
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Constructs an inkless logical spacer.
    pub fn space(metrics: Metrics) -> Self {
        Self::leaf(metrics, None)
    }

    /// Constructs a filled rule, extending from y=0 through height plus depth.
    /// A rule with either zero width or zero total height has no ink.
    pub fn rule(width: f64, height: f64, depth: f64) -> Result<Self, GeometryError> {
        let metrics = Metrics::new(width, height, depth)?;
        let ink_bounds = if metrics.width() == 0.0 || metrics.total_height() == 0.0 {
            None
        } else {
            Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?)
        };
        Ok(Self {
            kind: BoxKind::Rule,
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Constructs a filled rule in its own paint (an inherited mathcolor on
    /// a fraction bar or radical vinculum); zero width or height has no ink.
    pub fn colored_rule(
        metrics: Metrics,
        color: logifos_model::MathColor,
    ) -> Result<Self, GeometryError> {
        let ink_bounds = if metrics.width() == 0.0 || metrics.total_height() == 0.0 {
            None
        } else {
            Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?)
        };
        Ok(Self {
            kind: BoxKind::ColoredRule(color),
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Constructs a background panel: ink covers the logical box, painted in
    /// the panel's own color rather than the document's.
    pub fn background(
        metrics: Metrics,
        color: logifos_model::MathColor,
    ) -> Result<Self, GeometryError> {
        let ink_bounds = if metrics.width() == 0.0 || metrics.total_height() == 0.0 {
            None
        } else {
            Some(Bounds::new(
                0.0,
                0.0,
                metrics.width(),
                metrics.total_height(),
            )?)
        };
        Ok(Self {
            kind: BoxKind::Background(color),
            ..Self::leaf(metrics, ink_bounds)
        })
    }

    /// Places children left-to-right, aligning every child baseline.
    /// Width is the ordered sum of advances and kerns; height and depth are
    /// the maximum child height and depth, respectively.
    pub fn hbox(items: Vec<StackItem>) -> Result<Self, GeometryError> {
        let mut width = 0.0;
        let mut height: f64 = 0.0;
        let mut depth: f64 = 0.0;
        let mut children = Vec::new();
        for item in items {
            match item {
                StackItem::Kern(kern) => width = add(width, kern.amount())?,
                StackItem::Box(node) => {
                    let offset = Point::new(width, 0.0)?;
                    width = add(width, node.metrics.width())?;
                    height = height.max(node.metrics.height());
                    depth = depth.max(node.metrics.depth());
                    children.push(PositionedBox { offset, node });
                }
            }
        }
        let metrics = Metrics::new(width, height, depth)?;
        for child in &mut children {
            child.offset = Point::new(
                child.offset.x(),
                subtract(height, child.node.metrics.height())?,
            )?;
        }
        Self::stack(BoxKind::HBox, metrics, children)
    }

    /// Stacks children top-to-bottom, with their left edges at x=0.
    ///
    /// The baseline is measured down from the parent origin and must be within
    /// the final vertical advance. It does not realign child baselines. Width
    /// is the maximum child advance; total height is the ordered sum of child
    /// vertical extents and signed kerns. An empty stack accepts baseline zero.
    pub fn vbox(items: Vec<StackItem>, baseline: f64) -> Result<Self, GeometryError> {
        let baseline = extent(baseline)?;
        let mut width: f64 = 0.0;
        let mut total = 0.0;
        let mut children = Vec::new();
        for item in items {
            match item {
                StackItem::Kern(kern) => total = add(total, kern.amount())?,
                StackItem::Box(node) => {
                    let offset = Point::new(0.0, total)?;
                    total = add(total, node.metrics.total_height())?;
                    width = width.max(node.metrics.width());
                    children.push(PositionedBox { offset, node });
                }
            }
        }
        let total = extent(total)?;
        if baseline > total {
            return Err(GeometryError::BaselineOutOfBounds);
        }
        let metrics = Metrics::new(width, baseline, subtract(total, baseline)?)?;
        Self::stack(BoxKind::VBox, metrics, children)
    }

    /// A custom composition: children positioned absolutely over the
    /// parent's logical box (an overlay such as an enclosure's border);
    /// ink unions the translated children.
    pub fn composed(
        kind: BoxKind,
        metrics: Metrics,
        children: Vec<PositionedBox>,
    ) -> Result<Self, GeometryError> {
        Self::stack(kind, metrics, children)
    }

    fn stack(
        kind: BoxKind,
        metrics: Metrics,
        children: Vec<PositionedBox>,
    ) -> Result<Self, GeometryError> {
        let mut ink: Option<Bounds> = None;
        for child in &children {
            if let Some(bounds) = child.node.ink_bounds {
                let bounds = bounds.translated(child.offset)?;
                ink = Some(match ink {
                    None => bounds,
                    Some(previous) => previous.union(bounds)?,
                });
            }
        }
        Ok(Self {
            kind,
            metrics,
            ink_bounds: ink,
            children,
            stroke_width: 0.0,
            path: Vec::new(),
        })
    }

    /// The box's geometric role.
    pub fn kind(&self) -> BoxKind {
        self.kind
    }

    /// The stroked shape's stroke width; zero on non-stroked kinds.
    pub fn stroke_width(&self) -> f64 {
        self.stroke_width
    }

    /// The vertices of a polygon or polyline paint, in local top-left
    /// coordinates; empty for every other kind.
    pub fn path(&self) -> &[Point] {
        &self.path
    }

    /// Logical advance metrics in CSS pixels.
    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// Union of actual ink in this box's coordinate system, without clipping.
    pub fn ink_bounds(&self) -> Option<Bounds> {
        self.ink_bounds
    }

    /// Positioned children in stable input order.
    pub fn children(&self) -> &[PositionedBox] {
        &self.children
    }
}

/// The ink rectangle of a vertex list, grown by `margin` on every side;
/// an empty list has no ink.
fn vertex_bounds(points: &[Point], margin: f64) -> Result<Option<Bounds>, GeometryError> {
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for point in points {
        min_x = min_x.min(point.x());
        max_x = max_x.max(point.x());
        min_y = min_y.min(point.y());
        max_y = max_y.max(point.y());
    }
    if points.is_empty() {
        return Ok(None);
    }
    Ok(Some(Bounds::new(
        min_x - margin,
        min_y - margin,
        max_x - min_x + margin * 2.0,
        max_y - min_y + margin * 2.0,
    )?))
}
