use super::mathjax_fence::{self, FenceSpec};
use super::radical;
use super::{build, child_path, operator, Budget, LayoutError, Node, ResolvedStyle, TexClass};
use crate::font::math::{Direction, MathConstant};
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
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty,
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

/// A row whose children carry explicit line breaks lays out as a
/// top-to-bottom stack of ordinary rows (MathML 3 linebreaking; Core has
/// no automatic breaking, so only the explicit `newline` splits). The
/// break's operator content ends the current line or starts the next one
/// per its `linebreakstyle`; the stack baseline rides the last line. With a
/// line-breaking design (`line_width`), each explicit line that is wider
/// than the width breaks further at MathJax's break opportunities and the
/// lines take MathJax's line leading.
#[allow(clippy::too_many_arguments)]
pub(super) fn lined<'a>(
    formulas: &'a [Formula],
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
    line_width: Option<f64>,
    lookahead: Option<TexClass>,
    before: Option<TexClass>,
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
    let rows = lay_lines(lines, fonts, style, line_width, lookahead, before)?;
    let leading = if fonts.design().mathjax() {
        Some(if style.display || line_width.is_some() {
            crate::mathjax::LINE_LEADING
        } else {
            0.0
        })
    } else {
        None
    };
    Ok(Some(stacked(
        rows,
        style.font_size_px,
        leading,
        style.display,
    )?))
}

/// Lays each line of an explicit-break row as its own row, threading the
/// mathjax profile's TeX class across the breaks the way MathJax's
/// single `setTeXclass` walk over the whole row does: the first live atom of
/// a continuation line keeps the class its full-row position gave it (a
/// leading binary operator stays Bin after an operand) and takes no leading
/// space, and the previous line's trailing atom is adjusted by the class of
/// the atom that opens this line.
fn lay_lines<'a>(
    lines: Vec<Vec<Node<'a>>>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    line_width: Option<f64>,
    lookahead: Option<TexClass>,
    before: Option<TexClass>,
) -> Result<Vec<Node<'a>>, LayoutError> {
    if !fonts.design().mathjax() {
        let mut rows = Vec::with_capacity(lines.len());
        for line in lines {
            rows.push(row(line, fonts, style, None, false, None, None)?);
        }
        return Ok(rows);
    }
    let first_classes: Vec<Option<TexClass>> =
        lines.iter().map(|line| first_live_class(line)).collect();
    let count = lines.len();
    let mut rows = Vec::with_capacity(count);
    let mut continuation: Option<TexClass> = before;
    for (i, line) in lines.into_iter().enumerate() {
        let line_lookahead = if i + 1 < count {
            first_classes[i + 1]
        } else {
            lookahead
        };
        match line_width {
            Some(width) => {
                if let Some(parts) =
                    break_children_ctx(&line, fonts, style, width, continuation, line_lookahead)?
                {
                    rows.extend(parts);
                } else {
                    rows.push(row(
                        line,
                        fonts,
                        style,
                        line_lookahead,
                        false,
                        None,
                        continuation,
                    )?);
                }
            }
            None => rows.push(row(
                line,
                fonts,
                style,
                line_lookahead,
                false,
                None,
                continuation,
            )?),
        }
        if let Some(last) = rows.last() {
            continuation = Some(last.trailing_class.unwrap_or(last.tex_class));
        }
    }
    Ok(rows)
}

