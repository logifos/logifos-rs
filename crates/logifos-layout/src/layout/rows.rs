use super::radical;
use super::{build, child_path, operator, Budget, LayoutError, Node, ResolvedStyle};
use crate::font::math::Direction;
use crate::font::FontProvider;
use crate::geometry::add;
use crate::geometry::subtract;
use crate::{BoxTree, Kern, Metrics, Point, StackItem};
use logifos_model::{Formula, LineBreakStyle};

pub(super) fn stack(parts: Vec<(Node<'_>, f64, f64)>) -> Result<Node<'_>, LayoutError> {
    let empty = parts.iter().all(|(node, _, _)| node.empty);
    let mut glyph_runs = Vec::new();
    let mut items = Vec::new();
    for (node, before, after) in parts {
        items.push(StackItem::Kern(Kern::new(before)?));
        items.push(StackItem::Box(node.tree));
        items.push(StackItem::Kern(Kern::new(after)?));
        glyph_runs.push(node.glyphs);
    }
    let tree = BoxTree::hbox(items)?;
    let mut glyphs = Vec::new();
    for (run, child) in glyph_runs.into_iter().zip(tree.children()) {
        for mut glyph in run {
            glyph.origin = glyph.origin.translated(child.offset())?;
            glyphs.push(glyph);
        }
    }
    Ok(Node {
        tree,
        glyphs,
        operator: None,
        operator_font_size_px: None,
        italic: 0.0,
        empty,
        right_space: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: None,
    })
}

/// A row whose children carry explicit line breaks lays out as a
/// top-to-bottom stack of ordinary rows (MathML 3 linebreaking; Core has
/// no automatic breaking, so only the explicit `newline` splits). The
/// break's operator content ends the current line or starts the next one
/// per its `linebreakstyle`; the stack baseline rides the last line.
pub(super) fn lined<'a>(
    formulas: &[Formula],
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
) -> Result<Option<Node<'a>>, LayoutError> {
    if !formulas
        .iter()
        .any(|child| matches!(child, Formula::LineBreak { .. }))
    {
        return Ok(None);
    }
    let mut lines: Vec<Vec<Node>> = vec![Vec::new()];
    for (index, formula) in formulas.iter().enumerate() {
        let at = child_path(path, index);
        match formula {
            Formula::LineBreak {
                content,
                style: placement,
            } => {
                let content = content
                    .as_ref()
                    .map(|child| build(child, fonts, style, budget, depth + 1, &at))
                    .transpose()?;
                if let (Some(operator), LineBreakStyle::After) = (&content, placement) {
                    if let Some(line) = lines.last_mut() {
                        line.push(share(operator)?);
                    }
                }
                lines.push(Vec::new());
                if let (Some(operator), LineBreakStyle::Before) = (&content, placement) {
                    if let Some(line) = lines.last_mut() {
                        line.push(share(operator)?);
                    }
                }
            }
            formula => {
                let child = build(formula, fonts, style, budget, depth + 1, &at)?;
                if let Some(line) = lines.last_mut() {
                    line.push(child);
                }
            }
        }
    }
    // A trailing break's newline ends the formula; nothing follows it.
    if lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    let mut trees = Vec::with_capacity(lines.len());
    let mut glyph_runs = Vec::with_capacity(lines.len());
    for line in lines {
        let row = row(line, fonts, style)?;
        trees.push(row.tree);
        glyph_runs.push(row.glyphs);
    }
    let mut items = Vec::with_capacity(trees.len());
    let mut before = 0.0;
    let mut offsets = Vec::with_capacity(trees.len());
    for tree in &trees {
        offsets.push(before);
        before = add(before, tree.metrics().total_height())?;
        items.push(StackItem::Box(tree.clone()));
    }
    let baseline = subtract(
        before,
        trees.last().map_or(0.0, |tree| tree.metrics().depth()),
    )?;
    let tree = BoxTree::vbox(items, baseline)?;
    let mut glyphs = Vec::new();
    for (run, offset) in glyph_runs.into_iter().zip(offsets) {
        for mut glyph in run {
            glyph.origin = glyph.origin.translated(Point::new(0.0, offset)?)?;
            glyphs.push(glyph);
        }
    }
    Ok(Some(Node {
        tree,
        glyphs,
        operator: None,
        operator_font_size_px: None,
        italic: 0.0,
        empty: false,
        right_space: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: None,
    }))
}

