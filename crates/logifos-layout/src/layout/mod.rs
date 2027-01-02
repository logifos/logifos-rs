//! Formula tokens and baseline-aligned rows with explicit per-call options.

mod baseline;
mod error;
mod fraction;
mod limits;
mod longdiv;
mod mathjax_accent;
mod mathjax_fence;
mod mathjax_menclose;
mod mathjax_merror;
mod mathjax_mpadded;
mod mathjax_tex;
mod menclose;
mod operator;
mod radical;
mod rows;
mod scripts;
mod stack;
mod style;
mod table;
mod table_mathjax;
mod token;
mod variant;

pub use error::LayoutError;
pub use logifos_model::MathColor;
pub use style::{LayoutOptions, ResolvedStyle};

use crate::font::{FontProvider, ResolvedGlyph};
use crate::{BoxTree, Kern, Metrics, Point, StackItem};
use logifos_model::{Formula, LengthUnit, PaddedExtent, PaddedUnit, MAX_DEPTH, MAX_NODES};

/// One selected glyph, in input order, with its pen on the result's baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedGlyph {
    pub character: char,
    pub glyph: ResolvedGlyph,
    /// Baseline origin in the root box's top-left coordinate system.
    pub origin: Point,
    pub font_size_px: f64,
    /// Explicit mathcolor in effect for this glyph; `None` inherits the paint.
    pub color: Option<logifos_model::MathColor>,
    /// The Formula node path this glyph belongs to (rs#266), in the scheme
    /// the speech marks use (rs#265): the root is `n`, a child is its
    /// parent's path and its index. `None` unless `design.explorer` asked
    /// for the node groups, so the default layout is unchanged.
    pub node: Option<String>,
}

/// Geometry plus the font and glyph information needed by a later painter.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub tree: BoxTree,
    pub glyphs: Vec<PlacedGlyph>,
    pub style: ResolvedStyle,
}

/// Layout never changes Formula, consults host fonts, or draws outlines.
/// Unsupported operators and unavailable glyph metrics refuse the whole call.
/// Limits also apply to directly constructed Formula values, not just wire input.
pub fn layout(
    formula: &Formula,
    fonts: &mut FontProvider,
    options: LayoutOptions,
) -> Result<Layout, LayoutError> {
    let style = options.resolve(fonts)?;
    let mut budget = Budget {
        nodes: 0,
        glyphs: 0,
    };
    // The explorer's node groups (rs#266): the root path is `n`; with the
    // groups off every path is empty and no glyph carries a node.
    let root_path = if fonts.design().explorer() { "n" } else { "" };
    let node = build(formula, fonts, style, &mut budget, 1, root_path)?;
    let style = if let Formula::Styled { style: hints, .. } = formula {
        style.presentation(*hints, fonts)?
    } else {
        style
    };
    let mathjax = fonts.design().mathjax();
    let spacing = fonts.design().spacing();
    let node = rows::finish(node, style, spacing, mathjax)?;
    let node = nudged(node, fonts, style.font_size_px)?;
    Ok(Layout {
        tree: node.tree,
        glyphs: node.glyphs,
        style,
    })
}

/// The available line width when a root row may break (rs#286, rs#362):
/// under the `mathjax` profile a design naming `line_breaking.width_px`
/// arms the width-aware path — for inline math when `line_breaking.inline`
/// is on (its default), and for any display style under the `linebreak`
/// overflow policy. `scale` and `truncate` act at emission, not here.
fn line_break_width(fonts: &FontProvider, display: bool) -> Option<f64> {
    let design = fonts.design();
    if !design.mathjax() {
        return None;
    }
    let width = design.line_breaking_width_px()?;
    let enabled = match design.display_overflow() {
        crate::design::DisplayOverflow::LineBreak => true,
        crate::design::DisplayOverflow::Overflow => !display && design.line_breaking_inline(),
        crate::design::DisplayOverflow::Scale | crate::design::DisplayOverflow::Truncate => false,
    };
    enabled.then_some(width)
}

/// The design's whole-render offset: the finished tree translates inside a
/// box that keeps the baseline distance, the glyphs following.
fn nudged<'a>(
    node: Node<'a>,
    fonts: &mut FontProvider,
    size: f64,
) -> Result<Node<'a>, LayoutError> {
    let dx = fonts.design().nudge_x_em().map_or(0.0, |em| em * size);
    let dy = fonts.design().nudge_y_em().map_or(0.0, |em| em * size);
    if dx == 0.0 && dy == 0.0 {
        return Ok(node);
    }
    let metrics = node.tree.metrics();
    let width = if dx >= 0.0 {
        crate::geometry::add(metrics.width(), dx)?
    } else {
        metrics.width()
    };
    let total = crate::geometry::add(
        crate::geometry::add(metrics.height(), metrics.depth())?,
        dy.max(0.0),
    )?;
    let depth = crate::geometry::subtract(total, metrics.height())?;
    let tree = BoxTree::composed(
        crate::BoxKind::HBox,
        crate::Metrics::new(width, metrics.height(), depth)?,
        vec![crate::PositionedBox::place(Point::new(dx, dy)?, node.tree)],
    )?;
    let mut glyphs = node.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(dx, dy)?)?;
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

/// TeX atom classes (TeXBook chapter 18): the keys of the TeX spacing table
/// the mathjax profile spaces rows with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Inner and None are table entries no construct emits yet.
pub(crate) enum TexClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
    None,
}