/// The raw TeX class MathJax's `setTeXclass` reads off a row's first live
/// node before any adjustment: an operator's dictionary class at the row's
/// leading position, otherwise the node's carried class.
fn first_live_class(nodes: &[Node<'_>]) -> Option<TexClass> {
    let live: Vec<&Node<'_>> = nodes.iter().filter(|node| !node.empty).collect();
    let total = live.len();
    let first = live.first()?;
    Some(match first.operator {
        Some(text) => {
            let class = operator::tex_class(text, operator::form(0, total));
            super::mathjax_tex::fence_class(class, first.fence, 0, total)
        }
        None => first.tex_class,
    })
}

/// Stacks finished line rows top-to-bottom into one VBox, the glyphs
/// following their line; the stack baseline rides the last line. With
/// `leading_em` zero the lines abut (the explicit line-break stack); with
/// MathJax's line-breaking leading the baseline distance between two lines
/// is `max(0.25 em, depth) + leading + max(0.75 em, next height)`, the
/// `computeLinebreakBBox` placement of MathJax 4.1.3's line boxes.
fn stacked<'a>(
    mut rows: Vec<Node<'a>>,
    size: f64,
    leading_em: Option<f64>,
    display: bool,
) -> Result<Node<'a>, LayoutError> {
    if leading_em.is_some() && display {
        let max_width = rows
            .iter()
            .map(|row| row.tree.metrics().width())
            .fold(0.0_f64, f64::max);
        for row in &mut rows {
            let width = row.tree.metrics().width();
            let dx = (max_width - width) / 2.0;
            if dx > 0.0 {
                let old_tree = std::mem::replace(
                    &mut row.tree,
                    BoxTree::space(crate::Metrics::new(0.0, 0.0, 0.0)?),
                );
                row.tree = BoxTree::hbox(vec![
                    StackItem::Kern(Kern::new(dx)?),
                    StackItem::Box(old_tree),
                ])?;
                for glyph in &mut row.glyphs {
                    glyph.origin = glyph.origin.translated(Point::new(dx, 0.0)?)?;
                }
            }
        }
    }
    let line_count = rows.len();
    let first_h = rows.first().map_or(0.0, |row| row.tree.metrics().height());
    let top_pad = if leading_em.is_some() {
        ((crate::mathjax::LINE_MIN_HEIGHT * size).max(first_h) - first_h).max(0.0)
    } else {
        0.0
    };
    let mut items = Vec::with_capacity(rows.len() * 2 + 2);
    let mut glyph_runs: Vec<Vec<super::PlacedGlyph>> = Vec::with_capacity(rows.len());
    let mut offsets = Vec::with_capacity(rows.len());
    let mut cursor = 0.0;
    // The previous line's baseline and depth, in stack coordinates.
    let mut previous: Option<(f64, f64)> = None;
    let mut last_depth = 0.0;
    for node in rows {
        let metrics = node.tree.metrics();
        let top = match previous {
            Some((baseline, depth)) if leading_em.is_some() => {
                let leading = leading_em.unwrap_or(0.0);
                let advance = add(
                    add(
                        (crate::mathjax::LINE_MIN_DEPTH * size).max(depth),
                        leading * size,
                    )?,
                    (crate::mathjax::LINE_MIN_HEIGHT * size).max(metrics.height()),
                )?;
                subtract(add(baseline, advance)?, metrics.height())?
            }
            None if leading_em.is_some() => top_pad,
            _ => cursor,
        };
        let gap = subtract(top, cursor)?;
        if gap > 0.0 {
            items.push(StackItem::Kern(Kern::new(gap)?));
        }
        offsets.push(top);
        cursor = add(top, metrics.total_height())?;
        previous = Some((add(top, metrics.height())?, metrics.depth()));
        last_depth = metrics.depth();
        items.push(StackItem::Box(node.tree));
        glyph_runs.push(node.glyphs);
    }
    let baseline = subtract(cursor, last_depth)?;
    if leading_em.is_some() && line_count > 0 {
        // MathJax pads each line box to the minimum strut height and depth
        // and computes the bbox's bottom edge with `lineLeading` between
        // every pair of lines, even when inline placement drops it.
        let padded_depth = (crate::mathjax::LINE_MIN_DEPTH * size).max(last_depth);
        let leading = leading_em.unwrap_or(0.0);
        let gap_per_pair = (crate::mathjax::LINE_LEADING - leading).max(0.0);
        let target_depth = padded_depth + (line_count - 1) as f64 * gap_per_pair * size;
        let extra = subtract(target_depth, last_depth)?;
        if extra > 0.0 {
            items.push(StackItem::Kern(Kern::new(extra)?));
        }
    }
    let tree = BoxTree::vbox(items, baseline)?;
    let mut glyphs = Vec::new();
    for (run, offset) in glyph_runs.into_iter().zip(offsets) {
        for mut glyph in run {
            glyph.origin = glyph.origin.translated(Point::new(0.0, offset)?)?;
            glyphs.push(glyph);
        }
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

/// The width-aware line-breaking path (rs#286, rs#362): lays a root row out
/// on one line and, when it is wider than `width`, breaks it at MathJax's
/// break opportunities into stacked line rows. When the row fits, the
/// result is the ordinary row — byte-identical to a render without a width.
pub(super) fn break_row<'a>(
    children: Vec<Node<'a>>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    lookahead: Option<TexClass>,
    fenced: bool,
    width: f64,
    before: Option<TexClass>,
) -> Result<Node<'a>, LayoutError> {
    let full = row(
        children.clone(),
        fonts,
        style,
        lookahead,
        fenced,
        before,
        before,
    )?;
    if full.tree.metrics().width() <= width {
        return Ok(full);
    }
    match break_children_ctx(&children, fonts, style, width, before, lookahead)? {
        Some(lines) => stacked(
            lines,
            style.font_size_px,
            Some(crate::mathjax::LINE_LEADING),
            style.display,
        ),
        None => Ok(full),
    }
}

