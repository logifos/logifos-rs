//! Fractions: a centered numerator and denominator around an axis-aligned
//! rule, per MathML Core section 4.2 with the OpenType MATH constants.
//! The bevelled spelling (MathML 3) lays the children on a diagonal with
//! the font's solidus as the divider.

use super::baseline::{lowered, raised};
use super::{node_path, LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::geometry::add;
use crate::{BoxTree, Kern, Point, StackItem};

/// The rule thickness, shifts and minimum gaps for this call, in CSS pixels.
struct Metrics {
    rule: f64,
    numerator_shift: f64,
    denominator_shift: f64,
    numerator_gap: f64,
    denominator_gap: f64,
}

pub(super) fn fraction<'a>(
    numerator: Node<'a>,
    denominator: Node<'a>,
    numerator_align: Option<logifos_model::ColumnAlign>,
    denominator_align: Option<logifos_model::ColumnAlign>,
    rule: Option<logifos_model::FractionRule>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    fraction_with_bar(
        numerator,
        denominator,
        numerator_align,
        denominator_align,
        rule,
        fonts,
        style,
        true,
    )
}

/// The fraction builder behind both rules: a barless fraction lays its
/// children out exactly like a fraction's, without the rule item.
#[allow(clippy::too_many_arguments)]
pub(super) fn fraction_with_bar<'a>(
    numerator: Node<'a>,
    denominator: Node<'a>,
    numerator_align: Option<logifos_model::ColumnAlign>,
    denominator_align: Option<logifos_model::ColumnAlign>,
    rule: Option<logifos_model::FractionRule>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    bar: bool,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return mathjax_fraction(
            numerator,
            denominator,
            numerator_align,
            denominator_align,
            rule,
            fonts,
            style,
            bar,
        );
    }
    let metrics = Metrics::resolve(fonts, style)?;
    let numerator_tree = numerator.tree;
    let denominator_tree = denominator.tree;
    let (numerator_width, numerator_height, numerator_depth) = (
        numerator_tree.metrics().width(),
        numerator_tree.metrics().height(),
        numerator_tree.metrics().depth(),
    );
    let (denominator_width, denominator_height) = (
        denominator_tree.metrics().width(),
        denominator_tree.metrics().height(),
    );
    let width = numerator_width.max(denominator_width);
    // The rule keeps at least the minimum gap to each child's ink; the shift
    // grows when the child's far side would come closer than that.
    let rule = if bar { metrics.rule } else { 0.0 };
    let shift_up = metrics
        .numerator_shift
        .max(numerator_depth + rule / 2.0 + metrics.numerator_gap);
    let shift_down = metrics
        .denominator_shift
        .max(denominator_height + rule / 2.0 + metrics.denominator_gap);

    let numerator_gap_kern = shift_up - numerator_depth - rule / 2.0;
    let denominator_gap_kern = shift_down - denominator_height - rule / 2.0;
    let numerator_top = aligned(numerator_tree, width, numerator_align)?;
    let denominator_top = aligned(denominator_tree, width, denominator_align)?;
    let denominator_offset = Point::new(
        aligned_offset(denominator_width, width, denominator_align),
        numerator_height + numerator_depth + numerator_gap_kern + rule + denominator_gap_kern,
    )?;
    let baseline = numerator_height + shift_up;
    let mut items = vec![
        StackItem::Box(numerator_top),
        StackItem::Kern(Kern::new(numerator_gap_kern)?),
    ];
    if bar {
        let rule = crate::Metrics::new(width, metrics.rule, 0.0)?;
        items.push(StackItem::Box(match style.color {
            Some(color) => BoxTree::colored_rule(rule, color)?,
            None => BoxTree::rule(width, metrics.rule, 0.0)?,
        }));
    }
    items.push(StackItem::Kern(Kern::new(denominator_gap_kern)?));
    items.push(StackItem::Box(denominator_top));
    let tree = BoxTree::vbox(items, baseline)?;

    let mut glyphs = numerator.glyphs;
    let offset = Point::new(aligned_offset(numerator_width, width, numerator_align), 0.0)?;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(offset)?;
    }
    for mut glyph in denominator.glyphs {
        glyph.origin = glyph.origin.translated(denominator_offset)?;
        glyphs.push(glyph);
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

/// The bevelled fraction: the numerator sits raised and the denominator
/// lowered on the row baseline, with the font's solidus between them and
/// no operator spacing (the construct owns the arrangement). MathML Core
/// dropped the attribute, so the shifts are the inline fraction constants.
pub(super) fn bevelled<'a>(
    numerator: Node<'a>,
    denominator: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    // The divider matches the compact children's size, not the row's.
    let child_size = style
        .raise(fonts, u8::from(!style.display), style.cramped)?
        .font_size_px;
    let up = fonts.math_constant_px(MathConstant::FractionNumeratorShiftUp, child_size)?;
    let down = fonts.math_constant_px(MathConstant::FractionDenominatorShiftDown, child_size)?;
    let measured = fonts.measure('/', child_size)?;
    let divider_metrics = measured.metrics;
    let divider = Node {
        tree: BoxTree::leaf(divider_metrics, measured.ink_bounds),
        glyphs: vec![PlacedGlyph {
            character: '/',
            glyph: measured.glyph,
            origin: Point::new(0.0, divider_metrics.baseline())?,
            font_size_px: child_size,
            color: style.color,
            node: node_path(path),
        }],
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
    };
    let (numerator_tree, numerator_y) = raised(numerator.tree, up)?;
    let (denominator_tree, denominator_y) = lowered(denominator.tree, down)?;
    let tree = BoxTree::hbox(vec![
        StackItem::Box(numerator_tree),
        StackItem::Box(divider.tree),
        StackItem::Box(denominator_tree),
    ])?;
    let numerator_offset = tree.children()[0].offset();
    let divider_offset = tree.children()[1].offset();
    let denominator_offset = tree.children()[2].offset();
    let mut glyphs = numerator.glyphs;
    let shift = Point::new(
        numerator_offset.x(),
        add(numerator_offset.y(), numerator_y)?,
    )?;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(shift)?;
    }
    let mut glyphs = {
        let mut divider_glyphs = divider.glyphs;
        for glyph in &mut divider_glyphs {
            glyph.origin = glyph.origin.translated(divider_offset)?;
        }
        glyphs.extend(divider_glyphs);
        glyphs
    };
    let shift = Point::new(
        denominator_offset.x(),
        add(denominator_offset.y(), denominator_y)?,
    )?;
    for mut glyph in denominator.glyphs {
        glyph.origin = glyph.origin.translated(shift)?;
        glyphs.push(glyph);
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

impl Metrics {
    /// Display style applies at script level zero; the display variants of
    /// the shifts and gaps are the block-form values.
    fn resolve(fonts: &mut FontProvider, style: ResolvedStyle) -> Result<Self, LayoutError> {
        let size = style.font_size_px;
        let display = style.display;
        let (numerator_shift, denominator_shift, numerator_gap, denominator_gap) = if display {
            (
                MathConstant::FractionNumeratorDisplayStyleShiftUp,
                MathConstant::FractionDenominatorDisplayStyleShiftDown,
                MathConstant::FractionNumDisplayStyleGapMin,
                MathConstant::FractionDenomDisplayStyleGapMin,
            )
        } else {
            (
                MathConstant::FractionNumeratorShiftUp,
                MathConstant::FractionDenominatorShiftDown,
                MathConstant::FractionNumeratorGapMin,
                MathConstant::FractionDenominatorGapMin,
            )
        };
        let rule = fonts.math_constant_px(MathConstant::FractionRuleThickness, size)?;
        Ok(Self {
            rule,
            numerator_shift: fonts.math_constant_px(numerator_shift, size)?,
            denominator_shift: fonts.math_constant_px(denominator_shift, size)?,
            numerator_gap: fonts.math_constant_px(numerator_gap, size)?,
            denominator_gap: fonts.math_constant_px(denominator_gap, size)?,
        })
    }
}

/// Wraps the child so it is horizontally centered in `width`: its glyphs and
/// its own width are unchanged, its left edge moves to the pad.
pub(super) fn centered(tree: BoxTree, width: f64) -> Result<BoxTree, crate::GeometryError> {
    let pad = (width - tree.metrics().width()) / 2.0;
    BoxTree::hbox(vec![
        StackItem::Kern(Kern::new(pad)?),
        StackItem::Box(tree),
        StackItem::Kern(Kern::new(pad)?),
    ])
}

/// The leading pad an aligned fraction child takes inside the fraction's
/// grid width.
fn aligned_offset(child_width: f64, width: f64, align: Option<logifos_model::ColumnAlign>) -> f64 {
    match align {
        Some(logifos_model::ColumnAlign::Left) => 0.0,
        Some(logifos_model::ColumnAlign::Right) => width - child_width,
        None | Some(logifos_model::ColumnAlign::Center) => (width - child_width) / 2.0,
    }
}

/// Places a fraction child on the grid width per its numalign/denomalign;
/// the absent attribute centers, Core's default.
fn aligned(
    tree: BoxTree,
    width: f64,
    align: Option<logifos_model::ColumnAlign>,
) -> Result<BoxTree, crate::GeometryError> {
    let child_width = tree.metrics().width();
    let pad = aligned_offset(child_width, width, align);
    BoxTree::hbox(vec![
        StackItem::Kern(Kern::new(pad)?),
        StackItem::Box(tree),
        StackItem::Kern(Kern::new(width - child_width - pad)?),
    ])
}

/// The authored `linethickness` in CSS pixels at the fraction's own size:
/// MathJax's `length2em(linethickness, .06)` — the named thin/medium/thick
/// factors of the rule thickness (STIX Two Math's 0.068 em), a length
/// (relative units at the fraction's size, the absolute CSS units at the
/// call's root size), or a unitless multiple of the 0.06 em fallback.
fn mathjax_rule_px(rule: logifos_model::FractionRule, local_px: f64, root_px: f64) -> f64 {
    use logifos_model::FractionRule;
    const FALLBACK_EM: f64 = 0.06;
    match rule {
        FractionRule::Named(kind) => kind.multiplier() * crate::mathjax::RULE_THICKNESS * local_px,
        FractionRule::Multiple(value) => value * FALLBACK_EM * local_px,
        FractionRule::Length(length) => {
            crate::mathjax::length_px(&length, local_px, root_px, FALLBACK_EM)
        }
    }
}

/// MathJax 4's TeX fraction geometry (ts/output/common/Wrappers/mfrac.ts):
/// the numerator/denominator baselines sit `num1`/`num2` and
/// `denom1`/`denom2` from the baseline, cleared by 3.5 (display) or 1.5
/// (text) rule thicknesses around the axis; the rule is centred on the
/// axis, 0.25 em above the baseline; the box adds 0.12 em
/// (`nulldelimiterspace`) and 0.1 em padding on each side. A barless
/// fraction (atop) uses `num1`/`num3` and `denom1`/`denom2` with the 7/3
/// rule-thickness minimum separation.
#[allow(clippy::too_many_arguments)]
fn mathjax_fraction<'a>(
    numerator: Node<'a>,
    denominator: Node<'a>,
    numerator_align: Option<logifos_model::ColumnAlign>,
    denominator_align: Option<logifos_model::ColumnAlign>,
    rule: Option<logifos_model::FractionRule>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    bar: bool,
) -> Result<Node<'a>, LayoutError> {
    let size = style.font_size_px;
    let font_t = fonts.math_constant_px(MathConstant::FractionRuleThickness, size)?;
    // An authored rule thickness replaces the font's rule for a barred
    // fraction; a barless fraction (atop) never draws or measures by it
    // (MathJax's `getUVQ` keeps the font's `rule_thickness` whatever
    // `linethickness` says).
    let authored = if bar {
        rule.map(|rule| mathjax_rule_px(rule, size, style.base_font_size_px))
    } else {
        None
    };
    let t = authored.unwrap_or(font_t);
    // An authored zero thickness draws the atop shape: MathJax's
    // `0 === t ? makeAtop : makeFraction(t)`.
    let bar = bar && t != 0.0;
    let separation = if bar { t } else { font_t };
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, size)?;
    let display = style.display;
    let numerator_width = numerator.tree.metrics().width();
    let numerator_height = numerator.tree.metrics().height();
    let numerator_depth = numerator.tree.metrics().depth();
    let denominator_width = denominator.tree.metrics().width();
    let denominator_height = denominator.tree.metrics().height();
    let pad = 0.12 * size;
    let (shift_up, shift_down, width, margin) = if bar {
        let clearance = if display { 3.5 } else { 1.5 } * t;
        let numerator_shift = if display { 0.676 } else { 0.394 } * size;
        let denominator_shift = if display { 0.686 } else { 0.345 } * size;
        (
            (axis + clearance + numerator_depth).max(numerator_shift),
            (clearance - axis + denominator_height).max(denominator_shift),
            numerator_width.max(denominator_width) + 2.0 * pad + 0.2 * size,
            pad + 0.1 * size,
        )
    } else {
        let (mut u, mut v) = if display {
            (0.676 * size, 0.686 * size)
        } else {
            (0.444 * size, 0.345 * size)
        };
        let p = if display { 7.0 } else { 3.0 } * separation;
        let q = u - numerator_depth - (denominator_height - v);
        if q < p {
            u += (p - q) / 2.0;
            v += (p - q) / 2.0;
        }
        (
            u,
            v,
            numerator_width.max(denominator_width) + 2.0 * pad,
            pad,
        )
    };
    // The vbox's top is the numerator's top; the fraction baseline lies
    // `baseline` below it and the denominator baseline `shift_down` below
    // that.
    let baseline = numerator_height + shift_up;
    let denominator_top_y = baseline + shift_down - denominator_height;
    let num_x = mathjax_offset(numerator_width, width, margin, numerator_align);
    let den_x = mathjax_offset(denominator_width, width, margin, denominator_align);
    let numerator_top = aligned_box(numerator.tree, width, num_x, numerator_width)?;
    let denominator_top = aligned_box(denominator.tree, width, den_x, denominator_width)?;
    let mut items = vec![StackItem::Box(numerator_top)];
    // MathJax draws the rule rect with a signed height (`makeFraction`
    // passes `linethickness` through to the rect); a negative or zero
    // height paints nothing and the children sit at their computed offsets
    // (the negative clearance shifts them through the formulas above).
    if bar && t > 0.0 {
        let rule_top = baseline - axis - t / 2.0;
        items.push(StackItem::Kern(Kern::new(
            rule_top - (numerator_height + numerator_depth),
        )?));
        // MathJax's rule spans the children's own width plus its 0.1 em
        // padding only, inset by `nulldelimiterspace` on each side of the
        // fraction box (`makeFraction`: width L + 0.2, x = pad).
        let rule_width = width - 2.0 * pad;
        let rule = crate::Metrics::new(rule_width, t, 0.0)?;
        let bar_tree = match style.color {
            Some(color) => BoxTree::colored_rule(rule, color)?,
            None => BoxTree::rule(rule_width, t, 0.0)?,
        };
        let wrapped = BoxTree::hbox(vec![
            StackItem::Kern(Kern::new(pad)?),
            StackItem::Box(bar_tree),
            StackItem::Kern(Kern::new(pad)?),
        ])?;
        items.push(StackItem::Box(wrapped));
        let rule_bottom = baseline - axis + t / 2.0;
        items.push(StackItem::Kern(Kern::new(denominator_top_y - rule_bottom)?));
    } else {
        items.push(StackItem::Kern(Kern::new(
            denominator_top_y - (numerator_height + numerator_depth),
        )?));
    }
    items.push(StackItem::Box(denominator_top));
    let tree = BoxTree::vbox(items, baseline)?;
    let mut glyphs = numerator.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(num_x, 0.0)?)?;
    }
    for mut glyph in denominator.glyphs {
        glyph.origin = glyph
            .origin
            .translated(Point::new(den_x, denominator_top_y)?)?;
        glyphs.push(glyph);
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

fn mathjax_offset(
    child: f64,
    width: f64,
    margin: f64,
    align: Option<logifos_model::ColumnAlign>,
) -> f64 {
    match align {
        Some(logifos_model::ColumnAlign::Left) => margin,
        Some(logifos_model::ColumnAlign::Right) => width - child - margin,
        None | Some(logifos_model::ColumnAlign::Center) => (width - child) / 2.0,
    }
}

fn aligned_box(
    tree: BoxTree,
    width: f64,
    pad: f64,
    child: f64,
) -> Result<BoxTree, crate::GeometryError> {
    BoxTree::hbox(vec![
        StackItem::Kern(Kern::new(pad)?),
        StackItem::Box(tree),
        StackItem::Kern(Kern::new(width - child - pad)?),
    ])
}