#[derive(Clone)]
struct Node<'a> {
    tree: BoxTree,
    glyphs: Vec<PlacedGlyph>,
    operator: Option<&'a str>,
    operator_font_size_px: Option<f64>,
    /// The TeX atom class the mathjax profile spaces rows with.
    tex_class: TexClass,
    /// The multi-character identifier MathJax gives the operator class
    /// (`autoOP`): a following Bin or Rel turns it back to Ord.
    auto_op: bool,
    italic: f64,
    empty: bool,
    /// Explicit rspace of the operator this node embellishes, in pixels.
    right_space: Option<f64>,
    /// Explicit lspace of the operator this node embellishes, in pixels.
    left_space: Option<f64>,
    /// The operator's explicit `stretchy="false"`: the fence re-lay must
    /// keep its fixed form.
    stretchy_fixed: bool,
    /// The operator's authored `movablelimits` (Core 3.2.4), overriding the
    /// dictionary property for under/over layout.
    movable_limits: Option<bool>,
    /// The operator's stretch ceiling as a fraction of its natural extent,
    /// or under the mathjax profile the authored `maxsize` in em.
    max_size_percent: Option<f64>,
    /// The operator's mathjax `minsize` in em: the stretch target floor,
    /// whose variant must reach the target without the delimiter factor or
    /// shortfall.
    min_size_em: Option<f64>,
    /// The operator's authored `symmetric` (Core 3.2.4), overriding the
    /// dictionary default (symmetric for fences) in the mathjax profile's
    /// fence axis centring.
    symmetric: Option<bool>,
    /// Whether the node is a bare operator token: rows take its TeX class
    /// from the operator dictionary for its position (rs#357). A scripted or
    /// embellished node inherits its base's `operator` text but not this
    /// flag — its class is the core's, not the token's.
    operator_token: bool,
    /// Whether the node (a row) ends with a node whose `setTeXclass` returns
    /// null — an operator with explicit spacing or an empty operator with
    /// one — so the enclosing row applies no TeX spacing after it (rs#359).
    trailing_break: bool,
    /// The operator's `fence` attribute hint (`rs#393`): the mathjax
    /// profile's fence class rule (a dictionary Rel fence in prefix/postfix
    /// form becomes Open/Close) and the `<mfenced>` Inner row class read it.
    fence: bool,
    /// The atom class a mathjax `<mfenced>` row presents to the next sibling
    /// (`rs#393`): MathJax's `MmlMfenced.setTeXclass` returns its close
    /// delimiter node, so the row's own class is Inner for the spacing before
    /// it while the following atom sees the close delimiter's class.
    trailing_class: Option<TexClass>,
}

struct Budget {
    nodes: usize,
    glyphs: usize,
}

/// The node path a glyph carries, or `None` while the explorer groups are off.
fn node_path(path: &str) -> Option<String> {
    (!path.is_empty()).then(|| path.to_owned())
}

/// The path of the child at `index`: the parent's path and the index — the
/// scheme the speech marks use (rs#265). Empty while the explorer is off.
fn child_path(parent: &str, index: usize) -> String {
    if parent.is_empty() {
        String::new()
    } else {
        format!("{parent}/{index}")
    }
}

/// MathJax's autoOP (MmlMi): a multi-character identifier matching
/// `^[a-z][a-z0-9]*$` in the normal variant is an operator atom for the
/// TeX spacing table (function names such as `sin` and `log`).
pub(super) fn auto_op(text: &str, style: ResolvedStyle) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    let mut count = 1;
    let mut all_alnum = true;
    for character in chars {
        count += 1;
        all_alnum &= character.is_ascii_alphanumeric();
    }
    count > 1
        && all_alnum
        && matches!(
            style.variant,
            None | Some(logifos_model::MathVariant::Normal)
        )
}

impl Budget {
    fn glyph(&mut self) -> Result<(), LayoutError> {
        self.glyphs += 1;
        if self.glyphs > MAX_NODES {
            return Err(LayoutError::ResourceLimit);
        }
        Ok(())
    }
}

/// The authored mpadded extents, borrowed from the formula.
struct PaddedExtents<'a> {
    width: &'a Option<PaddedExtent>,
    height: &'a Option<PaddedExtent>,
    depth: &'a Option<PaddedExtent>,
    left_space: &'a Option<PaddedExtent>,
    vertical_offset: &'a Option<PaddedExtent>,
}

/// Core 3.3.6.2 resolution of an authored mpadded extent against the
/// content's box: a percentage of the content extent, a pseudo-unit
/// multiple of the content dimension, or a CSS length at the content font
/// size. A leading sign is part of the number (Core has no relative form).
fn resolve_padded_extent(
    extent: &Option<PaddedExtent>,
    content_extent: f64,
    metrics: &Metrics,
    size: f64,
    ex: f64,
) -> f64 {
    let Some(extent) = extent else {
        return content_extent;
    };
    let value = extent.value.unwrap_or(0.0);
    match extent.unit {
        PaddedUnit::Percent => value / 100.0 * content_extent,
        PaddedUnit::Width => value * metrics.width(),
        PaddedUnit::Height => value * metrics.height(),
        PaddedUnit::Depth => value * metrics.depth(),
        PaddedUnit::Unitless | PaddedUnit::Px | PaddedUnit::Q => value,
        PaddedUnit::Em => value * size,
        PaddedUnit::Ex => value * ex,
        PaddedUnit::Pt => value * 96.0 / 72.0,
        PaddedUnit::Pc => value * 16.0,
        PaddedUnit::In => value * 96.0,
        PaddedUnit::Cm => value * 96.0 / 2.54,
        PaddedUnit::Mm => value * 96.0 / 25.4,
        PaddedUnit::Mu => value * size / 18.0,
        PaddedUnit::RuleThickness(kind) => {
            kind.multiplier() * crate::mathjax::RULE_THICKNESS * size
        }
        PaddedUnit::Named(named) => named.em() * size,
    }
}