/// MathJax 4.1.3's inline break opportunities in a built row: the indices
/// of the children that open a continuation line. Under its default
/// `linebreakstyle` (`before`) the break sits before a binary or
/// relational operator — or an ORD operator with explicit `lspace`/
/// `rspace` — never on a row's first live child. Only a row's own children
/// break: nested rows, fractions and scripts are not walked (MathJax's
/// `markInlineBreaks`).
fn break_points(children: &[Node<'_>]) -> Vec<usize> {
    let live: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, node)| !node.empty)
        .map(|(index, _)| index)
        .collect();
    let total = live.len();
    let mut points = Vec::new();
    for (position, &index) in live.iter().enumerate().skip(1) {
        let node = &children[index];
        let Some(text) = node.operator else {
            continue;
        };
        let class = operator::tex_class(text, operator::form(position, total));
        let breakable = matches!(class, TexClass::Bin | TexClass::Rel)
            || (class == TexClass::Ord
                && (node.left_space.is_some() || node.right_space.is_some()));
        if breakable && points.last() != Some(&index) {
            points.push(index);
        }
    }
    points
}

/// Breaks a built row's children into laid-out lines when the row is wider
/// than `width`. The children between consecutive break opportunities are
/// packed greedily: each line takes the longest run of segments that fits
/// the width, and a single segment wider than the width is a line of its
/// own (its content overflows). Returns `None` when the row fits or has no
/// break opportunity.
fn break_children_ctx<'a>(
    children: &[Node<'a>],
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    width: f64,
    mut continuation: Option<TexClass>,
    outer_lookahead: Option<TexClass>,
) -> Result<Option<Vec<Node<'a>>>, LayoutError> {
    let full = row(
        children.to_vec(),
        fonts,
        style,
        outer_lookahead,
        false,
        None,
        continuation,
    )?;
    if full.tree.metrics().width() <= width {
        return Ok(None);
    }
    let points = break_points(children);
    if points.is_empty() {
        return Ok(None);
    }
    let mut boundaries = Vec::with_capacity(points.len() + 2);
    boundaries.push(0);
    for point in points {
        if point > 0 && point < children.len() && boundaries.last() != Some(&point) {
            boundaries.push(point);
        }
    }
    if boundaries.last() != Some(&children.len()) {
        boundaries.push(children.len());
    }
    if boundaries.len() <= 2 {
        return Ok(None);
    }
    let mut lines = Vec::new();
    let mut current = 0;
    while current + 1 < boundaries.len() {
        // The largest end boundary whose row fits the width; the first
        // segment always closes a line, overflowing when it must.
        let mut chosen = None;
        for end in (current + 1..boundaries.len()).rev() {
            let candidate = children[boundaries[current]..boundaries[end]].to_vec();
            let next_class = if boundaries[end] < children.len() {
                first_live_class(&children[boundaries[end]..])
            } else {
                outer_lookahead
            };
            let laid = row(
                candidate,
                fonts,
                style,
                next_class,
                false,
                None,
                continuation,
            )?;
            if laid.tree.metrics().width() <= width || end == current + 1 {
                chosen = Some((end, laid));
                break;
            }
        }
        let Some((end, laid)) = chosen else {
            break;
        };
        continuation = Some(laid.trailing_class.unwrap_or(laid.tex_class));
        lines.push(laid);
        current = end;
    }
    Ok(Some(lines))
}

/// Clones one built node so it can ride its line.
fn share<'a>(operator: &Node<'a>) -> Result<Node<'a>, LayoutError> {
    Ok(operator.clone())
}

