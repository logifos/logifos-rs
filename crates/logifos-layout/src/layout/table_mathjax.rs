//! MathJax 4's table geometry for the `mathjax` profile (rs#299), ported
//! from the mtable/mtr/mtd layout wrappers: no cell padding, a 0.75/0.25 em
//! strut on every cell, rowspacing 1ex (0.431 em), columnspacing 0.8em,
//! 0.07 em rules that consume their gap slot, framespacing inside a frame
//! and the table centred on the math axis. Authored spacing, alignment,
//! line, frame, width, columnwidth, equal-row/column and align attributes
//! (and the design's matrix overrides) still win; an absent attribute takes
//! MathJax's default (rs#358).

use super::table::Cell;
use super::{LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::geometry::{add, subtract};
use crate::mathjax;
use crate::{BoxKind, BoxTree, GeometryError, Kern, Metrics, Point, PositionedBox, StackItem};
use logifos_model::{
    ColumnAlign, ColumnWidth, IndentAlign, LabelSide, Length, LengthUnit, RowAlign, TableLines,
    TableStyle, TableVerticalAlign,
};

pub(super) fn table<'a>(
    rows: Vec<Vec<Cell<'a>>>,
    mut labels: Vec<Option<Node<'a>>>,
    table_style: &TableStyle,
    fonts: &mut FontProvider,
    layout_style: ResolvedStyle,
    math_display: bool,
) -> Result<Node<'a>, LayoutError> {
    let size = layout_style.font_size_px;
    // The call's root size: MathJax's absolute CSS lengths (px, in, cm, mm)
    // resolve against the root em even inside a script-scaled table (rs#360).
    let root = layout_style.base_font_size_px;
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, size)?;
    let has_labels = labels.iter().any(Option::is_some);
    let label_side = table_style.side.unwrap_or(LabelSide::Right);
    let min_label_spacing = table_style
        .min_label_spacing
        .as_ref()
        .map_or(mathjax::MINLABELSPACING * size, |length| {
            mathjax::length_px(length, size, root, 1.0)
        });
    let (
        design_equal_rows,
        design_equal_cols,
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
    // An authored equalrows/equalcolumns wins over the design's matrix flag.
    let equal_rows = table_style.equal_rows.unwrap_or(design_equal_rows);
    let equal_cols = table_style.equal_columns.unwrap_or(design_equal_cols);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let row_count = rows.len();

    // Spacing: the authored list repeats its last entry; an absent list takes
    // the design's matrix gap, then MathJax's default (in em).
    let gap = |list: &[Length], index: usize, design: Option<f64>, default: f64| -> f64 {
        list.get(index).or_else(|| list.last()).map_or_else(
            || design.unwrap_or(default) * size,
            |length| mathjax::length_px(length, size, root, 1.0),
        )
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

    // Frame: MathJax pads inside the frame by framespacing (default 0.4 em
    // each side, 0.5 ex above and below) only when a frame is drawn; an
    // authored list supplies the horizontal and then the vertical share.
    let frame = table_style.frame;
    let has_frame = frame != TableLines::None;
    let frame_line = if has_frame {
        mathjax::TABLE_RULE * size
    } else {
        0.0
    };
    let frame_space = if !has_frame {
        [0.0; 3]
    } else if table_style.frame_spacing.is_empty() {
        [
            mathjax::FRAMESPACING_X * size,
            mathjax::FRAMESPACING_Y * size,
            mathjax::FRAMESPACING_X * size,
        ]
    } else {
        let horizontal = mathjax::length_px(&table_style.frame_spacing[0], size, root, 1.0);
        // A one-length list leaves the vertical share undefined in MathJax
        // (its convertLengths yields no second entry), so it adds nothing.
        let vertical = table_style
            .frame_spacing
            .get(1)
            .map_or(0.0, |length| mathjax::length_px(length, size, root, 1.0));
        [horizontal, vertical, horizontal]
    };
    let lead_row_gap = if outside_rows { row_gap(0) / 2.0 } else { 0.0 };
    let lead_column_gap = if outside_cols {
        column_gap(0) / 2.0
    } else {
        0.0
    };

    // Grid pass: every cell reaches the 0.75/0.25 em strut; the row extent
    // follows the row's alignment (adjustHD), the column width the widest
    // cell. A labelled row's label cell has no column but sets the widest
    // label and participates in its row's extent (MathJax's getTableData).
    let strut_h = mathjax::STRUT_H * size;
    let strut_d = mathjax::STRUT_D * size;
    let mut row_h = vec![0.0f64; row_count];
    let mut row_d = vec![0.0f64; row_count];
    let mut col_w = vec![0.0f64; columns];
    let mut label_width = 0.0f64;
    let mut cell_extents = Vec::with_capacity(row_count);
    for (r, row) in rows.iter().enumerate() {
        let mut extents = vec![(0.0f64, 0.0f64); columns];
        for (c, cell) in row.iter().enumerate() {
            let metrics = cell.node.tree.metrics();
            // MathJax's cell wrapper takes its child's outer bbox width,
            // which carries the trailing token's italic correction
            // (rs#393): a column of italic `U` is 0.731 em + 0.071 em wide.
            let width = metrics.width() + cell.node.italic;
            let height = metrics.height().max(strut_h);
            let depth = metrics.depth().max(strut_d);
            extents[c] = (height, depth);
            col_w[c] = col_w[c].max(width);
            adjust_hd(
                cell.vertical.unwrap_or_else(|| row_align(r)),
                height,
                depth,
                &mut row_h[r],
                &mut row_d[r],
            );
        }
        if let Some(label) = labels.get(r).and_then(Option::as_ref) {
            let metrics = label.tree.metrics();
            label_width = label_width.max(metrics.width() + label.italic);
            let height = metrics.height().max(strut_h);
            let depth = metrics.depth().max(strut_d);
            adjust_hd(row_align(r), height, depth, &mut row_h[r], &mut row_d[r]);
        }
        cell_extents.push(extents);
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

    // Column widths (MathJax's getColumnWidths / getComputedWidths): the
    // natural widest-cell widths, the authored columnwidth list (repeat-last;
    // an absent list is all auto) and a fixed or percentage table width,
    // whose leftover spreads over the fit columns (or the auto columns when
    // no fit column exists). A percentage width resolves against MathJax's
    // initial container width (80 ex at the STIX x-height).
    let gap_total: f64 = column_space.iter().sum::<f64>()
        + rule_thickness.iter().map(|(_, width)| width).sum::<f64>();
    let width_attr = table_style.width;
    let column_width = |index: usize| -> ColumnWidth {
        table_style
            .column_width
            .get(index)
            .or_else(|| table_style.column_width.last())
            .copied()
            .unwrap_or(ColumnWidth::Auto)
    };
    let mut computed = col_w.clone();
    if equal_cols {
        let each = match width_attr {
            None => col_w.iter().copied().fold(0.0f64, f64::max),
            Some(width) => {
                let available = mathjax::length_px(&width, size, root, mathjax::CONTAINER_WIDTH)
                    - gap_total
                    - frame_space[0]
                    - frame_space[2]
                    - 2.0 * lead_column_gap;
                available.max(0.0) / columns.max(1) as f64
            }
        };
        computed.fill(each);
    } else if let Some(width) = width_attr {
        let o = mathjax::length_px(&width, size, root, mathjax::CONTAINER_WIDTH)
            - gap_total
            - frame_space[0]
            - frame_space[2]
            - 2.0 * lead_column_gap;
        let o_em = o / size;
        let fits = (0..columns)
            .filter(|&column| column_width(column) == ColumnWidth::Fit)
            .count();
        let autos = (0..columns)
            .filter(|&column| column_width(column) == ColumnWidth::Auto)
            .count();
        let sharing = if fits > 0 { fits } else { autos };
        let mut leftover = o;
        for (column, &natural) in col_w.iter().enumerate() {
            leftover -= match column_width(column) {
                ColumnWidth::Fit | ColumnWidth::Auto => natural,
                ColumnWidth::Length(length) => mathjax::length_px(&length, size, root, o_em),
            };
        }
        let extra = if sharing > 0 && leftover > 0.0 {
            leftover / sharing as f64
        } else {
            0.0
        };
        for (column, (computed, &natural)) in computed.iter_mut().zip(&col_w).enumerate() {
            *computed = match column_width(column) {
                ColumnWidth::Fit => natural + extra,
                ColumnWidth::Auto => natural + if fits == 0 { extra } else { 0.0 },
                ColumnWidth::Length(length) => mathjax::length_px(&length, size, root, o_em),
            };
        }
    } else {
        for (column, width) in computed.iter_mut().enumerate() {
            if let ColumnWidth::Length(length) = column_width(column) {
                if length.unit != LengthUnit::Percent {
                    *width = mathjax::length_px(&length, size, root, 0.0);
                }
            }
        }
    }
    let natural = computed.iter().sum::<f64>()
        + gap_total
        + 2.0 * frame_line
        + frame_space[0]
        + frame_space[2]
        + 2.0 * lead_column_gap;
    let width_total = match width_attr {
        Some(width) => natural.max(
            mathjax::length_px(&width, size, root, mathjax::CONTAINER_WIDTH) + 2.0 * frame_line,
        ),
        None => natural,
    };

    // Labels (MathJax's getBBoxLR, getPadAlignShift and topTable): the label
    // margin is the widest label plus minlabelspacing. A centered display
    // (the default alignment) pays the margin on both sides; every other
    // alignment, and inline math, pays it on the label's side only. The
    // display indent shift moves the grid inside that canvas; the viewport
    // clips whatever falls outside.
    let label_margin = if has_labels {
        label_width + min_label_spacing
    } else {
        0.0
    };
    let alignment = if math_display {
        match table_style.indent_align.unwrap_or(IndentAlign::Auto) {
            IndentAlign::Left => IndentAlign::Left,
            IndentAlign::Right => IndentAlign::Right,
            IndentAlign::Auto | IndentAlign::Center | IndentAlign::Id => IndentAlign::Center,
        }
    } else {
        IndentAlign::Left
    };
    let centered = alignment == IndentAlign::Center;
    let (left_margin, right_margin) = if !has_labels {
        (0.0, 0.0)
    } else if centered {
        (label_margin, label_margin)
    } else if label_side == LabelSide::Left {
        (label_margin, 0.0)
    } else {
        (0.0, label_margin)
    };
    let shift = if math_display && has_labels {
        table_style
            .indent_shift
            .as_ref()
            .map_or(0.0, |length| mathjax::length_px(length, size, root, 1.0))
    } else {
        0.0
    };
    let mut indent = shift;
    if math_display && has_labels {
        match (alignment, label_side) {
            (IndentAlign::Left, LabelSide::Left) => {
                indent = label_margin.max(shift) - label_margin;
            }
            (IndentAlign::Right, LabelSide::Right) => {
                indent = (-label_margin).min(shift) + label_margin;
            }
            _ => {}
        }
    }
    let grid_offset = if has_labels {
        indent + left_margin
    } else {
        0.0
    };
    let canvas_width = add(add(width_total, left_margin)?, right_margin)?;

    // Total height and the baseline (MathJax's computeBBox + getBBoxHD):
    // the default align "axis" centres the table on the math axis;
    // top/bottom/center/baseline anchor the table itself, and an explicit
    // row number anchors the named edge of that row (1-based, a negative
    // number counting from the last row; an out-of-range row falls back to
    // the name alone).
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
    let align = table_style.align.unwrap_or_default();
    let anchor_row = align.row.and_then(|row| {
        let index = if row < 0 {
            row + row_count as i32 + 1
        } else {
            row
        };
        (1..=row_count as i32)
            .contains(&index)
            .then(|| (index - 1) as usize)
    });
    let row_half = |index: usize| -> f64 {
        if index == 0 || index == row_count {
            frame_space[1]
        } else {
            row_space[index - 1] / 2.0
        }
    };
    let height = match anchor_row {
        None => match align.vertical {
            TableVerticalAlign::Top => 0.0,
            TableVerticalAlign::Bottom => total,
            TableVerticalAlign::Center | TableVerticalAlign::Baseline => total / 2.0,
            TableVerticalAlign::Axis => (total / 2.0 + axis).min(total).max(0.0),
        },
        Some(row) => {
            let mut anchor = frame_line + lead_row_gap;
            for k in 0..row {
                anchor += row_half(k) + row_h[k] + row_d[k] + row_half(k + 1) + row_rule[k].1;
            }
            anchor += match align.vertical {
                TableVerticalAlign::Top => 0.0,
                TableVerticalAlign::Center => row_half(row) + (row_h[row] + row_d[row]) / 2.0,
                TableVerticalAlign::Bottom => {
                    row_half(row) + row_h[row] + row_d[row] + row_half(row + 1)
                }
                TableVerticalAlign::Baseline => row_half(row) + row_h[row],
                TableVerticalAlign::Axis => row_half(row) + row_h[row] - axis,
            };
            anchor.clamp(0.0, total)
        }
    };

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
                computed[column] + column_space[column] / 2.0 + line + column_space[column] / 2.0,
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
    let mut label_boxes: Vec<(Point, BoxTree)> = Vec::new();
    let mut label_glyphs: Vec<PlacedGlyph> = Vec::new();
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
            let cell_width = metrics.width() + node.italic;
            let align_x = match cell_column.unwrap_or_else(|| column_align(column)) {
                ColumnAlign::Left => 0.0,
                ColumnAlign::Right => subtract(computed[column], cell_width)?,
                ColumnAlign::Center => subtract(computed[column], cell_width)? / 2.0,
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
            // The row box sits at `y` in the stack, so the cell's box is
            // offset from the row's top-left; its glyphs stay table-local
            // (the glyph layer carries absolute in-table origins).
            let row_local = Point::new(cell_x, subtract(cell_y, y)?)?;
            children.push(PositionedBox::place(row_local, node.tree));
        }
        if let Some(mut node) = labels.get_mut(r).and_then(Option::take) {
            // The label sits outside the grid on its side, its baseline on
            // the row's baseline (MathJax's spaceLabels).
            let metrics = node.tree.metrics();
            let label_baseline = add(y, row_h[r])?;
            let label_top = subtract(label_baseline, metrics.height())?;
            let x = match label_side {
                LabelSide::Left => 0.0,
                LabelSide::Right => canvas_width - (metrics.width() + node.italic),
            };
            let offset = Point::new(x, label_top)?;
            for glyph in &mut node.glyphs {
                glyph.origin = glyph.origin.translated(offset)?;
            }
            label_glyphs.extend(node.glyphs);
            label_boxes.push((offset, node.tree));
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
            // MathJax's handleColumnLines: the rule's left edge is the
            // accumulated spacing and column widths; the box spans that edge
            // to the next (makeVLine centres its stroke at t + line/2).
            let left = add(
                add(column_x[column], computed[column])?,
                column_space[column] / 2.0,
            )?;
            overlay_children.push(PositionedBox::place(
                Point::new(left, 0.0)?,
                rule(*line, metrics.height(), metrics.depth(), *lines)?,
            ));
        }
    }
    if has_frame {
        if frame == TableLines::Dashed {
            // MathJax's makeFrame draws one closed stroked rect so the
            // dash pattern flows around the perimeter from the top-left.
            overlay_children.push(PositionedBox::place(
                Point::new(0.0, 0.0)?,
                BoxTree::dashed_frame(width_total, metrics.height(), metrics.depth(), frame_line)?,
            ));
        } else {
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
    }
    let grid_tree = BoxTree::composed(BoxKind::HBox, metrics, overlay_children)?;
    // A labelled table's canvas carries the label margin beside the grid
    // (and both sides for a display-block math): the grid and its glyphs
    // shift to their margin, the labels sit at their side.
    let (tree, glyphs) = if has_labels {
        for glyph in &mut glyphs {
            glyph.origin = glyph.origin.translated(Point::new(grid_offset, 0.0)?)?;
        }
        glyphs.extend(label_glyphs);
        let mut children = vec![PositionedBox::place(
            Point::new(grid_offset, 0.0)?,
            grid_tree,
        )];
        for (offset, label_tree) in label_boxes {
            children.push(PositionedBox::place(offset, label_tree));
        }
        let wrapper = Metrics::new(canvas_width, height, subtract(total, height)?)?;
        (BoxTree::composed(BoxKind::HBox, wrapper, children)?, glyphs)
    } else {
        (grid_tree, glyphs)
    };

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

/// MathJax's `adjustHD`: folds one cell's strutted height and depth into a
/// row's extents under the row alignment.
fn adjust_hd(vertical: RowAlign, height: f64, depth: f64, row_h: &mut f64, row_d: &mut f64) {
    match vertical {
        RowAlign::Top => {
            if height > *row_h {
                *row_d -= height - *row_h;
                *row_h = height;
            }
            if height + depth > *row_h + *row_d {
                *row_d = height + depth - *row_h;
            }
        }
        RowAlign::Bottom => {
            if depth > *row_d {
                *row_h -= depth - *row_d;
                *row_d = depth;
            }
            if height + depth > *row_h + *row_d {
                *row_h = height + depth - *row_d;
            }
        }
        RowAlign::Center => {
            if height + depth > *row_h + *row_d {
                *row_h = (height + depth) / 2.0;
                *row_d = (height + depth) / 2.0;
            }
        }
        RowAlign::Baseline => {
            *row_h = row_h.max(height);
            *row_d = row_d.max(depth);
        }
    }
}

/// One table rule: a filled rule, or a dashed stroke along its long axis
/// when the table's line style says so.
fn rule(width: f64, height: f64, depth: f64, lines: TableLines) -> Result<BoxTree, GeometryError> {
    match lines {
        TableLines::Dashed => BoxTree::dashed_rule(width, height, depth),
        TableLines::None | TableLines::Solid => BoxTree::rule(width, height, depth),
    }
}
