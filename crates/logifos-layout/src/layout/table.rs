//! Tables: a column grid of baseline-aligned rows, centered on the math
//! axis per MathML Core section 3.5's inline-table semantics. The table's
//! styling vocabulary (column and row rules, per-column and per-row
//! alignments, row and column spacing, an authored width) rides the model.

use super::{LayoutError, Node, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::geometry::{add, subtract};
use crate::{BoxKind, BoxTree, GeometryError, Kern, Metrics, Point, PositionedBox, StackItem};
use logifos_model::{ColumnAlign, RowAlign, TableLines, TableStyle};

/// The em and ex shares Core's mtd stylesheet applies as cell padding.
const HORIZONTAL_PAD_EM: f64 = 0.4;
const VERTICAL_PAD_EX: f64 = 0.5;
/// CSS fallback for the ex unit when the face carries no OS/2 sxHeight.
const EX_EM_FALLBACK: f64 = 0.5;

/// One laid-out cell and the alignments it carries of its own; the
/// column's and the row's fill an absent one.
pub(super) struct Cell<'a> {
    pub node: Node<'a>,
    pub column: Option<ColumnAlign>,
    pub vertical: Option<RowAlign>,
}

pub(super) fn table<'a>(
    rows: Vec<Vec<Cell<'a>>>,
    labels: Vec<Option<Node<'a>>>,
    table_style: &TableStyle,
    fonts: &mut FontProvider,
    layout_style: ResolvedStyle,
    math_display: bool,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return super::table_mathjax::table(
            rows,
            labels,
            table_style,
            fonts,
            layout_style,
            math_display,
        );
    }
    let size = layout_style.font_size_px;
    // The design's matrix defaults, read before the face borrow.
    let (equal_rows, equal_cols, outside_rows, outside_cols, cell_align, row_gap_em, column_gap_em) = {
        let design = fonts.design();
        (
            design.matrix_equal_row_heights() == Some(true),
            design.matrix_equal_column_widths() == Some(true),
            design.matrix_gap_outside_rows() == Some(true),
            design.matrix_gap_outside_columns() == Some(true),
            design.matrix_cell_alignment(),
            design.matrix_row_gap_em(),
            design.matrix_column_gap_em(),
        )
    };
    let font = fonts.primary();
    let ex = match font.x_height {
        Some(units) => f64::from(units) * size / f64::from(font.metrics.units_per_em),
        None => EX_EM_FALLBACK * size,
    };
    let horizontal_pad = HORIZONTAL_PAD_EM * size;
    let vertical_pad = VERTICAL_PAD_EX * ex;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let row_count = rows.len();
    // The table's authored spacing wins; the design's gap applies where the
    // table states none.
    let row_gap = |index: usize| -> f64 {
        table_style
            .row_spacing
            .get(index)
            .or_else(|| table_style.row_spacing.last())
            .map_or(row_gap_em.map_or(0.0, |em| em * size), |length| {
                length.px(size, ex)
            })
    };
    let column_gap = |index: usize| -> f64 {
        table_style
            .column_spacing
            .get(index)
            .or_else(|| table_style.column_spacing.last())
            .map_or(column_gap_em.map_or(0.0, |em| em * size), |length| {
                length.px(size, ex)
            })
    };
    let row_align = |index: usize| -> RowAlign {
        table_style
            .row_align
            .get(index)
            .or_else(|| table_style.row_align.last())
            .copied()
            .unwrap_or(RowAlign::Baseline)
    };
    let column_align = |index: usize| -> ColumnAlign {
        table_style
            .column_align
            .get(index)
            .or_else(|| table_style.column_align.last())
            .copied()
            .unwrap_or(cell_align.unwrap_or(ColumnAlign::Center))
    };

    // Grid pass: padded extents fix the column widths and row extents;
    // ragged rows leave trailing cells empty.
    let mut column_widths = vec![0.0f64; columns];
    let mut row_extents = Vec::with_capacity(row_count);
    for row in &rows {
        let mut widths = Vec::with_capacity(columns);
        let mut height = 0.0f64;
        let mut depth = 0.0f64;
        for (column, node) in row
            .iter()
            .map(Some)
            .chain(std::iter::repeat_n(None, columns))
            .take(columns)
            .enumerate()
        {
            let (width, cell_height, cell_depth) = node.map_or((0.0, 0.0, 0.0), |cell| {
                (
                    cell.node.tree.metrics().width(),
                    cell.node.tree.metrics().height(),
                    cell.node.tree.metrics().depth(),
                )
            });
            let padded = add(add(width, horizontal_pad)?, horizontal_pad)?;
            height = height.max(add(cell_height, vertical_pad)?);
            depth = depth.max(add(cell_depth, vertical_pad)?);
            column_widths[column] = column_widths[column].max(padded);
            widths.push(add(add(width, horizontal_pad)?, horizontal_pad)?);
        }
        row_extents.push((widths, height, depth));
    }

    // The design's equal extents: every row takes the tallest row's
    // measures, every column the widest column's width.
    if equal_cols {
        let widest = column_widths.iter().copied().fold(0.0, f64::max);
        column_widths.iter_mut().for_each(|width| *width = widest);
        for (widths, ..) in &mut row_extents {
            widths.iter_mut().for_each(|width| *width = widest);
        }
    }
    if equal_rows {
        let tallest = row_extents
            .iter()
            .map(|(_, height, _)| *height)
            .fold(0.0, f64::max);
        let deepest = row_extents
            .iter()
            .map(|(_, _, depth)| *depth)
            .fold(0.0, f64::max);
        for (_, height, depth) in &mut row_extents {
            *height = tallest;
            *depth = deepest;
        }
    }

    // Row pass: cells place themselves per the column alignment and the row
    // alignment, and every glyph records its final in-table offset directly.
    let mut row_trees = Vec::with_capacity(row_count);
    let mut row_bottoms = Vec::with_capacity(row_count);
    let mut glyphs = Vec::new();
    // The design's outer gaps put half the first gap before the first row
    // (and column), so cells border consistently.
    let lead_row_gap = if outside_rows { row_gap(0) / 2.0 } else { 0.0 };
    let lead_column_gap = if outside_cols {
        column_gap(0) / 2.0
    } else {
        0.0
    };
    let mut rows_before = lead_row_gap;
    for (row_index, (row, (widths, height, depth))) in
        rows.into_iter().zip(row_extents.iter()).enumerate()
    {
        let row_total = add(*height, *depth)?;
        let mut x = lead_column_gap;
        let mut children = Vec::with_capacity(columns);
        let mut cells = row.into_iter();
        for column in 0..columns {
            let cell = cells.next();
            // A cell's own alignments override its column's and its row's.
            let horizontal = cell
                .as_ref()
                .and_then(|cell| cell.column)
                .unwrap_or(column_align(column));
            let alignment = cell
                .as_ref()
                .and_then(|cell| cell.vertical)
                .unwrap_or(row_align(row_index));
            let natural = widths[column];
            let extra = subtract(column_widths[column], natural)?;
            let lead_extra = match horizontal {
                ColumnAlign::Left => 0.0,
                ColumnAlign::Right => extra,
                ColumnAlign::Center => extra / 2.0,
            };
            let cell_x = add(x, lead_extra)?;
            if let Some(Cell { mut node, .. }) = cell {
                let cell_height = node.tree.metrics().height();
                let cell_depth = node.tree.metrics().depth();
                let padded_height = add(cell_height, vertical_pad)?;
                let padded_depth = add(cell_depth, vertical_pad)?;
                let padded_total = add(padded_height, padded_depth)?;
                let cell_y = match alignment {
                    RowAlign::Top => 0.0,
                    RowAlign::Baseline => subtract(*height, padded_height)?,
                    RowAlign::Bottom => subtract(row_total, padded_total)?,
                    RowAlign::Center => subtract(row_total, padded_total)? / 2.0,
                };
                let offset = Point::new(
                    add(cell_x, horizontal_pad)?,
                    add(add(rows_before, cell_y)?, vertical_pad)?,
                )?;
                for glyph in &mut node.glyphs {
                    glyph.origin = glyph.origin.translated(offset)?;
                }
                glyphs.extend(node.glyphs);
                children.push(PositionedBox::place(Point::new(cell_x, cell_y)?, node.tree));
            }
            x = add(x, column_widths[column])?;
            if column + 1 < columns {
                x = add(x, column_gap(column))?;
            }
        }
        let row_width = if outside_cols {
            add(x, column_gap(0) / 2.0)?
        } else {
            x
        };
        let tree = BoxTree::composed(
            BoxKind::HBox,
            Metrics::new(row_width, *height, *depth)?,
            children,
        )?;
        row_trees.push(tree);
        let bottom = add(rows_before, row_total)?;
        row_bottoms.push(bottom);
        rows_before = bottom;
        if row_index + 1 < row_count {
            rows_before = add(rows_before, row_gap(row_index))?;
        }
    }

    // The table's center rides the math axis; a table smaller than twice the
    // axis floats above the baseline inside a wrapper carrying the gap.
    let total = if outside_rows {
        add(rows_before, row_gap(row_count.saturating_sub(1)) / 2.0)?
    } else {
        rows_before
    };
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, size)?;
    let baseline = add(total / 2.0, axis)?;
    let items = {
        let mut items = Vec::with_capacity(row_count * 2 + 2);
        if lead_row_gap != 0.0 {
            items.push(StackItem::Kern(Kern::new(lead_row_gap)?));
        }
        for (index, tree) in row_trees.into_iter().enumerate() {
            if index > 0 {
                items.push(StackItem::Kern(Kern::new(row_gap(index - 1))?));
            }
            items.push(StackItem::Box(tree));
        }
        if outside_rows {
            items.push(StackItem::Kern(Kern::new(
                row_gap(row_count.saturating_sub(1)) / 2.0,
            )?));
        }
        items
    };
    let mut tree = if baseline <= total {
        BoxTree::vbox(items, baseline)?
    } else {
        let inner = BoxTree::vbox(items, total)?;
        BoxTree::vbox(
            vec![
                StackItem::Box(inner),
                StackItem::Kern(Kern::new(baseline - total)?),
            ],
            baseline,
        )?
    };
    let thickness = fonts.math_constant_px(MathConstant::FractionRuleThickness, size)?;

    // Row rules: one thin rule at every interior row boundary, centered on
    // the gap, spanning the table's full width; the authored spelling list
    // cycles over the boundaries, and a `none` boundary draws no rule.
    if table_style
        .row_lines
        .iter()
        .any(|lines| *lines != TableLines::None)
    {
        let lines = &table_style.row_lines;
        let metrics = tree.metrics();
        let mut children = vec![PositionedBox::place(Point::default(), tree)];
        for (index, bottom) in row_bottoms
            .iter()
            .enumerate()
            .take(row_count.saturating_sub(1))
        {
            let lines = lines[index % lines.len()];
            if lines == TableLines::None {
                continue;
            }
            let y = add(*bottom, row_gap(index) / 2.0)?;
            children.push(PositionedBox::place(
                Point::new(0.0, y)?,
                rule(metrics.width(), thickness, 0.0, lines)?,
            ));
        }
        tree = BoxTree::composed(BoxKind::VBox, metrics, children)?;
    }

    // Column rules: one thin rule per column boundary, centered on the
    // boundary, spanning the table's full height; the spelling list cycles
    // over the boundaries.
    if table_style
        .column_lines
        .iter()
        .any(|lines| *lines != TableLines::None)
    {
        let lines = &table_style.column_lines;
        let metrics = tree.metrics();
        let mut children = Vec::with_capacity(columns);
        children.push(PositionedBox::place(Point::default(), tree));
        let mut boundary = 0.0;
        for (column, column_width) in column_widths
            .iter()
            .enumerate()
            .take(columns.saturating_sub(1))
        {
            let lines = lines[column % lines.len()];
            boundary = add(boundary, *column_width)?;
            let gap = column_gap(column);
            if lines != TableLines::None {
                let x = subtract(add(boundary, gap / 2.0)?, thickness / 2.0)?;
                children.push(PositionedBox::place(
                    Point::new(x, 0.0)?,
                    rule(thickness, metrics.height(), metrics.depth(), lines)?,
                ));
            }
            boundary = add(boundary, gap)?;
        }
        tree = BoxTree::composed(BoxKind::HBox, metrics, children)?;
    }

    // The authored width sets the table's logical width; content that
    // overflows stays visible, since the emitter unions the ink bounds.
    if let Some(width) = table_style.width {
        let px = width.px(size, ex);
        let metrics = tree.metrics();
        tree = BoxTree::composed(
            BoxKind::HBox,
            Metrics::new(px, metrics.height(), metrics.depth())?,
            vec![PositionedBox::place(Point::default(), tree)],
        )?;
    }

    // Outer frame: thin rules on the table's four edges, centered on the
    // edge lines; dashed when authored so.
    if table_style.frame != TableLines::None {
        let lines = table_style.frame;
        let metrics = tree.metrics();
        let width = metrics.width();
        let height = add(metrics.height(), metrics.depth())?;
        let mut children = vec![PositionedBox::place(Point::default(), tree)];
        let half = thickness / 2.0;
        children.push(PositionedBox::place(
            Point::new(0.0, subtract(height, half)?)?,
            rule(width, thickness, 0.0, lines)?,
        ));
        children.push(PositionedBox::place(
            Point::new(0.0, 0.0)?,
            rule(width, thickness, 0.0, lines)?,
        ));
        children.push(PositionedBox::place(
            Point::new(subtract(half, width)?, 0.0)?,
            rule(thickness, metrics.height(), metrics.depth(), lines)?,
        ));
        children.push(PositionedBox::place(
            Point::new(subtract(width, half)?, 0.0)?,
            rule(thickness, metrics.height(), metrics.depth(), lines)?,
        ));
        tree = BoxTree::composed(BoxKind::HBox, metrics, children)?;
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

/// One table rule: a filled rule, or a dashed stroke along its long axis
/// when the table's line style says so.
fn rule(width: f64, height: f64, depth: f64, lines: TableLines) -> Result<BoxTree, GeometryError> {
    match lines {
        TableLines::Dashed => BoxTree::dashed_rule(width, height, depth),
        TableLines::None | TableLines::Solid => BoxTree::rule(width, height, depth),
    }
}