/// Clones one built node so it can ride its line.
fn share<'a>(operator: &Node<'a>) -> Result<Node<'a>, LayoutError> {
    Ok(operator.clone())
}

pub(super) fn row<'a>(
    children: Vec<Node<'a>>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    // Core 3.3.1.1: the fences (stretchy operators with block stretch axis)
    // re-lay at the other children's ink extents; with only fences present
    // the constraint is (0, 0).
    let mut ink_ascent = 0.0f64;
    let mut ink_descent = 0.0f64;
    for node in &children {
        if node.operator.is_some_and(operator::is_fence) && !node.stretchy_fixed {
            continue;
        }
        ink_ascent = ink_ascent.max(super::baseline::ink_ascent(&node.tree));
        ink_descent = ink_descent.max(super::baseline::ink_descent(&node.tree));
    }
    // The design's bracket behaviors: a symmetric extent stretches the
    // fence equally around the axis; center-on-axis shifts the row after
    // assembly.
    let symmetric_extent = fonts.design().bracket_extent_symmetric() == Some(true);
    let children = children
        .into_iter()
        .map(|node| {
            match node
                .operator
                .filter(|t| operator::is_fence(t) && !node.stretchy_fixed)
            {
                Some(text) => {
                    let color = node.glyphs.first().and_then(|glyph| glyph.color);
                    let node_name = node.glyphs.first().and_then(|glyph| glyph.node.clone());
                    let size = node.operator_font_size_px.unwrap_or(style.font_size_px);
                    // Core 3.2.4: maxsize caps the stretch as a fraction of
                    // the operator's natural extent.
                    let cap = node.max_size_percent.map(|fraction| {
                        let ch = text.chars().next().unwrap_or('(');
                        fonts
                            .measure(ch, size)
                            .map(|natural| {
                                let ink = natural.ink_bounds.map_or(0.0, |bounds| bounds.height());
                                ink * fraction
                            })
                            .unwrap_or(0.0)
                    });
                    let mut stretched = stretched_fence(
                        text,
                        ink_ascent,
                        ink_descent,
                        fonts,
                        size,
                        color,
                        cap,
                        symmetric_extent,
                        node_name.as_deref(),
                    )?;
                    // Invisible embellished operators still stretch and space,
                    // but re-layout must not restore their painted output.
                    if node.tree.ink_bounds().is_none() && node.glyphs.is_empty() {
                        stretched.tree = BoxTree::space(stretched.tree.metrics());
                        stretched.glyphs.clear();
                    }
                    Ok(stretched)
                }
                None => Ok(node),
            }
        })
        .collect::<Result<Vec<_>, LayoutError>>()?;
    let count = children.iter().filter(|node| !node.empty).count();
    let core = if count == 1 {
        children
            .iter()
            .find(|node| !node.empty)
            .and_then(|node| node.operator)
    } else {
        None
    };
    let core_space = if core.is_some() {
        children
            .iter()
            .find(|node| !node.empty)
            .and_then(|node| node.right_space)
    } else {
        None
    };
    let core_lead = if core.is_some() {
        children
            .iter()
            .find(|node| !node.empty)
            .and_then(|node| node.left_space)
    } else {
        None
    };
    let core_style = if core.is_some() {
        children
            .iter()
            .find(|node| !node.empty)
            .and_then(|node| node.operator_font_size_px)
    } else {
        None
    };
    let mut previous_italic = 0.0;
    let mut index = 0;
    let spacing = fonts.design().spacing();
    let mut parts = Vec::new();
    for node in children {
        let (lead, trail) = if core.is_none() {
            node.operator.map_or((0.0, 0.0), |text| {
                let (mut lead, trail) = operator::space(
                    text,
                    operator::form(index, count),
                    node.operator_font_size_px.unwrap_or(style.font_size_px),
                    spacing,
                    node.right_space,
                );
                if let Some(left) = node.left_space {
                    lead = left;
                }
                (lead, trail)
            })
        } else {
            (0.0, core_lead.unwrap_or(0.0))
        };
        let correction = if !node.empty && node.italic == 0.0 {
            previous_italic
        } else {
            0.0
        };
        if !node.empty {
            previous_italic = node.italic;
            index += 1;
        }
        parts.push((node, correction + lead, trail));
    }
    let mut node = stack(parts)?;
    node.operator = core;
    node.operator_font_size_px = core_style;
    node.right_space = core_space;
    node.italic = previous_italic;
    if fonts.design().bracket_center_on_axis() == Some(true) {
        node = center_on_axis(node, fonts, style.font_size_px)?;
    }
    Ok(node)
}