/// mpadded (Core 3.3.6.2): the content lays out exactly as it would alone,
/// and the box reports the authored metrics. An absent extent resolves to
/// the content's own; a percentage resolves against that extent, unlike an
/// mspace percentage, which resolves to zero. The content keeps its
/// baseline, so a vertical offset shifts it inside the box and the left
/// space inserts before it. Content that overflows the box stays visible:
/// the emitter's viewport unions the ink bounds.
#[allow(clippy::too_many_arguments)]
fn padded_box<'a>(
    content: &'a [Formula],
    extents: PaddedExtents<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth_index: usize,
    path: &str,
    lookahead: Option<TexClass>,
    before: Option<TexClass>,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return mathjax_mpadded::padded_box(
            content,
            &extents,
            fonts,
            style,
            budget,
            depth_index,
            path,
            lookahead,
            before,
        );
    }
    let children = content
        .iter()
        .enumerate()
        .map(|(index, child)| {
            build(
                child,
                fonts,
                style,
                budget,
                depth_index + 1,
                &child_path(path, index),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut node = rows::row(children, fonts, style, None, false, None, None)?;
    let size = style.font_size_px;
    let font = fonts.primary();
    let ex = font.x_height.map_or(size * 0.5, |units| {
        f64::from(units) * size / f64::from(font.metrics.units_per_em)
    });
    let metrics = node.tree.metrics();
    let resolve = |extent: &Option<PaddedExtent>, content_extent: f64| {
        resolve_padded_extent(extent, content_extent, &metrics, size, ex)
    };
    let leading = resolve(extents.left_space, 0.0).max(0.0);
    let offset = resolve(extents.vertical_offset, 0.0);
    let mut items = Vec::new();
    if leading != 0.0 {
        items.push(StackItem::Kern(Kern::new(leading)?));
    }
    items.push(StackItem::Box(node.tree));
    let content_box = BoxTree::hbox(items)?;
    let content_height = content_box.metrics().height();
    // A negative authored extent would be a negative box size; clamp to zero
    // (the content stays visible through the unioned viewport).
    let box_width = resolve(extents.width, metrics.width() + leading).max(0.0);
    let box_height = resolve(extents.height, content_height).max(0.0);
    let box_depth = resolve(extents.depth, content_box.metrics().depth()).max(0.0);
    // The content keeps its baseline: an authored height moves it down by the
    // difference, and a vertical offset moves it up again.
    let shift_y = box_height - content_height - offset;
    node.tree = BoxTree::composed(
        crate::BoxKind::HBox,
        crate::Metrics::new(box_width, box_height, box_depth)?,
        vec![crate::PositionedBox::place(
            Point::new(0.0, shift_y)?,
            content_box,
        )],
    )?;
    for glyph in &mut node.glyphs {
        glyph.origin = glyph.origin.translated(Point::new(leading, shift_y)?)?;
    }
    Ok(node)
}

/// Core 3.3.6.2 mathbackground: a painted panel of the node's own metrics
/// behind it, emitted first so the content paints over it. The content keeps
/// its place.
fn backgrounded<'a>(
    mut node: Node<'a>,
    color: MathColor,
    mathjax: bool,
) -> Result<Node<'a>, LayoutError> {
    let metrics = node.tree.metrics();
    // MathJax's wrapper bbox width carries the content's trailing italic
    // correction, and the panel spans it; the row advances the box by the
    // correction after it, so both the advance and the painted panel keep
    // the width MathJax paints (rs#361). The default profile's panel stays
    // on the laid-out box alone.
    let panel_width = if mathjax {
        metrics.width() + node.italic
    } else {
        metrics.width()
    };
    let panel_metrics = Metrics::new(panel_width, metrics.height(), metrics.depth())?;
    let panel = BoxTree::background(panel_metrics, color)?;
    node.tree = BoxTree::composed(
        crate::BoxKind::HBox,
        metrics,
        vec![
            crate::PositionedBox::place(Point::new(0.0, 0.0)?, panel),
            crate::PositionedBox::place(Point::new(0.0, 0.0)?, node.tree),
        ],
    )?;
    Ok(node)
}

/// Applies a styled wrapper's background panel (Core 3.3.6.2) and a hidden
/// subtree's ink removal: CSS `visibility: hidden` keeps the layout space
/// and removes every painted output (logifos#314).
fn finish<'a>(
    node: Node<'a>,
    background: Option<MathColor>,
    hidden: bool,
    mathjax: bool,
) -> Result<Node<'a>, LayoutError> {
    let mut node = match background {
        Some(color) => backgrounded(node, color, mathjax)?,
        None => node,
    };
    if hidden {
        node.tree = BoxTree::space(node.tree.metrics());
        node.glyphs.clear();
    }
    Ok(node)
}

fn build<'a>(
    formula: &'a Formula,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    build_with(formula, fonts, style, budget, depth, path, None, None)
}