/// `lookahead` is the mathjax profile's TeX class of the next atom after
/// this row in its enclosing row: MathJax's `setTeXclass` returns a row's
/// trailing node to the parent, whose next operator adjusts it (rs#357).
pub(super) fn row<'a>(
    children: Vec<Node<'a>>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    lookahead: Option<TexClass>,
    fenced: bool,
    before: Option<TexClass>,
    continuation: Option<TexClass>,
) -> Result<Node<'a>, LayoutError> {
    let mathjax = fonts.design().mathjax();
    // MathJax's `markMrows`: a row of at least two children whose first
    // and last children are stretchy fence operators is an Inner atom
    // (`texClass` INNER, its children spaced from a cleared previous
    // class). The caller derives the test from the row's Formula (`rs#359`).
    let mathjax_inner = mathjax && fenced;
    // A mathjax `<mfenced>` row (`rs#393`): its two delimiters carry the
    // fence hint. MathJax's `MmlMfenced.setTeXclass` threads the enclosing
    // row's previous atom into the open delimiter and returns the close
    // delimiter node to the next sibling.
    let mfenced_row = mathjax_inner && {
        let mut live = children.iter().filter(|node| !node.empty);
        match (live.next(), live.next_back()) {
            (Some(first), Some(last)) => first.fence && last.fence,
            _ => false,
        }
    };
    // The row's fence children: the default profile reads the Core fence
    // spellings; under the mathjax profile a fence is the operator
    // dictionary's `fence` and `stretchy` flags for the child's positional
    // form, so an infix `|` (the dictionary's neutral Ord) is not a fence
    // and keeps its natural glyph and spacing (rs#359).
    let fences = row_fences(&children, mathjax);
    // Core 3.3.1.1: the fences (stretchy operators with block stretch axis)
    // re-lay at the other children's ink extents; with only fences present
    // the constraint is (0, 0).
    let mut ink_ascent = 0.0f64;
    let mut ink_descent = 0.0f64;
    for (index, node) in children.iter().enumerate() {
        if fences[index] && !node.stretchy_fixed {
            continue;
        }
        ink_ascent = ink_ascent.max(super::baseline::ink_ascent(&node.tree));
        ink_descent = ink_descent.max(super::baseline::ink_descent(&node.tree));
    }
    // The design's bracket behaviors: a symmetric extent stretches the
    // fence equally around the axis; center-on-axis shifts the row after
    // assembly.
    let symmetric_extent = fonts.design().bracket_extent_symmetric() == Some(true);
    // MathJax's Mrow.stretchChildren: every fence of a row with more than one
    // live child takes the box extents of its non-fence children (all
    // children when every live child is a fence).
    let mathjax_target = if mathjax {
        Some(mathjax_fence_target(&children, &fences))
    } else {
        None
    };
    let children = children
        .into_iter()
        .enumerate()
        .map(|(index, node)| {
            if let Some(target) = mathjax_target {
                if fences[index] {
                    return mathjax_fence_node(node, target, fonts, style);
                }
            }
            match node
                .operator
                .filter(|_| fences[index] && !mathjax && !node.stretchy_fixed)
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
    // A single-child row is still that child's operator atom (MathJax's
    // MmlMrow returns its child to the enclosing row): a bare integral token
    // keeps its identifier class through the wrapper (rs#357).
    let core_token = if core.is_some() {
        children
            .iter()
            .find(|node| !node.empty)
            .is_some_and(|node| node.operator_token)
    } else {
        false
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
    // The TeX-class sequence the mathjax profile spaces with (rs#359):
    // each live child's class from its atom (an operator from MathJax's
    // operator dictionary for its positional role, else the class the child
    // carries), then MathJax's `setTeXclass` adjustments: a Bin with no
    // left operand is Ord, a Bin after an operator name (autoOP) or before
    // a Rel/Close/Punct turns Ord. An `mo` with explicit lspace/rspace
    // returns null from `setTeXclass`: it breaks the class chain and takes
    // MathJax's MathML spacing in place of TeX spacing.
    let mut tex_classes: Vec<(TexClass, bool)> = vec![(TexClass::Ord, false); children.len()];
    let mut returned_class: Option<TexClass> = None;
    let mut explicit_space: Vec<bool> = vec![false; children.len()];
    let mut pseudoscript: Vec<bool> = vec![false; children.len()];
    if mathjax {
        for (i, node) in children.iter().enumerate() {
            // A pseudo-script operator (`*`, quotes, primes, script
            // figures) carries inherited zero lspace/rspace in MathJax: it
            // behaves as an operator with explicit spacing of zero.
            // A scripted base is exempt from MathJax's pseudo-script
            // inherited spacing (`checkPseudoScripts`' msubsup test): only
            // a bare token takes the zero spacing.
            pseudoscript[i] =
                node.operator_token && node.operator.is_some_and(operator::mathjax_pseudoscript);
            explicit_space[i] =
                node.left_space.is_some() || node.right_space.is_some() || pseudoscript[i];
        }
        let live: Vec<usize> = children
            .iter()
            .enumerate()
            .filter(|(_, node)| !node.empty)
            .map(|(i, _)| i)
            .collect();
        let total = live.len();
        for (pos, &i) in live.iter().enumerate() {
            let node = &children[i];
            let form = operator::form(pos, total);
            tex_classes[i] = match node.operator {
                Some(text) => {
                    let class = operator::tex_class(text, form);
                    (
                        super::mathjax_tex::fence_class(class, node.fence, pos, total),
                        false,
                    )
                }
                None => (node.tex_class, node.auto_op),
            };
        }
        let mut prev: Option<usize> = None;
        let mut carried_continuation = continuation;
        for (i, node) in children.iter().enumerate() {
            if node.empty {
                if explicit_space[i] {
                    // An empty `mo` with explicit spacing breaks the chain too.
                    prev = None;
                    carried_continuation = None;
                }
                continue;
            }
            if explicit_space[i] {
                // MmlMo.setTeXclass returns null for an operator with
                // explicit lspace/rspace: no adjustment applies and the next
                // atom sees no previous class.
                prev = None;
                carried_continuation = None;
                continue;
            }
            if tex_classes[i].0 == TexClass::None {
                // A MathJax `mspace` has texClass NONE and its `setTeXclass`
                // returns the previous node unchanged: no adjustment, and
                // the class chain passes over it (rs#393).
                continue;
            }
            let mut class = tex_classes[i].0;
            if let Some(p) = prev {
                if tex_classes[p].1 && matches!(class, TexClass::Bin | TexClass::Rel) {
                    tex_classes[p].0 = TexClass::Ord;
                }
            }
            let prev_class = match prev {
                Some(p) => Some(children[p].trailing_class.unwrap_or(tex_classes[p].0)),
                None => carried_continuation.take(),
            };
            if class == TexClass::Bin
                && matches!(
                    prev_class,
                    None | Some(TexClass::Bin)
                        | Some(TexClass::Op)
                        | Some(TexClass::Rel)
                        | Some(TexClass::Open)
                        | Some(TexClass::Punct)
                )
            {
                class = TexClass::Ord;
            } else if prev_class == Some(TexClass::Bin)
                && matches!(class, TexClass::Rel | TexClass::Close | TexClass::Punct)
            {
                if let Some(p) = prev {
                    tex_classes[p].0 = TexClass::Ord;
                }
            }
            tex_classes[i].0 = class;
            prev = Some(i);
            if node.trailing_break {
                // A nested row whose last atom has explicit spacing returns
                // null to the parent (MmlMo.setTeXclass): the next atom
                // sees no previous class.
                prev = None;
            }
        }
        // The atom after this row in the enclosing row adjusts the row's
        // trailing token the way MathJax's setTeXclass threads the last
        // node up the mrow chain (rs#357): an operator name (autoOP) before
        // a Bin or Rel becomes Ord, and a Bin before a Rel, Close or Punct
        // becomes Ord.
        let trailing_break = live.last().is_some_and(|&last| {
            children[last + 1..]
                .iter()
                .enumerate()
                .any(|(offset, node)| node.empty && explicit_space[last + 1 + offset])
                || children[last].trailing_break
        });
        if let (Some(next), Some(&last)) = (lookahead, live.last()) {
            if !explicit_space[last] && !trailing_break {
                let (class, auto_op) = tex_classes[last];
                let adjusted = (auto_op && matches!(next, TexClass::Bin | TexClass::Rel))
                    || (class == TexClass::Bin
                        && matches!(next, TexClass::Rel | TexClass::Close | TexClass::Punct));
                if adjusted {
                    tex_classes[last].0 = TexClass::Ord;
                }
            }
        }
        // A trailing Bin has no right operand to bind: Ord. MathJax's
        // adjustTeXclass converts the bare operator token that is its row's
        // last child; a scripted base keeps its class (the embellished walk
        // stops at the script wrapper).
        if let Some(&last) = live.last() {
            let node = &children[last];
            if lookahead.is_none()
                && tex_classes[last].0 == TexClass::Bin
                && node.operator_token
                && !explicit_space[last]
            {
                tex_classes[last].0 = TexClass::Ord;
            }
        }
        if mfenced_row {
            // MathJax's mfenced `setTeXclass` returns its close delimiter
            // node, whose class the following atom sees as its previous.
            returned_class = live.last().map(|&last| tex_classes[last].0);
        } else if mathjax && !mathjax_inner {
            // An ordinary `MmlMrow.setTeXclass` threads its last child's
            // returned node out to the enclosing row (updateTeXclass moves
            // the first child's class onto the row itself, which is what
            // the row's own incoming spacing reads). The next sibling
            // therefore sees the row's trailing atom class, not its
            // leading one.
            returned_class = live
                .last()
                .map(|&last| children[last].trailing_class.unwrap_or(tex_classes[last].0));
        }
    }
    let row_class = if mathjax_inner {
        TexClass::Inner
    } else {
        children
            .iter()
            .enumerate()
            .find(|(_, node)| !node.empty)
            .map_or(TexClass::Ord, |(i, _)| tex_classes[i].0)
    };
    let mut previous_italic = 0.0;
    let mut index = 0;
    let mut prev_live_class: Option<TexClass> = if mfenced_row { before } else { None };
    let mut prev_embellished_r = 0.0f64;
    let spacing = fonts.design().spacing();
    let children_len = children.len();
    // Whether the row's last atom returns null to its parent: an operator
    // with explicit spacing (or an empty one) returns null from
    // MmlMo.setTeXclass, breaking the enclosing row's class chain (rs#359).
    let returns_null = if mathjax {
        let mut null = false;
        for (i, child) in children.iter().enumerate() {
            if child.empty {
                if explicit_space[i] {
                    null = true;
                }
                continue;
            }
            null = explicit_space[i] || child.trailing_break;
        }
        null
    } else {
        false
    };
    let mut parts = Vec::new();
    for (i, node) in children.into_iter().enumerate() {
        let (lead, trail) = if mathjax {
            if explicit_space[i] {
                // MathJax's `getMathMLSpacing`: an operator with explicit
                // lspace/rspace takes the authored spacing and no TeX
                // spacing; the side the author did not set takes MathJax's
                // MathML default, and a row of a single child takes neither.
                if children_len > 1 {
                    let size = node.operator_font_size_px.unwrap_or(style.font_size_px);
                    let script = style.script_level > 0;
                    let (fallback_l, fallback_r) = if pseudoscript[i] {
                        // The inherited lspace/rspace of zero replace the
                        // dictionary's fallback.
                        (0.0, 0.0)
                    } else {
                        match node.operator {
                            Some(text) => {
                                let def = operator::resolved(text, operator::form(index, count));
                                (
                                    mathjax_ml_space(script, def.no_dict_def, def.lspace),
                                    mathjax_ml_space(script, def.no_dict_def, def.rspace),
                                )
                            }
                            None => (
                                mathjax_ml_space(script, true, 0),
                                mathjax_ml_space(script, true, 0),
                            ),
                        }
                    };
                    let lead = node.left_space.map_or(fallback_l * size, |px| px.max(0.0));
                    let trail = node.right_space.map_or(fallback_r * size, |px| px.max(0.0));
                    // MathJax subtracts an embellished previous sibling's
                    // right space from the left space (no double space).
                    let lead = if i > 0 {
                        (lead - prev_embellished_r).max(0.0)
                    } else {
                        lead
                    };
                    (lead, trail)
                } else {
                    (0.0, 0.0)
                }
            } else {
                let lead = if node.empty {
                    0.0
                } else {
                    // TeX's row spacing is the spacing before this atom:
                    // the thin/medium/thick mu of the TeXBook table, zero in
                    // a script style for the positive entries.
                    let mut space = prev_live_class
                        .map(|prev| tex_space(prev, tex_classes[i].0))
                        .unwrap_or(0);
                    if style.script_level > 0 && space >= 0 {
                        space = 0;
                    }
                    let units = match space.abs() {
                        1 => 3.0,
                        2 => 4.0,
                        3 => 5.0,
                        _ => 0.0,
                    };
                    style.font_size_px * units / 18.0
                };
                (lead, 0.0)
            }
        } else if core.is_none() {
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
        // MathJax gives every token its own italic correction inside its
        // width (rs#294); the default layout only adds it before a node
        // without one.
        let correction = if !node.empty && (mathjax || node.italic == 0.0) {
            previous_italic
        } else {
            0.0
        };
        if !node.empty {
            previous_italic = node.italic;
            index += 1;
            if mathjax {
                prev_live_class = if explicit_space[i] || node.trailing_break {
                    None
                } else if tex_classes[i].0 == TexClass::None {
                    // A `mspace` leaves the previous atom's class standing.
                    prev_live_class
                } else {
                    Some(node.trailing_class.unwrap_or(tex_classes[i].0))
                };
            }
        } else if mathjax && explicit_space[i] {
            prev_live_class = None;
        }
        if mathjax {
            // Only an `mo` carries explicit spacing attributes (and an `mo`
            // is MathJax's embellished node): its right space is the one a
            // following operator's left space subtracts.
            prev_embellished_r = if explicit_space[i] && !node.empty {
                trail
            } else {
                0.0
            };
        }
        parts.push((node, correction + lead, trail));
    }
    let mut node = stack(parts)?;
    node.operator = core;
    node.operator_token = core_token;
    node.trailing_break = returns_null;
    node.operator_font_size_px = core_style;
    node.right_space = core_space;
    if mathjax && core.is_some() {
        // A single-child row wraps an embellished operator: MathJax's
        // `getMathMLSpacing` leaves the spacing to the wrapper, whose
        // parent row is the one with siblings to space against, so the
        // authored left space rides the wrapper beside the right space.
        node.left_space = core_lead;
    }
    node.italic = previous_italic;
    node.tex_class = row_class;
    node.trailing_class = returned_class;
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
        tex_class: node.tex_class,
        auto_op: node.auto_op,
        italic: node.italic,
        empty: node.empty,
        right_space: node.right_space,
        left_space: node.left_space,
        stretchy_fixed: node.stretchy_fixed,
        movable_limits: node.movable_limits,
        max_size_percent: node.max_size_percent,
        min_size_em: node.min_size_em,
        symmetric: node.symmetric,
        operator_token: node.operator_token,
        trailing_break: node.trailing_break,
        fence: node.fence,
        trailing_class: node.trailing_class,
    })
}

/// MathJax's Mrow.stretchChildren target: the box extents of the row's
/// non-fence children (every child when all live children are stretchy
/// fences and there are more than one), in CSS pixels; a row with one live
/// child stretches its fence to nothing, so the fence takes its natural
/// variant centred on the axis.
fn mathjax_fence_target(children: &[Node<'_>], fences: &[bool]) -> (f64, f64) {
    let stretchy = |index: usize| fences[index] && !children[index].stretchy_fixed;
    let live = children.iter().filter(|node| !node.empty).count();
    let stretchy_live = children
        .iter()
        .enumerate()
        .filter(|(index, node)| !node.empty && stretchy(*index))
        .count();
    if live <= 1 || stretchy_live == 0 {
        return (0.0, 0.0);
    }
    let all = stretchy_live == live;
    let mut height = 0.0f64;
    let mut depth = 0.0f64;
    for (index, node) in children.iter().enumerate() {
        if node.empty || (!all && stretchy(index)) {
            continue;
        }
        height = height.max(node.tree.metrics().height());
        depth = depth.max(node.tree.metrics().depth());
    }
    (height, depth)
}

/// Which children of a row are fences for the row's stretch and axis
/// centring: the Core fence spellings in the default profile, and in the
/// mathjax profile the operator dictionary's `fence` + `stretchy` flags for
/// each live child's positional form (rs#359).
fn row_fences(children: &[Node<'_>], mathjax: bool) -> Vec<bool> {
    if !mathjax {
        return children
            .iter()
            .map(|node| node.operator.is_some_and(operator::is_fence))
            .collect();
    }
    let total = children.iter().filter(|node| !node.empty).count();
    let mut position = 0usize;
    children
        .iter()
        .map(|node| {
            if node.empty {
                return false;
            }
            let form = operator::form(position, total);
            position += 1;
            node.operator.is_some_and(|text| {
                !operator::is_symbol_text(text) && operator::mathjax_fence_stretchy(text, form)
            })
        })
        .collect()
}

/// One fence child under the mathjax profile: a stretchy fence takes
/// MathJax's variant or assembly (rs#298); a `stretchy="false"` fence keeps
/// its token, centred on the axis when symmetric (the dictionary default).
fn mathjax_fence_node<'a>(
    node: Node<'a>,
    target: (f64, f64),
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    let Some(text) = node.operator else {
        return Ok(node);
    };
    let size = node.operator_font_size_px.unwrap_or(style.font_size_px);
    let symmetric = node.symmetric.unwrap_or(true);
    if node.stretchy_fixed {
        return center_on_axis_fence(node, symmetric, fonts, size);
    }
    let ch = text.chars().next().unwrap_or('(');
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, size)?;
    let color = node.glyphs.first().and_then(|glyph| glyph.color);
    let node_name = node.glyphs.first().and_then(|glyph| glyph.node.clone());
    let spec = FenceSpec {
        character: ch,
        font_size_px: size,
        axis_px: axis,
        content_h: target.0,
        content_d: target.1,
        symmetric,
        // A percentage maxsize resolves to its share of one em.
        max_size_em: node.max_size_percent,
        min_size_em: node.min_size_em,
        color,
        node: node_name.as_deref(),
    };
    let Some(stretched) = mathjax_fence::stretch(&spec, fonts)? else {
        return center_on_axis_fence(node, symmetric, fonts, size);
    };
    let mut out = Node {
        tree: stretched.tree,
        glyphs: stretched.glyphs,
        operator: Some(text),
        operator_font_size_px: Some(size),
        tex_class: TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty: false,
        // The authored spacing attributes survive the stretch: MathJax's
        // getMathMLSpacing reads them off the stretched operator.
        right_space: node.right_space,
        left_space: node.left_space,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: node.max_size_percent,
        min_size_em: node.min_size_em,
        symmetric: node.symmetric,
        operator_token: false,
        trailing_break: false,
        fence: node.fence,
        trailing_class: None,
    };
    // Invisible embellished operators still stretch and space, but re-layout
    // must not restore their painted output.
    if node.tree.ink_bounds().is_none() && node.glyphs.is_empty() {
        out.tree = BoxTree::space(out.tree.metrics());
        out.glyphs.clear();
    }
    Ok(out)
}

/// MathJax's symmetric mo centring for a fence that is not stretched: the
/// glyph's box centres on the math axis while the glyph keeps its own ascent
/// from the box top (`computeBBox`'s centre offset; a `stretchy="false"`
/// paren renders `translate(0, -0.02 em)` in the canon).
fn center_on_axis_fence<'a>(
    node: Node<'a>,
    symmetric: bool,
    fonts: &mut FontProvider,
    size: f64,
) -> Result<Node<'a>, LayoutError> {
    if !symmetric || node.tree.ink_bounds().is_none() && node.glyphs.is_empty() {
        return Ok(node);
    }
    let metrics = node.tree.metrics();
    let total = metrics.total_height();
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, size)?;
    let depth = (total / 2.0 - axis).max(0.0);
    let height = subtract(total, depth)?;
    if height == metrics.height() && depth == metrics.depth() {
        return Ok(node);
    }
    let tree = BoxTree::composed(
        crate::BoxKind::HBox,
        Metrics::new(metrics.width(), height, depth)?,
        vec![crate::PositionedBox::place(
            Point::new(0.0, 0.0)?,
            node.tree,
        )],
    )?;
    Ok(Node { tree, ..node })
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

