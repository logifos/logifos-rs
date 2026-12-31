//! MathJax 4's table geometry for the `mathjax` profile (rs#299), ported
//! from the mtable/mtr/mtd layout wrappers: no cell padding, a 0.75/0.25 em
//! strut on every cell, rowspacing 1ex (0.431 em), columnspacing 0.8em,
//! 0.07 em rules that consume their gap slot, framespacing inside a frame
//! and the table centred on the math axis. Authored spacing, alignment,
//! line, frame and width attributes (and the design's matrix overrides)
//! still win; an absent attribute takes MathJax's default.

use super::table::Cell;
use super::{LayoutError, Node, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::geometry::{add, subtract};
use crate::mathjax;
use crate::{BoxKind, BoxTree, GeometryError, Kern, Metrics, Point, PositionedBox, StackItem};
use logifos_model::{ColumnAlign, Length, RowAlign, TableLines, TableStyle};

pub(super) fn table<'a>(
    rows: Vec<Vec<Cell<'a>>>,
    table_style: &TableStyle,
    fonts: &mut FontProvider,
    layout_style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    let size = layout_style.font_size_px;
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, size)?;
    let (
        equal_rows,
        equal_cols,
        outside_rows,
        outside_cols,
        cell_align,
        design_row_gap,
        design_column_gap,
    ) = {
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
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let row_count = rows.len();

    // Spacing: the authored list repeats its last entry; an absent list takes
    // the design's matrix gap, then MathJax's default (in em).
    let gap = |list: &[Length], index: usize, design: Option<f64>, default: f64| -> f64 {
        list.get(index).or_else(|| list.last()).map_or_else(
            || design.unwrap_or(default),
            |length| mathjax::length_em(length, 1.0),
        ) * size
    };
    let row_gap = |index: usize| {
        gap(
            &table_style.row_spacing,
            index,
            design_row_gap,
            mathjax::ROWSPACING,
        )
    };
    let column_gap = |index: usize| {
        gap(
            &table_style.column_spacing,
            index,
            design_column_gap,
            mathjax::COLUMNSPACING,
        )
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

    // Rules: the lists repeat their last entry; a non-none entry is a
    // 0.07 em rule that consumes its own gap slot.
    let rule_thickness = (0..columns.saturating_sub(1))
        .map(|index| {
            table_style
                .column_lines
                .get(index)
                .or_else(|| table_style.column_lines.last())
                .copied()
                .unwrap_or(TableLines::None)
        })
        .map(|lines| {
            (
                lines,
                if lines == TableLines::None {
                    0.0
                } else {
                    mathjax::TABLE_RULE * size
                },
            )
        })
        .collect::<Vec<_>>();
    let row_rule = (0..row_count.saturating_sub(1))
        .map(|index| {
            table_style
                .row_lines
                .get(index)
                .or_else(|| table_style.row_lines.last())
                .copied()
                .unwrap_or(TableLines::None)
        })
        .map(|lines| {
            (
                lines,
                if lines == TableLines::None {
                    0.0
                } else {
                    mathjax::TABLE_RULE * size
                },
            )
        })
        .collect::<Vec<_>>();
    let column_space = (0..columns.saturating_sub(1))
        .map(column_gap)
        .collect::<Vec<_>>();
    let row_space = (0..row_count.saturating_sub(1))
        .map(row_gap)
        .collect::<Vec<_>>();

    // Frame: MathJax pads inside the frame by framespacing (0.4 em each
    // side, 0.5 ex above and below) only when a frame is drawn.
    let frame = table_style.frame;
    let has_frame = frame != TableLines::None;
    let frame_line = if has_frame {
        mathjax::TABLE_RULE * size
    } else {
        0.0
    };
    let frame_space = if has_frame {
        [
            mathjax::FRAMESPACING_X * size,
            mathjax::FRAMESPACING_Y * size,
            mathjax::FRAMESPACING_X * size,
        ]
    } else {
        [0.0; 3]
    };
    let lead_row_gap = if outside_rows { row_gap(0) / 2.0 } else { 0.0 };
    let lead_column_gap = if outside_cols {
        column_gap(0) / 2.0
    } else {
        0.0
    };

    // Grid pass: every cell reaches the 0.75/0.25 em strut; the row extent
    // follows the row's alignment (adjustHD), the column width the widest
    // cell.
    let strut_h = mathjax::STRUT_H * size;
    let strut_d = mathjax::STRUT_D * size;
    let mut row_h = vec![0.0f64; row_count];
    let mut row_d = vec![0.0f64; row_count];
    let mut col_w = vec![0.0f64; columns];
    let mut cell_extents = Vec::with_capacity(row_count);
    for (r, row) in rows.iter().enumerate() {
        let mut extents = vec![(0.0f64, 0.0f64); columns];
        for (c, cell) in row.iter().enumerate() {
            let metrics = cell.node.tree.metrics();
            let width = metrics.width();
            let height = metrics.height().max(strut_h);
            let depth = metrics.depth().max(strut_d);
            extents[c] = (height, depth);
            col_w[c] = col_w[c].max(width);
            match cell.vertical.unwrap_or_else(|| row_align(r)) {
                RowAlign::Top => {
                    if height > row_h[r] {
                        row_d[r] -= height - row_h[r];
                        row_h[r] = height;
                    }
                    if height + depth > row_h[r] + row_d[r] {
                        row_d[r] = height + depth - row_h[r];
                    }
                }
                RowAlign::Bottom => {
                    if depth > row_d[r] {
                        row_h[r] -= depth - row_d[r];
                        row_d[r] = depth;
                    }
                    if height + depth > row_h[r] + row_d[r] {
                        row_h[r] = height + depth - row_d[r];
                    }
                }
                RowAlign::Center => {
                    if height + depth > row_h[r] + row_d[r] {
                        row_h[r] = (height + depth) / 2.0;
                        row_d[r] = (height + depth) / 2.0;
                    }
                }
                RowAlign::Baseline => {
                    row_h[r] = row_h[r].max(height);
                    row_d[r] = row_d[r].max(depth);
                }
            }
        }
        cell_extents.push(extents);
    }
    if equal_cols {
        let widest = col_w.iter().copied().fold(0.0f64, f64::max);
        col_w.fill(widest);
    }
    if equal_rows {
        let tallest = row_h
            .iter()
            .zip(&row_d)
            .map(|(height, depth)| height + depth)
            .fold(0.0f64, f64::max);
        for (height, depth) in row_h.iter_mut().zip(row_d.iter_mut()) {
            // MathJax's equalrows: H' = (E + H - D) / 2, D' = (E - H + D) / 2.
            let old_height = *height;
            let old_depth = *depth;
            *height = (tallest + old_height - old_depth) / 2.0;
            *depth = tallest - *height;
        }
    }

    // Column widths: the natural width, then an authored fixed width spreads
    // its leftover over the auto columns and widens the box.
    let gap_total: f64 = column_space.iter().sum::<f64>()
        + rule_thickness.iter().map(|(_, width)| width).sum::<f64>();
    let natural = col_w.iter().sum::<f64>()
        + gap_total
        + 2.0 * frame_line
        + frame_space[0]
        + frame_space[2]
        + 2.0 * lead_column_gap;
    let mut width_total = natural;
    if let Some(width) = table_style.width {
        let fixed = mathjax::length_em(&width, 0.0) * size;
        let available = fixed - gap_total - frame_space[0] - frame_space[2] - 2.0 * lead_column_gap;
        let used: f64 = col_w.iter().sum();
        if columns > 0 && available > used {
            let extra = (available - used) / columns as f64;
            for width in &mut col_w {
                *width += extra;
            }
        }
        width_total = natural.max(fixed + 2.0 * frame_line);
    }

    // Total height and the baseline: the table centres on the math axis.
    let rows_total: f64 = row_h
        .iter()
        .zip(&row_d)
        .map(|(height, depth)| height + depth)
        .sum();
    let total = 2.0 * (frame_line + frame_space[1])
        + rows_total
        + row_space.iter().sum::<f64>()
        + row_rule.iter().map(|(_, width)| width).sum::<f64>()
        + 2.0 * lead_row_gap;
    let height = (total / 2.0 + axis).min(total).max(0.0);

    // Column origins (each column's content box, across the table): the
    // frame and framespacing, then each column's width and the half-gaps
    // around the rule that sits between it and the next.
    let mut column_x = Vec::with_capacity(columns);
    let mut x = frame_line + lead_column_gap + frame_space[0];
    for column in 0..columns {
        column_x.push(x);
        if column + 1 < columns {
            let (_, line) = rule_thickness[column];
            x = add(
                x,
                col_w[column] + column_space[column] / 2.0 + line + column_space[column] / 2.0,
            )?;
        }
    }

    // Row and cell placement, top to bottom; glyphs record their final
    // in-table offsets.
    let mut glyphs = Vec::new();
    let mut items = Vec::new();
    if frame_line > 0.0 {
        items.push(StackItem::Kern(Kern::new(frame_line)?));
    }
    if lead_row_gap > 0.0 {
        items.push(StackItem::Kern(Kern::new(lead_row_gap)?));
    }
    if frame_space[1] > 0.0 {
        items.push(StackItem::Kern(Kern::new(frame_space[1])?));
    }
    let mut y = frame_line + lead_row_gap + frame_space[1];
    for (r, row) in rows.into_iter().enumerate() {
        let mut children = Vec::with_capacity(columns);
        let mut cells = row.into_iter();
        for column in 0..columns {
            let Some(Cell {
                mut node,
                column: cell_column,
                vertical: cell_vertical,
            }) = cells.next()
            else {
                continue;
            };
            let metrics = node.tree.metrics();
            let vertical = cell_vertical.unwrap_or_else(|| row_align(r));
            let align_x = match cell_column.unwrap_or_else(|| column_align(column)) {
                ColumnAlign::Left => 0.0,
                ColumnAlign::Right => subtract(col_w[column], metrics.width())?,
                ColumnAlign::Center => subtract(col_w[column], metrics.width())? / 2.0,
            };
            let (cell_h, cell_d) = cell_extents[r][column];
            // MathJax's getAlignY: the cell's baseline offset above the row
            // baseline from the row's and the cell's strutted extents; the
            // content keeps its own box, so its top sits at the row baseline
            // minus that offset and its own height.
            let baseline_up = match vertical {
                RowAlign::Top => subtract(row_h[r], cell_h)?,
                RowAlign::Bottom => subtract(cell_d, row_d[r])?,
                RowAlign::Center => {
                    subtract(subtract(row_h[r], cell_h)?, subtract(row_d[r], cell_d)?)? / 2.0
                }
                RowAlign::Baseline => 0.0,
            };
            let cell_x = add(column_x[column], align_x)?;
            let cell_y = subtract(add(y, row_h[r])?, add(baseline_up, metrics.height())?)?;
            let offset = Point::new(cell_x, cell_y)?;
            for glyph in &mut node.glyphs {
                glyph.origin = glyph.origin.translated(offset)?;
            }
            glyphs.extend(node.glyphs);
            children.push(PositionedBox::place(offset, node.tree));
        }
        let tree = BoxTree::composed(
            BoxKind::HBox,
            Metrics::new(width_total, row_h[r], row_d[r])?,
            children,
        )?;
        items.push(StackItem::Box(tree));
        y = add(y, add(row_h[r], row_d[r])?)?;
        if r + 1 < row_count {
            let (lines, line) = row_rule[r];
            if row_space[r] > 0.0 {
                items.push(StackItem::Kern(Kern::new(row_space[r] / 2.0)?));
            }
            if line > 0.0 {
                items.push(StackItem::Box(rule(width_total, line, 0.0, lines)?));
            }
            if row_space[r] > 0.0 {
                items.push(StackItem::Kern(Kern::new(row_space[r] / 2.0)?));
            }
            y = add(y, row_space[r] + line)?;
        }
    }
    if frame_space[1] > 0.0 {
        items.push(StackItem::Kern(Kern::new(frame_space[1])?));
    }
    if lead_row_gap > 0.0 {
        items.push(StackItem::Kern(Kern::new(lead_row_gap)?));
    }
    if frame_line > 0.0 {
        items.push(StackItem::Kern(Kern::new(frame_line)?));
    }
    let stacked = BoxTree::vbox(items, height)?;

    // Column rules and the frame overlay the stacked rows.
    let metrics = stacked.metrics();
    let mut overlay_children = vec![PositionedBox::place(Point::default(), stacked)];
    for (column, (lines, line)) in rule_thickness.iter().enumerate() {
        if *line > 0.0 {
            let centre = add(
                add(column_x[column], col_w[column])?,
                column_space[column] / 2.0,
            )?;
            overlay_children.push(PositionedBox::place(
                Point::new(subtract(centre, line / 2.0)?, 0.0)?,
                rule(*line, metrics.height(), metrics.depth(), *lines)?,
            ));
        }
    }
    if has_frame {
        let total_height = add(metrics.height(), metrics.depth())?;
        overlay_children.push(PositionedBox::place(
            Point::new(0.0, 0.0)?,
            rule(width_total, frame_line, 0.0, frame)?,
        ));
        overlay_children.push(PositionedBox::place(
            Point::new(0.0, subtract(total_height, frame_line)?)?,
            rule(width_total, frame_line, 0.0, frame)?,
        ));
        overlay_children.push(PositionedBox::place(
            Point::new(0.0, 0.0)?,
            rule(frame_line, metrics.height(), metrics.depth(), frame)?,
        ));
        overlay_children.push(PositionedBox::place(
            Point::new(subtract(width_total, frame_line)?, 0.0)?,
            rule(frame_line, metrics.height(), metrics.depth(), frame)?,
        ));
    }
    let tree = BoxTree::composed(BoxKind::HBox, metrics, overlay_children)?;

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
        symmetric: None,
        operator_token: false,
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