/// `lookahead` is the mathjax profile's TeX class of the atom that follows
/// this formula in its enclosing row (rs#357): only a row uses it, to settle
/// its trailing token the way MathJax's `setTeXclass` threads the last node
/// up the mrow chain. `before` is the class of the atom before it, which a
/// mathjax `<mfenced>` row threads into its open delimiter (`rs#393`).
#[allow(clippy::too_many_arguments)]
fn build_with<'a>(
    formula: &'a Formula,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
    lookahead: Option<TexClass>,
    before: Option<TexClass>,
) -> Result<Node<'a>, LayoutError> {
    budget.nodes += 1;
    if depth > MAX_DEPTH || budget.nodes > MAX_NODES {
        return Err(LayoutError::ResourceLimit);
    }
    let mathjax = fonts.design().mathjax();
    let mut accent = false;
    let mut accent_hint: Option<bool> = None;
    let mut max_size_percent = None;
    let mut min_size_em = None;
    let mut symmetric = None;
    let mut fence_hint = false;
    let mut background: Option<MathColor> = None;
    let mut movable_limits: Option<bool> = None;
    let mut numerator_align: Option<logifos_model::ColumnAlign> = None;
    let mut denominator_align: Option<logifos_model::ColumnAlign> = None;
    let mut fraction_rule: Option<logifos_model::FractionRule> = None;
    let (formula, style) = if let Formula::Styled {
        style: hints,
        content,
    } = formula
    {
        let mut style = style;
        if !hints.valid_for(content, depth == 1, false) {
            return Err(LayoutError::InvalidOptions);
        }
        style = style.presentation(*hints, fonts)?;
        background = hints.math_background;
        movable_limits = hints.movable_limits;
        numerator_align = hints.numerator_align;
        denominator_align = hints.denominator_align;
        fraction_rule = hints.fraction_rule;
        symmetric = hints.symmetric;
        fence_hint = hints.fence == Some(true);
        if hints.right_space.is_some() || hints.left_space.is_some() {
            // Core 3.2.4: lspace/rspace in 1/18 em of the operator's own
            // size.
            let mut node = build_construct(
                content,
                fonts,
                style,
                budget,
                depth,
                false,
                hints.accent,
                FractionAlign::default(),
                path,
            )?;
            let size = node.operator_font_size_px.unwrap_or(style.font_size_px);
            if let Some(right) = hints.right_space {
                node.right_space = Some(size * right.units() / 18.0);
            }
            if let Some(left) = hints.left_space {
                node.left_space = Some(size * left.units() / 18.0);
            }
            node.stretchy_fixed = hints.stretchy == Some(false);
            node.movable_limits = movable_limits;
            node.symmetric = symmetric;
            node.fence = fence_hint;
            return finish(node, background, style.hidden, mathjax);
        }
        if hints.stretchy == Some(false) {
            let mut node = build_construct(
                content,
                fonts,
                style,
                budget,
                depth,
                false,
                hints.accent,
                FractionAlign::default(),
                path,
            )?;
            node.stretchy_fixed = true;
            node.movable_limits = movable_limits;
            node.symmetric = symmetric;
            node.fence = fence_hint;
            return finish(node, background, style.hidden, mathjax);
        }
        accent = hints.accent == Some(true);
        accent_hint = hints.accent;
        max_size_percent = hints.max_size.and_then(|length| {
            if mathjax {
                Some(mathjax_stretch_em(length))
            } else {
                match length.unit {
                    LengthUnit::Percent => Some(f64::from(length.value as i32) / 100.0),
                    _ => None,
                }
            }
        });
        min_size_em = hints.min_size.filter(|_| mathjax).map(mathjax_stretch_em);
        (content.as_ref(), style)
    } else {
        (formula, style)
    };
    if let Formula::Menclose { notation, content } = formula {
        let inner: &Formula = content;
        if fonts.design().mathjax() {
            let node =
                mathjax_menclose::enclose(notation, inner, fonts, style, budget, depth, path)?;
            return finish(node, background, style.hidden, mathjax);
        }
        let node = menclose::enclose(notation, inner, fonts, style, budget, depth, path)?;
        return finish(node, background, style.hidden, mathjax);
    }
    if let Formula::Stack(align, rows) = formula {
        let node = stack::stack(*align, rows, fonts, style, budget, depth, path)?;
        return finish(node, background, style.hidden, mathjax);
    }
    if let Formula::LongDivision(division) = formula {
        let node = longdiv::long_division(division, fonts, style, budget, depth, path)?;
        return finish(node, background, style.hidden, mathjax);
    }
    if let Formula::PaddedBox {
        content,
        width,
        height,
        depth: box_depth,
        left_space,
        right_space: _,
        vertical_offset,
    } = formula
    {
        let node = padded_box(
            content,
            PaddedExtents {
                width,
                height,
                depth: box_depth,
                left_space,
                vertical_offset,
            },
            fonts,
            style,
            budget,
            depth,
            path,
            lookahead,
            before,
        )?;
        return finish(node, background, style.hidden, mathjax);
    }
    if mathjax {
        if let Formula::ErrorGroup(children) = formula {
            // MathJax's merror: a red-painted content row over a yellow
            // panel, an mtext direct child the explicit-font error label
            // (rs#315).
            let node = mathjax_merror::error_group(
                children, fonts, style, budget, depth, path, lookahead, before,
            )?;
            return finish(node, background, style.hidden, mathjax);
        }
    }
    let node: Result<Node<'a>, LayoutError> = match formula {
        Formula::MathChoice {
            display,
            text,
            script,
            script_script,
        } => {
            // The branch the construct's own script level and display
            // style select: zero plus display is display, zero without is
            // text, one is script, and anything deeper is script-script.
            let chosen = if style.script_level >= 2 {
                script_script
            } else if style.script_level == 1 {
                script
            } else if style.display {
                display
            } else {
                text
            };
            return build(chosen, fonts, style, budget, depth + 1, path);
        }
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children)
        | Formula::Phantom(children) => {
            // An explicit line break splits the row into stacked lines.
            let line_width = if depth == 1 {
                line_break_width(fonts, style.display)
            } else {
                None
            };
            if let Some(node) = rows::lined(
                children, fonts, style, budget, depth, path, line_width, lookahead, before,
            )? {
                return finish(node, background, style.hidden, mathjax);
            }
            // Under the mathjax profile a row's children learn the TeX class
            // of the atom that follows them in the row (their next live
            // sibling, or the row's own lookahead for the last live child),
            // so a nested row's trailing token is adjusted by the next atom
            // of the enclosing row as MathJax's setTeXclass does (rs#357).
            let mathjax = fonts.design().mathjax();
            let child_lookaheads = if mathjax {
                mathjax_tex::lookaheads(children, lookahead, style)
            } else {
                vec![None; children.len()]
            };
            let child_before = if mathjax {
                mathjax_tex::precedings(children, before, style)
            } else {
                vec![None; children.len()]
            };
            // A script-position pseudo-script scope (`mo_tex_variant`)
            // reaches the row's only live child: MathJax's `coreParent`
            // walks single-child wrappers, and a row of several atoms ends
            // it (rs#360).
            let child_style = if style.mo_tex_variant
                && children
                    .iter()
                    .filter(|child| !mathjax_tex::is_empty(child, style))
                    .count()
                    != 1
            {
                ResolvedStyle {
                    mo_tex_variant: false,
                    ..style
                }
            } else {
                style
            };
            // MathJax's `markMrows`: a row fenced by stretchy fences is an
            // Inner atom (rs#359).
            let fenced = mathjax && mathjax_tex::fenced_row(children, style);
            let children = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    build_with(
                        child,
                        fonts,
                        child_style,
                        budget,
                        depth + 1,
                        &child_path(path, index),
                        child_lookaheads[index],
                        child_before[index],
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut node = match line_width {
                // The width-aware line-breaking path (rs#286, rs#362).
                Some(width) => {
                    rows::break_row(children, fonts, style, lookahead, fenced, width, before)?
                }
                None => rows::row(children, fonts, style, lookahead, fenced, before, before)?,
            };
            if matches!(formula, Formula::Phantom(_)) {
                // Retain layout advances while removing glyph and rule ink.
                node.tree = BoxTree::space(node.tree.metrics());
                node.glyphs.clear();
            }
            Ok(node)
        }
        _ => {
            // The design's fraction defaults apply where the formula carries
            // no alignment statement of its own.
            let design = fonts.design();
            let fraction_align = FractionAlign {
                numerator: numerator_align.or_else(|| design.fraction_numerator_alignment()),
                denominator: denominator_align.or_else(|| design.fraction_denominator_alignment()),
                rule: fraction_rule,
            };
            let mut node = build_construct(
                formula,
                fonts,
                style,
                budget,
                depth,
                accent,
                accent_hint,
                fraction_align,
                path,
            )?;
            node.max_size_percent = max_size_percent;
            node.min_size_em = min_size_em;
            node.symmetric = symmetric;
            node.fence = fence_hint;
            Ok(node)
        }
    };
    let mut node = finish(node?, background, style.hidden, mathjax)?;
    node.movable_limits = movable_limits;
    Ok(node)
}

/// MathJax's `length2em(v, 1, 1)` for a stretch-limit length: the `maxsize`
/// and `minsize` extent in em of the operator's own size (a percentage is a
/// share of one em; `pt`/`pc` are MathJax's TeX units, not CSS points).
fn mathjax_stretch_em(length: logifos_model::Length) -> f64 {
    let value = length.value;
    match length.unit {
        LengthUnit::Em => value,
        LengthUnit::Ex => value * crate::mathjax::MATHML_EX,
        LengthUnit::Px => value * crate::mathjax::PX_EM,
        LengthUnit::Pt => value * 0.1,
        LengthUnit::Pc => value * 1.2,
        LengthUnit::In => value * 96.0 * crate::mathjax::PX_EM,
        LengthUnit::Cm => value * (96.0 / 2.54) * crate::mathjax::PX_EM,
        LengthUnit::Mm => value * (96.0 / 25.4) * crate::mathjax::PX_EM,
        LengthUnit::Q => value * (96.0 / 101.6) * crate::mathjax::PX_EM,
        LengthUnit::Percent => value / 100.0,
        _ => 0.0,
    }
}