pub(super) fn finish(
    node: Node<'_>,
    style: ResolvedStyle,
    spacing: crate::design::Spacing,
    mathjax: bool,
) -> Result<Node<'_>, LayoutError> {
    let (lead, trail) = if mathjax {
        // TeX spacing at the root has no previous atom: none.
        (0.0, 0.0)
    } else {
        node.operator.map_or((0.0, 0.0), |text| {
            operator::space(
                text,
                operator::form(0, 1),
                node.operator_font_size_px.unwrap_or(style.font_size_px),
                spacing,
                node.right_space,
            )
        })
    };
    let trailing = node.italic;
    stack(vec![(node, lead, trail + trailing)])
}

/// MathJax's `Zr` (MmlMo's MathML-spacing default): the spacing on the side
/// of an operator with explicit lspace/rspace that the author did not set.
/// An operator the dictionary lacks takes thick space (thin in a script
/// style); otherwise its dictionary space, which a script style caps at
/// thin (and zero below).
fn mathjax_ml_space(script: bool, no_dict_def: bool, units: u8) -> f64 {
    const THIN: f64 = 2.0 / 18.0;
    if no_dict_def {
        if script {
            THIN
        } else {
            5.0 / 18.0
        }
    } else if script {
        if units < 2 {
            0.0
        } else {
            THIN
        }
    } else {
        f64::from(units) / 18.0
    }
}