/// The design's center-on-axis placement: the row's ink centre moves onto
/// the math axis by wrapping it in a shifted box, baseline and glyphs
/// following.
fn center_on_axis<'a>(
    node: Node<'a>,
    fonts: &mut FontProvider,
    font_size_px: f64,
) -> Result<Node<'a>, LayoutError> {
    let ink_ascent = super::baseline::ink_ascent(&node.tree);
    let ink_descent = super::baseline::ink_descent(&node.tree);
    let axis = fonts.math_constant_px(crate::font::math::MathConstant::AxisHeight, font_size_px)?;
    // Baseline coordinates, y downward: the ink centre sits at
    // (descent - ascent) / 2 and the axis at -axis_height.
    let shift = -axis - (ink_descent - ink_ascent) / 2.0;
    if shift == 0.0 {
        return Ok(node);
    }
    let metrics = node.tree.metrics();
    // The baseline stays where the surrounding line put it; only the
    // content displaces, so the recorded band hugs the displaced ink: the
    // extent above the baseline follows the shift, and the extent below
    // clamps at the baseline when the content's bottom rises above it (a
    // descent-less row centred by an upward shift).
    let height = subtract(metrics.height(), shift)?;
    let tree = BoxTree::composed(
        crate::BoxKind::HBox,
        Metrics::new(metrics.width(), height, (metrics.depth() + shift).max(0.0))?,
        vec![crate::PositionedBox::place(
            Point::new(0.0, 0.0)?,
            node.tree,
        )],
    )?;
    let mut glyphs = node.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(0.0, shift)?)?;
    }
    Ok(Node {
        tree,
        glyphs,
        operator: node.operator,
        operator_font_size_px: node.operator_font_size_px,
        italic: node.italic,
        empty: node.empty,
        right_space: node.right_space,
        left_space: node.left_space,
        stretchy_fixed: node.stretchy_fixed,
        movable_limits: node.movable_limits,
        max_size_percent: node.max_size_percent,
    })
}

/// Re-lays one fence as a vertically stretched glyph box spanning the row's
/// ink extents, replacing its natural-size token.
#[allow(clippy::too_many_arguments)]
fn stretched_fence<'a>(
    text: &'a str,
    ascent: f64,
    descent: f64,
    fonts: &mut FontProvider,
    font_size_px: f64,
    color: Option<crate::layout::MathColor>,
    cap: Option<f64>,
    symmetric: bool,
    node: Option<&str>,
) -> Result<Node<'a>, LayoutError> {
    let ch = text.chars().next().unwrap_or('(');
    // Symmetric extent: the fence extends equally above and below the
    // baseline (twice the larger ink half) instead of spanning the ink.
    let (ascent, descent) = if symmetric {
        let half = ascent.max(descent);
        (half, half)
    } else {
        (ascent, descent)
    };
    let target = match cap {
        Some(cap) => add(ascent, descent)?.min(cap),
        None => add(ascent, descent)?,
    };
    let stretched = fonts.expand_stretch(ch, Direction::Vertical, target, font_size_px)?;
    let tree = BoxTree::leaf(
        Metrics::new(stretched.advance_px, ascent.max(0.0), descent.max(0.0))?,
        None,
    );
    let glyphs = radical::stretched_pieces(&stretched, ch, 0.0, font_size_px, color, node)?;
    Ok(Node {
        tree,
        glyphs,
        operator: Some(text),
        operator_font_size_px: Some(font_size_px),
        italic: 0.0,
        empty: false,
        right_space: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: None,
    })
}

pub(super) fn finish(
    node: Node<'_>,
    style: ResolvedStyle,
    spacing: crate::design::Spacing,
) -> Result<Node<'_>, LayoutError> {
    let (lead, trail) = node.operator.map_or((0.0, 0.0), |text| {
        operator::space(
            text,
            operator::form(0, 1),
            node.operator_font_size_px.unwrap_or(style.font_size_px),
            spacing,
            node.right_space,
        )
    });
    let trailing = node.italic;
    stack(vec![(node, lead, trail + trailing)])
}