/// Core 3.4.4: a script gains a math-depth level and compact displaystyle;
/// the subscript is also math-shift compact. MathJax's prime style marks
/// the subscript child of msub, msubsup and mmultiscripts.
fn script_styles(
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<(ResolvedStyle, ResolvedStyle), LayoutError> {
    // Both children of an msubsup/mmultiscripts sit under a `msubsup`-kind
    // wrapper, where a pseudo-script `mo` takes MathJax's `-tex-variant`
    // (a plain msub's subscript keeps the normal variant; rs#360).
    Ok((
        ResolvedStyle {
            prime: true,
            mo_tex_variant: true,
            ..style.raise(fonts, 1, true)?
        },
        ResolvedStyle {
            mo_tex_variant: true,
            ..style.raise(fonts, 1, style.cramped)?
        },
    ))
}

/// An accent overscript gains the level but keeps the font size (Core 3.4.4).
fn over_style(
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    accent: bool,
) -> Result<ResolvedStyle, LayoutError> {
    let raised = style.raise(fonts, 1, style.cramped)?;
    Ok(if accent {
        ResolvedStyle {
            font_size_px: style.font_size_px,
            ..raised
        }
    } else {
        raised
    })
}

/// Which side of an under/over construct an accent stack is checked on.
#[derive(Clone, Copy)]
enum Side {
    Over,
    Under,
}

/// MathJax's baseHasAccentOver / baseHasAccentUnder: whether the base's
/// accent stack carries an accent on the given side (the gap reset r).
fn base_has_side_accent(formula: &Formula, side: Side) -> bool {
    let mut hint = None;
    let mut current = formula;
    loop {
        current = match current {
            Formula::Styled { style, content } => {
                if style.accent.is_some() {
                    hint = style.accent;
                }
                content
            }
            Formula::Sequence(items)
            | Formula::Style(items)
            | Formula::ErrorGroup(items)
            | Formula::Padded(items)
            | Formula::Phantom(items)
                if items.len() == 1 =>
            {
                &items[0]
            }
            Formula::PaddedBox { content, .. } if content.len() == 1 => &content[0],
            _ => break,
        };
    }
    match (side, current) {
        (Side::Over, Formula::Over(_, over)) => mathjax_accent::decide(over, hint).accent,
        (Side::Over, Formula::UnderOver(_, _, over)) => mathjax_accent::decide(over, hint).accent,
        (Side::Under, Formula::Under(_, under)) => mathjax_accent::decide(under, hint).accent,
        (Side::Under, Formula::UnderOver(_, under, _)) => {
            mathjax_accent::decide(under, hint).accent
        }
        _ => false,
    }
}

/// Core 3.4.2.1: compact limits over an embellished operator with
/// `movablelimits` lay out as scripts.
fn movable(base: &Node<'_>, style: ResolvedStyle, fonts: &mut FontProvider) -> bool {
    // Core 3.2.4: an authored movablelimits overrides the dictionary
    // property; display style keeps the limits either way.
    if let Some(hint) = base.movable_limits {
        return !style.display && hint;
    }
    // The design's big-operator placement replaces the dictionary default
    // and the display gate when it names one.
    if let Some(inline) = fonts.design().big_operator_inline_limits() {
        return inline;
    }
    !style.display && base.operator.is_some_and(operator::movable_limits)
}

#[allow(clippy::too_many_arguments)]
fn scripted_pair<'a>(
    base: Node<'a>,
    base_info: scripts::MathjaxBase,
    sub: Option<&'a Formula>,
    sup: Option<&'a Formula>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let (lowered, raised) = script_styles(fonts, style)?;
    let sub = sub
        .map(|child| {
            build(
                child,
                fonts,
                lowered,
                budget,
                depth + 1,
                &child_path(path, 1),
            )
        })
        .transpose()?;
    let sup = sup
        .map(|child| {
            build(
                child,
                fonts,
                raised,
                budget,
                depth + 1,
                &child_path(path, 2),
            )
        })
        .transpose()?;
    scripts::multi(
        base,
        vec![scripts::Pair { sub, sup }],
        Vec::new(),
        fonts,
        style,
        lowered.font_size_px,
        raised.font_size_px,
        base_info,
        scripts::ScriptsKind::SubSup,
    )
}

/// The mfrac child alignments carried from the styled wrapper.
#[derive(Clone, Copy, Default)]
struct FractionAlign {
    numerator: Option<logifos_model::ColumnAlign>,
    denominator: Option<logifos_model::ColumnAlign>,
    /// The authored `mfrac` rule thickness (`linethickness`), applied under
    /// the mathjax profile only.
    rule: Option<logifos_model::FractionRule>,
}