/// The TeX spacing table (TeXBook chapter 18): rows by the previous atom's
/// class, columns by the next atom's. A value is the spacing before the next
/// atom in eighteenths of an em: 0 none, 1 thin (3 mu), 2 medium (4 mu),
/// 3 thick (5 mu); a negative entry also applies inside a script style.
fn tex_space(prev: TexClass, next: TexClass) -> i8 {
    let row: [i8; 8] = match prev {
        TexClass::Ord => [0, -1, 2, 3, 0, 0, 0, 1],
        TexClass::Op => [-1, -1, 0, 3, 0, 0, 0, 1],
        TexClass::Bin => [2, 2, 0, 0, 2, 0, 0, 2],
        TexClass::Rel => [3, 3, 0, 0, 3, 0, 0, 3],
        TexClass::Open => [0, 0, 0, 0, 0, 0, 0, 0],
        TexClass::Close => [0, -1, 2, 3, 0, 0, 0, 1],
        TexClass::Punct => [1, 1, 0, 1, 1, 1, 1, 1],
        TexClass::Inner => [1, -1, 2, 3, 1, 0, 1, 1],
        TexClass::None => return 0,
    };
    let column = match next {
        TexClass::Ord => 0,
        TexClass::Op => 1,
        TexClass::Bin => 2,
        TexClass::Rel => 3,
        TexClass::Open => 4,
        TexClass::Close => 5,
        TexClass::Punct => 6,
        TexClass::Inner => 7,
        TexClass::None => return 0,
    };
    row[column]
}