#[allow(clippy::too_many_arguments)]
fn build_construct<'a>(
    formula: &'a Formula,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth: usize,
    accent: bool,
    accent_hint: Option<bool>,
    fraction_align: FractionAlign,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    match formula {
        Formula::Styled { .. }
        | Formula::Sequence(_)
        | Formula::Style(_)
        | Formula::ErrorGroup(_)
        | Formula::Padded(_)
        | Formula::PaddedBox { .. }
        | Formula::Phantom(_)
        | Formula::Menclose { .. }
        | Formula::Stack(..) => unreachable!("handled by build"),
        Formula::LongDivision(_) | Formula::MathChoice { .. } => {
            unreachable!("handled by build")
        }
        Formula::Space(width, height, depth) => {
            let size = style.font_size_px;
            let mathjax = fonts.design().mathjax();
            let font = fonts.primary();
            let ex = font.x_height.map_or(size * 0.5, |units| {
                f64::from(units) * size / f64::from(font.metrics.units_per_em)
            });
            // Under the mathjax profile an mspace extent takes MathJax's
            // length2em grammar (em/ex/px/pt/pc/in/cm/mm/mu at MathJax's
            // values), the resolution mpadded and the table widths use; the
            // absolute CSS units resolve at the call's root size, not the
            // script-scaled one (rs#360). The default layout keeps CSS
            // pixels.
            let px = |length: &Option<logifos_model::Length>| {
                length
                    .as_ref()
                    .map_or(0.0, |l| {
                        if mathjax {
                            crate::mathjax::length_px(l, size, style.base_font_size_px, 0.0)
                        } else {
                            l.px(size, ex)
                        }
                    })
                    .max(0.0)
            };
            Ok(Node {
                operator_font_size_px: None,
                // MathJax's `mspace` has texClass NONE and its `setTeXclass`
                // returns the previous node: the class chain passes over it
                // (rs#393). The default profile keeps the Core Ord class.
                tex_class: if mathjax {
                    crate::layout::TexClass::None
                } else {
                    crate::layout::TexClass::Ord
                },
                auto_op: false,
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
                tree: BoxTree::space(crate::Metrics::new(px(width), px(height), px(depth))?),
                glyphs: Vec::new(),
                operator: None,
                italic: 0.0,
                empty: false,
            })
        }
        Formula::StringLiteral {
            text,
            left_quote,
            right_quote,
        } => {
            // Core 3.2.3: the literal renders as its quote characters around
            // the exact text; the default quote is the quotation mark.
            // MathJax's ms output rewrites the default `"` quotes to the
            // curly quotes unless the variant is monospace (rs#359).
            let mathjax = fonts.design().mathjax();
            let monospace = style.variant == Some(logifos_model::MathVariant::Monospace);
            let default_left = if mathjax && !monospace {
                "\u{201c}"
            } else {
                "\""
            };
            let default_right = if mathjax && !monospace {
                "\u{201d}"
            } else {
                "\""
            };
            let left = left_quote.as_deref().unwrap_or(default_left);
            let right = right_quote.as_deref().unwrap_or(default_right);
            let mut rendered = String::with_capacity(left.len() + text.len() + right.len());
            rendered.push_str(left);
            rendered.push_str(text);
            rendered.push_str(right);
            // A string literal is literal text, never the single-character
            // identifier the Core italic default would italicize.
            let style = ResolvedStyle {
                variant: Some(style.variant.unwrap_or(logifos_model::MathVariant::Normal)),
                ..style
            };
            token::token(&rendered, None, fonts, style, budget, path)
        }
        Formula::Text(text) => {
            // Literal text (mtext): upright by default; an enclosing
            // mathvariant (or inherited one) is the style's variant. The
            // Core single-character identifier italic default touches
            // <mi> only.
            let style = ResolvedStyle {
                variant: Some(style.variant.unwrap_or(logifos_model::MathVariant::Normal)),
                ..style
            };
            let mut node = token::token(text, None, fonts, style, budget, path)?;
            if fonts.design().mathjax() {
                // MathJax's mtext wrapper adds no italic correction to its
                // token width (mi and mo add theirs; mn and mtext do not),
                // and it is not a char base for accent or script geometry.
                node.italic = 0.0;
            }
            Ok(node)
        }
        Formula::Symbol(text) => {
            // A Symbol token is never MathJax's operator element (the token
            // source pass marks every `<mo>` as an operator, rs#359), so a
            // script position takes no `-tex-variant` glyph for it.
            let token_style = ResolvedStyle {
                mo_tex_variant: false,
                ..style
            };
            let mut node = token::token(text, None, fonts, token_style, budget, path)?;
            // MathJax's autoOP: a multi-character alphanumeric identifier in
            // the normal variant is an operator atom for spacing.
            if auto_op(text, style) {
                node.tex_class = TexClass::Op;
                node.auto_op = true;
            }
            // The wire carries a generic `<mo>` whose text is not in the
            // operator table as a Symbol too: MathJax's pseudo-script rule
            // (quotes, `*`, degree and script figures) reads its text, so
            // the token keeps it as an operator atom for the spacing pass.
            if fonts.design().mathjax() && mathjax_tex::pseudoscript_token(text) {
                node.operator = Some(text);
                node.operator_token = true;
            }
            Ok(node)
        }
        Formula::Operator(text) => {
            operator::validate(text)?;
            // Core 3.2.4: the dictionary tunes an operator's spacing, it
            // does not gate its acceptance. A spelling with whitespace
            // inside is symbol text on the wire, and the boundary renders
            // it as such; the native stages lay it out the same way, so the
            // two paths give one render.
            if operator::is_symbol_text(text) && !fonts.design().mathjax() {
                token::token(text, None, fonts, style, budget, path)
            } else {
                token::token(text, Some(text), fonts, style, budget, path)
            }
        }
        // A break outside a row carries no ink; only a row's children
        // split lines (the sequence arm routes them to rows::lined).
        Formula::LineBreak { .. } => rows::stack(Vec::new()),
        Formula::Fraction(numerator, denominator) => {
            // Core 3.3.2: compact children, auto-add depth only when the
            // fraction is already compact, and a cramped denominator.
            // MathJax's mfrac also gives its denominator the prime style
            // (`texprimestyle`, so nested superscripts take `sup3`).
            let child_style = style.raise(fonts, u8::from(!style.display), style.cramped)?;
            let numerator = build(
                numerator,
                fonts,
                child_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            let denominator = build(
                denominator,
                fonts,
                ResolvedStyle {
                    cramped: true,
                    prime: true,
                    ..child_style
                },
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            // The design's bar default applies to the plain shape; the
            // barless shape below keeps its own unconditional statement.
            match fonts.design().fraction_bar() {
                Some(false) => fraction::fraction_with_bar(
                    numerator,
                    denominator,
                    fraction_align.numerator,
                    fraction_align.denominator,
                    fraction_align.rule,
                    fonts,
                    style,
                    false,
                ),
                _ => fraction::fraction(
                    numerator,
                    denominator,
                    fraction_align.numerator,
                    fraction_align.denominator,
                    fraction_align.rule,
                    fonts,
                    style,
                ),
            }
        }
        Formula::FractionNoBar(numerator, denominator) => {
            let child_style = style.raise(fonts, u8::from(!style.display), style.cramped)?;
            let numerator = build(
                numerator,
                fonts,
                child_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            let denominator = build(
                denominator,
                fonts,
                ResolvedStyle {
                    cramped: true,
                    prime: true,
                    ..child_style
                },
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            fraction::fraction_with_bar(
                numerator,
                denominator,
                fraction_align.numerator,
                fraction_align.denominator,
                fraction_align.rule,
                fonts,
                style,
                false,
            )
        }
        Formula::Bevelled(numerator, denominator) => {
            let child_style = style.raise(fonts, u8::from(!style.display), style.cramped)?;
            let numerator = build(
                numerator,
                fonts,
                child_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            let denominator = build(
                denominator,
                fonts,
                ResolvedStyle {
                    prime: true,
                    ..child_style
                },
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            fraction::bevelled(numerator, denominator, fonts, style, path)
        }
        Formula::Superscript(base, script) => {
            let base_info = scripts::mathjax_base(base, style, fonts);
            let base = build(base, fonts, style, budget, depth + 1, &child_path(path, 0))?;
            // The superscript of an msup is under a `msubsup`-kind wrapper
            // (rs#360).
            let raised = ResolvedStyle {
                mo_tex_variant: true,
                ..style.raise(fonts, 1, style.cramped)?
            };
            let script = build(
                script,
                fonts,
                raised,
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            scripts::superscript(base, script, fonts, style, raised.font_size_px, base_info)
        }
        Formula::Subscript(base, script) => {
            let base_info = scripts::mathjax_base(base, style, fonts);
            let base = build(base, fonts, style, budget, depth + 1, &child_path(path, 0))?;
            let lowered = ResolvedStyle {
                prime: true,
                ..style.raise(fonts, 1, true)?
            };
            let script = build(
                script,
                fonts,
                lowered,
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            scripts::subscript(base, script, fonts, style, lowered.font_size_px, base_info)
        }
        Formula::SubSup(base, sub, sup) => {
            let base_info = scripts::mathjax_base(base, style, fonts);
            let base = build(base, fonts, style, budget, depth + 1, &child_path(path, 0))?;
            scripted_pair(
                base,
                base_info,
                Some(sub.as_ref()),
                Some(sup.as_ref()),
                fonts,
                style,
                budget,
                depth,
                path,
            )
        }
        Formula::MultiScripts {
            base,
            postscripts,
            prescripts,
        } => {
            let base_info = scripts::mathjax_base(base, style, fonts);
            let base = build(base, fonts, style, budget, depth + 1, &child_path(path, 0))?;
            let (lowered, raised) = script_styles(fonts, style)?;
            // After the base come the post-script pairs, then the pre-script
            // pairs; a pair's subscript is child 0 and its superscript 1.
            let prescript_offset = 1 + postscripts.len();
            let mut script = |pairs: &'a [logifos_model::ScriptPair], offset: usize| {
                pairs
                    .iter()
                    .enumerate()
                    .map(|(index, pair)| {
                        let pair_path = child_path(path, offset + index);
                        let mut one = |child: &'a Option<Box<Formula>>, at: usize, style| {
                            child
                                .as_deref()
                                .map(|child| {
                                    build(
                                        child,
                                        fonts,
                                        style,
                                        budget,
                                        depth + 1,
                                        &child_path(&pair_path, at),
                                    )
                                })
                                .transpose()
                        };
                        Ok(scripts::Pair {
                            sub: one(&pair.subscript, 0, lowered)?,
                            sup: one(&pair.superscript, 1, raised)?,
                        })
                    })
                    .collect::<Result<Vec<_>, LayoutError>>()
            };
            let post = script(postscripts, 1)?;
            let pre = script(prescripts.as_deref().unwrap_or(&[]), prescript_offset)?;
            scripts::multi(
                base,
                post,
                pre,
                fonts,
                style,
                lowered.font_size_px,
                raised.font_size_px,
                base_info,
                scripts::ScriptsKind::MultiScripts,
            )
        }
        Formula::Under(base, under) => {
            let under_formula = under;
            let base_info = scripts::mathjax_base(base, style, fonts);
            let mathjax = fonts.design().mathjax();
            let decision = if mathjax {
                mathjax_accent::decide(under, accent_hint)
            } else {
                mathjax_accent::Decision::default()
            };
            let base_style = ResolvedStyle {
                cramped: if mathjax { style.cramped } else { accent },
                ..style
            };
            let nested_under = base_has_side_accent(base, Side::Under);
            let base = build(
                base,
                fonts,
                base_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            if movable(&base, style, fonts) {
                let lowered = ResolvedStyle {
                    prime: true,
                    ..style.raise(fonts, 1, true)?
                };
                let under = build(
                    under,
                    fonts,
                    lowered,
                    budget,
                    depth + 1,
                    &child_path(path, 1),
                )?;
                return scripts::subscript(
                    base,
                    under,
                    fonts,
                    style,
                    lowered.font_size_px,
                    base_info,
                );
            }
            if mathjax {
                let under_at = mathjax_accent::under_script_style(fonts, style, decision.accent)?;
                let under = build(
                    under,
                    fonts,
                    under_at,
                    budget,
                    depth + 1,
                    &child_path(path, 1),
                )?;
                let property = mathjax_accent::accent_property(under_formula, decision);
                return limits::mathjax_limits(
                    base,
                    Some(limits::LimitSide {
                        node: under,
                        decision,
                        property,
                    }),
                    None,
                    false,
                    nested_under,
                    base_info,
                    fonts,
                    style,
                );
            }
            let raised = style.raise(fonts, 1, style.cramped)?;
            let under = build(
                under,
                fonts,
                raised,
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            limits::limits(base, Some(under), None, false, fonts, style)
        }
        Formula::Over(base, over) => {
            let over_formula = over;
            let base_info = scripts::mathjax_base(base, style, fonts);
            let mathjax = fonts.design().mathjax();
            let decision = if mathjax {
                mathjax_accent::decide(over, accent_hint)
            } else {
                mathjax_accent::Decision::default()
            };
            let accent_over = if mathjax { decision.accent } else { accent };
            let base_style = ResolvedStyle {
                cramped: style.cramped || accent_over || mathjax,
                ..style
            };
            let nested_over = base_has_side_accent(base, Side::Over);
            let base = build(
                base,
                fonts,
                base_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            if movable(&base, style, fonts) {
                let raised = style.raise(fonts, 1, style.cramped)?;
                let over = build(over, fonts, raised, budget, depth + 1, &child_path(path, 1))?;
                return scripts::superscript(
                    base,
                    over,
                    fonts,
                    style,
                    raised.font_size_px,
                    base_info,
                );
            }
            if mathjax {
                let over_at = mathjax_accent::over_script_style(fonts, style, decision.accent)?;
                let over = build(
                    over,
                    fonts,
                    over_at,
                    budget,
                    depth + 1,
                    &child_path(path, 1),
                )?;
                let property = mathjax_accent::accent_property(over_formula, decision);
                return limits::mathjax_limits(
                    base,
                    None,
                    Some(limits::LimitSide {
                        node: over,
                        decision,
                        property,
                    }),
                    nested_over,
                    false,
                    base_info,
                    fonts,
                    style,
                );
            }
            let over_at = over_style(fonts, style, accent)?;
            let over = build(
                over,
                fonts,
                over_at,
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            limits::limits(base, None, Some(over), accent, fonts, style)
        }
        Formula::UnderOver(base, under, over) => {
            let under_formula = under;
            let base_info = scripts::mathjax_base(base, style, fonts);
            let mathjax = fonts.design().mathjax();
            let under_decision = if mathjax {
                mathjax_accent::decide(under, accent_hint)
            } else {
                mathjax_accent::Decision::default()
            };
            let over_decision = if mathjax {
                mathjax_accent::decide(over, accent_hint)
            } else {
                mathjax_accent::Decision::default()
            };
            let accent_over = if mathjax {
                over_decision.accent
            } else {
                accent
            };
            let base_style = ResolvedStyle {
                cramped: style.cramped || accent_over || mathjax,
                ..style
            };
            let nested_over = base_has_side_accent(base, Side::Over);
            let nested_under = base_has_side_accent(base, Side::Under);
            let base = build(
                base,
                fonts,
                base_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            if movable(&base, style, fonts) {
                return scripted_pair(
                    base,
                    base_info,
                    Some(under.as_ref()),
                    Some(over.as_ref()),
                    fonts,
                    style,
                    budget,
                    depth,
                    path,
                );
            }
            if mathjax {
                let under_at =
                    mathjax_accent::under_script_style(fonts, style, under_decision.accent)?;
                let under = build(
                    under,
                    fonts,
                    under_at,
                    budget,
                    depth + 1,
                    &child_path(path, 1),
                )?;
                let over_at =
                    mathjax_accent::over_script_style(fonts, style, over_decision.accent)?;
                let over = build(
                    over,
                    fonts,
                    over_at,
                    budget,
                    depth + 1,
                    &child_path(path, 2),
                )?;
                // MathJax 4.1.3's checkMathAccent quirk: in a munderover only
                // the under child receives the mathaccent property.
                let under_property = mathjax_accent::accent_property(under_formula, under_decision);
                return limits::mathjax_limits(
                    base,
                    Some(limits::LimitSide {
                        node: under,
                        decision: under_decision,
                        property: under_property,
                    }),
                    Some(limits::LimitSide {
                        node: over,
                        decision: over_decision,
                        property: None,
                    }),
                    nested_over,
                    nested_under,
                    base_info,
                    fonts,
                    style,
                );
            }
            let raised = style.raise(fonts, 1, style.cramped)?;
            let under = build(
                under,
                fonts,
                raised,
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            let over_at = over_style(fonts, style, accent)?;
            let over = build(
                over,
                fonts,
                over_at,
                budget,
                depth + 1,
                &child_path(path, 2),
            )?;
            limits::limits(base, Some(under), Some(over), accent, fonts, style)
        }
        Formula::Sqrt(radicand) => {
            // msqrt and mroot set math-shift compact on themselves and so on
            // their whole content (Core 3.3.3 stylesheet rules); MathJax's
            // radicand is also in the prime style (`texprimestyle`).
            let style = ResolvedStyle {
                cramped: true,
                prime: true,
                ..style
            };
            let radicand = build(
                radicand,
                fonts,
                style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            radical::sqrt(radicand, fonts, style, path)
        }
        Formula::Root(radicand, index) => {
            let style = ResolvedStyle {
                cramped: true,
                ..style
            };
            // MathJax's radicand is in the prime style; the index keeps the
            // root's own.
            let radicand_style = ResolvedStyle {
                prime: true,
                ..style
            };
            let radicand = build(
                radicand,
                fonts,
                radicand_style,
                budget,
                depth + 1,
                &child_path(path, 0),
            )?;
            // The index gains two levels (Core 3.3.3 stylesheet rules).
            let raised = style.raise(fonts, 2, true)?;
            let index = build(
                index,
                fonts,
                raised,
                budget,
                depth + 1,
                &child_path(path, 1),
            )?;
            radical::root(radicand, index, fonts, style, path)
        }
        Formula::Table(rows, table_style) => {
            // mtable sets math-style compact (Core 3.5 stylesheet rules);
            // under the MathJax profile an explicit mtable
            // `displaystyle="true"` gives the cells display style (rs#358).
            let mathjax = fonts.design().mathjax();
            let math_display = style.display;
            let display = mathjax && table_style.displaystyle == Some(true);
            let style = ResolvedStyle { display, ..style };
            let mut built = Vec::with_capacity(rows.len());
            let mut labels = Vec::with_capacity(rows.len());
            for (row_index, row) in rows.iter().enumerate() {
                let row_path = child_path(path, row_index);
                let mut cells = Vec::with_capacity(row.len());
                for (column_index, cell) in row.iter().enumerate() {
                    let (content, column, vertical) = match cell {
                        Formula::Styled {
                            style: hints,
                            content,
                        } => {
                            if !hints.valid_for(content, false, true) {
                                return Err(LayoutError::InvalidOptions);
                            }
                            (content.as_ref(), hints.column_align, hints.row_align)
                        }
                        _ => (cell, None, None),
                    };
                    let node = build(
                        content,
                        fonts,
                        style,
                        budget,
                        depth + 1,
                        &child_path(&row_path, column_index),
                    )?;
                    // The cell's own alignments ride beside its node.
                    cells.push(table::Cell {
                        node,
                        column,
                        vertical,
                    });
                }
                let label = match table_style.labels.get(row_index) {
                    Some(Some(label)) => {
                        let (content, column, vertical) = match label {
                            Formula::Styled {
                                style: hints,
                                content,
                            } => {
                                if !hints.valid_for(content, false, true) {
                                    return Err(LayoutError::InvalidOptions);
                                }
                                (content.as_ref(), hints.column_align, hints.row_align)
                            }
                            _ => (label, None, None),
                        };
                        let node = build(
                            content,
                            fonts,
                            style,
                            budget,
                            depth + 1,
                            &child_path(&row_path, row.len()),
                        )?;
                        if mathjax {
                            Some(node)
                        } else {
                            // The default layout keeps the label as the
                            // row's first grid cell, as the conversion
                            // always carried it.
                            cells.insert(
                                0,
                                table::Cell {
                                    node,
                                    column,
                                    vertical,
                                },
                            );
                            None
                        }
                    }
                    _ => None,
                };
                built.push(cells);
                labels.push(label);
            }
            table::table(built, labels, table_style, fonts, style, math_display)
        }
    }
}
