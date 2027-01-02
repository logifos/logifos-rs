//! Scripts: a base with a raised superscript or lowered subscript, per
//! MathML Core section 3.4.1 with the OpenType MATH constants.

use super::baseline::{ink_ascent, ink_descent, lowered, raised};
use super::{LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::geometry::add;
use crate::mathjax;
use crate::{BoxTree, Kern, Point, StackItem};
use logifos_model::Formula;

pub(super) fn superscript<'a>(
    base: Node<'a>,
    script: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    script_fs: f64,
    base_info: MathjaxBase,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return mathjax_superscript(base, script, fonts, style, script_fs, base_info);
    }
    let Node {
        tree: script_tree,
        glyphs: script_glyphs,
        empty: script_empty,
        ..
    } = script;
    // The correction is the base's italic correction unless the base is a
    // largeop embellishment (whose correction is 0 here, as in the spec's
    // LargeOpItalicCorrection branch), and unless the design's script
    // toggle stops the inward movement.
    let correction = match fonts.design().scripts_italic_kerning() {
        Some(false) => 0.0,
        _ => base.italic,
    };
    let shift = super_shift(&base.tree, &script_tree, fonts, style)?;
    let placed = raised(script_tree, shift)?;
    scripted(
        base,
        script_glyphs,
        script_empty,
        correction,
        placed,
        fonts,
        style,
    )
}

pub(super) fn subscript<'a>(
    base: Node<'a>,
    script: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    script_fs: f64,
    base_info: MathjaxBase,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return mathjax_subscript(base, script, fonts, style, script_fs, base_info);
    }
    let Node {
        tree: script_tree,
        glyphs: script_glyphs,
        empty: script_empty,
        ..
    } = script;
    // A largeop base's correction is what shows outside the construct; no
    // largeop embellishment exists yet, so nothing is carried here.
    let correction = 0.0;
    let shift = sub_shift(&base.tree, &script_tree, fonts, style)?;
    let placed = lowered(script_tree, shift)?;
    scripted(
        base,
        script_glyphs,
        script_empty,
        correction,
        placed,
        fonts,
        style,
    )
}

/// Places the base, the correction kern, the re-baselined script and the
/// trailing script space on one baseline row.
#[allow(clippy::too_many_arguments)]
fn scripted<'a>(
    base: Node<'a>,
    script_glyphs: Vec<PlacedGlyph>,
    script_empty: bool,
    correction: f64,
    (script_tree, script_inner_y): (BoxTree, f64),
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    let space = fonts.math_constant_px(MathConstant::SpaceAfterScript, style.font_size_px)?;
    let tree = BoxTree::hbox(vec![
        StackItem::Box(base.tree),
        StackItem::Kern(Kern::new(correction)?),
        StackItem::Box(script_tree),
        StackItem::Kern(Kern::new(space)?),
    ])?;
    let base_offset = tree.children()[0].offset();
    let script_offset = tree.children()[1].offset();
    let mut glyphs = base.glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(base_offset)?;
    }
    let script_shift = Point::new(script_offset.x(), add(script_offset.y(), script_inner_y)?)?;
    for mut glyph in script_glyphs {
        glyph.origin = glyph.origin.translated(script_shift)?;
        glyphs.push(glyph);
    }
    Ok(Node {
        tree,
        glyphs,
        operator: base.operator,
        operator_font_size_px: base.operator_font_size_px,
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: correction,
        empty: base.empty && script_empty,
        right_space: base.right_space,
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

fn super_shift(
    base: &BoxTree,
    script: &BoxTree,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<f64, LayoutError> {
    let constant = if style.cramped {
        MathConstant::SuperscriptShiftUpCramped
    } else {
        MathConstant::SuperscriptShiftUp
    };
    let size = style.font_size_px;
    Ok(fonts
        .math_constant_px(constant, size)?
        .max(
            fonts.math_constant_px(MathConstant::SuperscriptBottomMin, size)? + ink_descent(script),
        )
        .max(
            ink_ascent(base)
                - fonts.math_constant_px(MathConstant::SuperscriptBaselineDropMax, size)?,
        ))
}

fn sub_shift(
    base: &BoxTree,
    script: &BoxTree,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<f64, LayoutError> {
    let size = style.font_size_px;
    Ok(fonts
        .math_constant_px(MathConstant::SubscriptShiftDown, size)?
        .max(ink_ascent(script) - fonts.math_constant_px(MathConstant::SubscriptTopMax, size)?)
        .max(
            fonts.math_constant_px(MathConstant::SubscriptBaselineDropMin, size)?
                + ink_descent(base),
        ))
}

/// One subscript/superscript pair; a missing script is an empty box.
pub(super) struct Pair<'a> {
    pub sub: Option<Node<'a>>,
    pub sup: Option<Node<'a>>,
}

struct Prepared {
    tree: BoxTree,
    glyphs: Vec<PlacedGlyph>,
    empty: bool,
}

impl Prepared {
    fn new(node: Option<Node<'_>>) -> Result<Self, LayoutError> {
        Ok(match node {
            Some(node) => Self {
                tree: node.tree,
                glyphs: node.glyphs,
                empty: node.empty,
            },
            None => Self {
                tree: BoxTree::space(crate::Metrics::new(0.0, 0.0, 0.0)?),
                glyphs: Vec::new(),
                empty: true,
            },
        })
    }
}

/// Which construct `multi` lays out: msubsup's single pair or
/// mmultiscripts's paired lists, which MathJax places differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ScriptsKind {
    SubSup,
    MultiScripts,
}

/// Core 3.4.1.4 and 3.4.3.1: msubsup and mmultiscripts. The shared shifts are
/// the maximum over the pairs, each adjusted for the sub/super gap.
#[allow(clippy::too_many_arguments)]
pub(super) fn multi<'a>(
    base: Node<'a>,
    post: Vec<Pair<'a>>,
    pre: Vec<Pair<'a>>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    sub_fs: f64,
    sup_fs: f64,
    base_info: MathjaxBase,
    kind: ScriptsKind,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return match kind {
            ScriptsKind::SubSup => {
                let pair = post.into_iter().next().unwrap_or(Pair {
                    sub: None,
                    sup: None,
                });
                mathjax_subsup(base, pair, fonts, style, sub_fs, sup_fs, base_info)
            }
            ScriptsKind::MultiScripts => {
                mathjax_multiscripts(base, post, pre, fonts, style, sub_fs, sup_fs, base_info)
            }
        };
    }
    let size = style.font_size_px;
    let space = fonts.math_constant_px(MathConstant::SpaceAfterScript, size)?;
    let gap_min = fonts.math_constant_px(MathConstant::SubSuperscriptGapMin, size)?;
    let max_with_sub =
        fonts.math_constant_px(MathConstant::SuperscriptBottomMaxWithSubscript, size)?;
    let prepare = |pairs: Vec<Pair<'a>>| -> Result<Vec<(Prepared, Prepared)>, LayoutError> {
        pairs
            .into_iter()
            .map(|p| Ok((Prepared::new(p.sub)?, Prepared::new(p.sup)?)))
            .collect()
    };
    let post = prepare(post)?;
    let pre = prepare(pre)?;
    let mut sub_max = 0.0f64;
    let mut sup_max = 0.0f64;
    for (sub, sup) in post.iter().chain(pre.iter()) {
        let mut up = super_shift(&base.tree, &sup.tree, fonts, style)?;
        let mut down = sub_shift(&base.tree, &sub.tree, fonts, style)?;
        let gap = (down - ink_ascent(&sub.tree)) + (up - ink_descent(&sup.tree));
        if gap < gap_min {
            let delta = max_with_sub - (up - ink_descent(&sup.tree));
            if delta > 0.0 {
                up += delta.min(gap_min - gap);
            }
            let gap = (down - ink_ascent(&sub.tree)) + (up - ink_descent(&sup.tree));
            let delta = gap_min - gap;
            if delta > 0.0 {
                down += delta;
            }
        }
        sub_max = sub_max.max(down);
        sup_max = sup_max.max(up);
    }
    let correction = match fonts.design().scripts_italic_kerning() {
        Some(false) => 0.0,
        _ => base.italic,
    };
    // The design's outward alignment matches the pair's outer edges: the
    // right edge of postscripts, the left edge of prescripts.
    let outward = fonts.design().scripts_align_outward() == Some(true);
    let mut all_empty = base.empty;
    // Glyphs and inner y per box item, in hbox order, with the source-order key.
    let mut items = Vec::new();
    let mut pieces: Vec<(Vec<PlacedGlyph>, f64, usize)> = Vec::new();
    // Source order: base, postscripts, prescripts.
    let post_keys: Vec<_> = (0..post.len()).map(|i| (1 + 2 * i, 2 + 2 * i)).collect();
    let pre_start = 1 + 2 * post.len();
    let pre_keys: Vec<_> = (0..pre.len())
        .map(|i| (pre_start + 2 * i, pre_start + 1 + 2 * i))
        .collect();
    for ((sub, sup), (sub_key, sup_key)) in pre.into_iter().zip(pre_keys) {
        all_empty &= sub.empty && sup.empty;
        let (sub_width, sup_width) = (sub.tree.metrics().width(), sup.tree.metrics().width());
        let pair = sub_width.max(sup_width);
        let (sub_tree, sub_y) = lowered(sub.tree, sub_max)?;
        let (sup_tree, sup_y) = raised(sup.tree, sup_max)?;
        // Default: both right edges ride the pair end, against the base;
        // outward: both start at the leading space.
        let (sub_start, sup_start) = if outward {
            (space, space)
        } else {
            (space + pair - sub_width, space + pair - sup_width)
        };
        items.push(StackItem::Kern(Kern::new(sub_start)?));
        items.push(StackItem::Box(sub_tree));
        pieces.push((sub.glyphs, sub_y, sub_key));
        items.push(StackItem::Kern(Kern::new(
            sup_start - sub_start - sub_width,
        )?));
        items.push(StackItem::Box(sup_tree));
        pieces.push((sup.glyphs, sup_y, sup_key));
        items.push(StackItem::Kern(Kern::new(
            space + pair - sup_start - sup_width,
        )?));
    }
    items.push(StackItem::Box(base.tree));
    pieces.push((base.glyphs, 0.0, 0));
    for ((sub, sup), (sub_key, sup_key)) in post.into_iter().zip(post_keys) {
        all_empty &= sub.empty && sup.empty;
        let (sub_width, sup_width) = (sub.tree.metrics().width(), sup.tree.metrics().width());
        let pair = sub_width.max(sup_width);
        let (sub_tree, sub_y) = lowered(sub.tree, sub_max)?;
        let (sup_tree, sup_y) = raised(sup.tree, sup_max)?;
        // Cursor moves relative to the pair start: by default the subscript
        // at 0 and the superscript at the italic correction; outward, both
        // right edges ride the pair width.
        let (sub_start, sup_start) = if outward {
            (pair - sub_width, pair - sup_width)
        } else {
            (0.0, correction)
        };
        items.push(StackItem::Kern(Kern::new(sub_start)?));
        items.push(StackItem::Box(sub_tree));
        pieces.push((sub.glyphs, sub_y, sub_key));
        items.push(StackItem::Kern(Kern::new(
            sup_start - sub_start - sub_width,
        )?));
        items.push(StackItem::Box(sup_tree));
        pieces.push((sup.glyphs, sup_y, sup_key));
        items.push(StackItem::Kern(Kern::new(
            pair + space - sup_start - sup_width,
        )?));
    }
    let tree = BoxTree::hbox(items)?;
    let mut placed: Vec<(usize, Vec<PlacedGlyph>)> = Vec::new();
    for ((mut glyphs, inner_y, key), child) in pieces.into_iter().zip(tree.children()) {
        let offset = Point::new(child.offset().x(), add(child.offset().y(), inner_y)?)?;
        for glyph in &mut glyphs {
            glyph.origin = glyph.origin.translated(offset)?;
        }
        placed.push((key, glyphs));
    }
    placed.sort_by_key(|(key, _)| *key);
    let operator = base
        .operator
        .filter(|text| !super::operator::is_fence(text));
    Ok(Node {
        tree,
        glyphs: placed.into_iter().flat_map(|(_, g)| g).collect(),
        operator,
        operator_font_size_px: operator.and(base.operator_font_size_px),
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty: all_empty,
        right_space: operator.and(base.right_space),
        max_size_percent: None,
        min_size_em: None,
        symmetric: None,
        operator_token: false,
        trailing_break: false,
        fence: false,
        trailing_class: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
    })
}

// ---------------------------------------------------------------------------
// The mathjax profile (rs#295): MathJax 4's script geometry, ported from
// CommonScriptbase.ts and CommonMsubsup.ts (getU, getV, getUVQ,
// getBaseWidth, getAdjustedIc, getOffset, appendScripts) and the
// mmultiscripts wrapper. Lengths are MathJax's font parameters in em
// (`crate::mathjax`); a token wrapper's bbox width includes its trailing
// italic correction, and a scripted wrapper carries no ic of its own.

/// MathJax's classification of a scripted base (CommonScriptbase).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct MathjaxBase {
    /// `isCharBase`: a single-character mi, mn or mo token.
    pub is_char: bool,
    /// The base child is MathJax's `mi` token, whose TeX class the script
    /// wrapper copies (`MmlMsubsup.setTeXclass`): a `Formula::Symbol`
    /// directly, a styled one (its retained-element attributes), or the
    /// one-child row the wire decode makes of a bare `<mi>` function name
    /// (`Math::Function::Sin` → a row around the name Symbol). A MathML
    /// `<mrow>` around an `<mi>` decodes one row deeper and is not an mi.
    pub mi: bool,
    /// `autoOP`: the mi's multi-character alphanumeric name is an operator
    /// atom whose class turns Ord before a Bin or Rel.
    pub auto_op: bool,
    /// `baseCharZero`'s condition: a char base that is not a large
    /// operator.
    pub char_zero: bool,
    /// The base core is a token; its italic correction is the wrapper's ic.
    /// A composite base carries none.
    pub core_token: bool,
    /// The base is laid out as the display large-operator variant, whose
    /// italic correction comes from the large-operator table.
    pub largeop_display: bool,
}

/// Unwraps singleton wrappers the way CommonScriptbase.getBaseCore does.
pub(super) fn core_of(formula: &Formula) -> &Formula {
    let mut core = formula;
    loop {
        core = match core {
            Formula::Styled { content, .. } => content,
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
            _ => return core,
        };
    }
}

/// Classifies a scripted base formula for the mathjax profile.
pub(super) fn mathjax_base(
    formula: &Formula,
    style: ResolvedStyle,
    fonts: &mut FontProvider,
) -> MathjaxBase {
    // MathJax's `Ws.setTeXclass` copies an `mi` base's class into the
    // script wrapper; only a direct `mi` token (not an mrow or mstyle
    // around one) takes that branch.
    let mi = mi_text(formula).is_some();
    match core_of(formula) {
        Formula::Symbol(text) => {
            let single = logifos_model::collapse_token_text(text).chars().count() == 1;
            MathjaxBase {
                is_char: single,
                mi,
                auto_op: mi && super::auto_op(text, style),
                char_zero: single,
                core_token: true,
                largeop_display: false,
            }
        }
        // An mtext is not an isCharBase token in MathJax: its wrapper
        // carries no italic correction or skew into accent/script geometry.
        Formula::Text(_) => MathjaxBase::default(),
        Formula::Operator(text) => {
            let single = logifos_model::collapse_token_text(text).chars().count() == 1;
            let large = super::operator::large(text);
            let grow = fonts.design().big_operator_grow().unwrap_or(true);
            MathjaxBase {
                is_char: single,
                mi: false,
                auto_op: false,
                char_zero: single && !large,
                core_token: true,
                largeop_display: single && style.display && grow && large,
            }
        }
        _ => MathjaxBase::default(),
    }
}

pub(super) fn mj_width(node: &Node<'_>) -> f64 {
    node.tree.metrics().width() + node.italic
}

/// MathJax's `getBaseIc`: the core token's MathJax italic correction
/// (the wrapper bbox's ic), read from the base glyph rather than the width
/// addition, which is zero for the characters whose advance already carries
/// the ic.
pub(super) fn mj_base_ic(base: &Node<'_>, info: MathjaxBase) -> f64 {
    if !info.core_token {
        return 0.0;
    }
    let Some(glyph) = base.glyphs.last() else {
        return 0.0;
    };
    let em = if info.largeop_display {
        crate::italic_correction_em_largeop(glyph.character)
    } else {
        crate::italic_correction_em(glyph.character)
    };
    em * glyph.font_size_px
}

fn mj_adjusted_ic(base_ic: f64, fs: f64) -> f64 {
    if base_ic != 0.0 {
        1.05 * base_ic + 0.05 * fs
    } else {
        0.0
    }
}

fn mj_char_zero(info: MathjaxBase, value: f64) -> f64 {
    if info.char_zero {
        0.0
    } else {
        value
    }
}

/// MathJax's getU: the superscript shift of a scripted base.
fn mj_sup_shift(
    base_h: f64,
    script_d: f64,
    info: MathjaxBase,
    script_fs: f64,
    fs: f64,
    style: ResolvedStyle,
) -> f64 {
    let p = if style.prime {
        mathjax::SUP3
    } else if style.display {
        mathjax::SUP1
    } else {
        mathjax::SUP2
    };
    mj_char_zero(info, base_h - mathjax::SUP_DROP * script_fs)
        .max(p * fs)
        .max(script_d + 0.25 * mathjax::X_HEIGHT * fs)
}

/// MathJax's getV: the subscript shift of a scripted base.
fn mj_sub_shift(base_d: f64, script_h: f64, info: MathjaxBase, script_fs: f64, fs: f64) -> f64 {
    mj_char_zero(info, base_d + mathjax::SUB_DROP * script_fs)
        .max(mathjax::SUB1 * fs)
        .max(script_h - 0.8 * mathjax::X_HEIGHT * fs)
}

struct Placement {
    x: f64,
    tree: BoxTree,
    inner_y: f64,
    glyphs: Vec<PlacedGlyph>,
}

/// MathJax's `MmlMsubsup.setTeXclass`: the script wrapper copies its base
/// child's TeX class only when the base is an `mi` token or an embellished
/// operator; a row, mstyle or other wrapper around an `mi` leaves the
/// wrapper Ord. An operator base's carried text still decides the scripted
/// operator's class in the row (rs#357). A scripted `mi` function name
/// (`sin^2`) keeps its operator class and `autoOP` flag, so it takes the
/// thin space before the next operand and turns Ord before a Bin or Rel.
fn script_class<'a>(
    base: &Node<'a>,
    info: MathjaxBase,
) -> (Option<&'a str>, crate::layout::TexClass, bool) {
    match base.operator {
        Some(_) => (base.operator, base.tex_class, base.auto_op),
        None if info.mi => (
            None,
            if info.auto_op {
                crate::layout::TexClass::Op
            } else {
                crate::layout::TexClass::Ord
            },
            info.auto_op,
        ),
        None => (None, crate::layout::TexClass::Ord, false),
    }
}

/// The base's text when the base is MathJax's `mi` token: a direct Symbol, a
/// styled Symbol, or the one-child row the wire decode makes of a bare
/// `<mi>` function name (`Math::Function::Sin`).
fn mi_text(formula: &Formula) -> Option<&str> {
    match formula {
        Formula::Symbol(text) => Some(text.as_str()),
        Formula::Styled { content, .. } => mi_text(content),
        Formula::Sequence(children) => match children.as_slice() {
            [Formula::Symbol(text)] => Some(text.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// Places the base at `base_x` and each script at its x, baseline-shifting
/// through the existing raised/lowered wrappers, in one hbox of exactly
/// `total_width`.
#[allow(clippy::too_many_arguments)]
fn compose<'a>(
    base: Node<'a>,
    base_x: f64,
    placements: Vec<Placement>,
    total_width: f64,
    operator: Option<&'a str>,
    tex_class: crate::layout::TexClass,
    auto_op: bool,
    operator_font_size_px: Option<f64>,
    right_space: Option<f64>,
    empty: bool,
) -> Result<Node<'a>, LayoutError> {
    let Node {
        tree: base_tree,
        glyphs: base_glyphs,
        ..
    } = base;
    let base_w = base_tree.metrics().width();
    let count = placements.len();
    let mut script_x = Vec::with_capacity(count);
    let mut script_w = Vec::with_capacity(count);
    let mut script_trees: Vec<Option<BoxTree>> = Vec::with_capacity(count);
    let mut script_glyphs: Vec<Option<Vec<PlacedGlyph>>> = Vec::with_capacity(count);
    let mut script_inner = Vec::with_capacity(count);
    for placement in placements {
        script_x.push(placement.x);
        script_w.push(placement.tree.metrics().width());
        script_trees.push(Some(placement.tree));
        script_glyphs.push(Some(placement.glyphs));
        script_inner.push(placement.inner_y);
    }
    let mut order: Vec<(f64, Option<usize>)> = Vec::with_capacity(count + 1);
    order.push((base_x, None));
    for (index, x) in script_x.iter().enumerate() {
        order.push((*x, Some(index)));
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut items = Vec::with_capacity(order.len() * 2 + 1);
    let mut cursor = 0.0;
    let mut base_tree = Some(base_tree);
    for (x, which) in &order {
        items.push(StackItem::Kern(Kern::new(x - cursor)?));
        let (tree, width) = match which {
            None => (base_tree.take().expect("base placed once"), base_w),
            Some(index) => (
                script_trees[*index].take().expect("script placed once"),
                script_w[*index],
            ),
        };
        items.push(StackItem::Box(tree));
        cursor = x + width;
    }
    items.push(StackItem::Kern(Kern::new(total_width - cursor)?));
    let tree = BoxTree::hbox(items)?;
    let mut base_glyphs = Some(base_glyphs);
    let mut glyphs = Vec::new();
    for ((_, which), child) in order.iter().zip(tree.children()) {
        let offset = child.offset();
        match which {
            None => {
                for mut glyph in base_glyphs.take().expect("base placed once") {
                    glyph.origin = glyph.origin.translated(offset)?;
                    glyphs.push(glyph);
                }
            }
            Some(index) => {
                let shift = Point::new(offset.x(), add(offset.y(), script_inner[*index])?)?;
                for mut glyph in script_glyphs[*index].take().unwrap_or_default() {
                    glyph.origin = glyph.origin.translated(shift)?;
                    glyphs.push(glyph);
                }
            }
        }
    }
    Ok(Node {
        tree,
        glyphs,
        operator,
        operator_font_size_px,
        tex_class,
        auto_op,
        italic: 0.0,
        empty,
        right_space,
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

/// A script child's box and metrics; a missing script is a zero box.
struct ScriptPart {
    tree: BoxTree,
    glyphs: Vec<PlacedGlyph>,
    empty: bool,
    w: f64,
    h: f64,
    d: f64,
}

fn script_part(node: Option<Node<'_>>) -> Result<ScriptPart, LayoutError> {
    match node {
        Some(node) => {
            let metrics = node.tree.metrics();
            Ok(ScriptPart {
                w: metrics.width(),
                h: metrics.height(),
                d: metrics.depth(),
                tree: node.tree,
                glyphs: node.glyphs,
                empty: node.empty,
            })
        }
        None => Ok(ScriptPart {
            w: 0.0,
            h: 0.0,
            d: 0.0,
            tree: BoxTree::space(crate::Metrics::new(0.0, 0.0, 0.0)?),
            glyphs: Vec::new(),
            empty: true,
        }),
    }
}

fn mathjax_superscript<'a>(
    base: Node<'a>,
    script: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    script_fs: f64,
    info: MathjaxBase,
) -> Result<Node<'a>, LayoutError> {
    let fs = style.font_size_px;
    let base_metrics = base.tree.metrics();
    let base_ic = mj_base_ic(&base, info);
    // CommonMsup.getOffset (baseRemoveIc false) and getBaseWidth.
    let w = mj_width(&base) + mathjax::EXTRA_IC * fs;
    let offset = mj_adjusted_ic(base_ic, fs) - base_ic;
    let script_x = w + offset;
    let script_metrics = script.tree.metrics();
    let u = mj_sup_shift(
        base_metrics.height(),
        script_metrics.depth(),
        info,
        script_fs,
        fs,
        style,
    );
    let space = fonts.math_constant_px(MathConstant::SpaceAfterScript, fs)?;
    let total = (script_x + script_metrics.width()).max(mj_width(&base)) + space;
    let empty = base.empty && script.empty;
    let (operator, tex_class, auto_op) = script_class(&base, info);
    let operator_font_size_px = operator.and(base.operator_font_size_px);
    let right_space = operator.and(base.right_space);
    let (tree, inner_y) = raised(script.tree, u)?;
    compose(
        base,
        0.0,
        vec![Placement {
            x: script_x,
            tree,
            inner_y,
            glyphs: script.glyphs,
        }],
        total,
        operator,
        tex_class,
        auto_op,
        operator_font_size_px,
        right_space,
        empty,
    )
}

fn mathjax_subscript<'a>(
    base: Node<'a>,
    script: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    script_fs: f64,
    info: MathjaxBase,
) -> Result<Node<'a>, LayoutError> {
    let fs = style.font_size_px;
    let base_metrics = base.tree.metrics();
    let base_ic = mj_base_ic(&base, info);
    // CommonMsub: getBaseWidth removes the base ic and adds extra_ic; the
    // script starts at the char base's column or after the adjusted ic.
    let w = mj_width(&base) - base_ic + mathjax::EXTRA_IC * fs;
    let offset = if info.is_char {
        0.0
    } else {
        mj_adjusted_ic(base_ic, fs)
    };
    let script_x = w + offset;
    let script_metrics = script.tree.metrics();
    let v = mj_sub_shift(
        base_metrics.depth(),
        script_metrics.height(),
        info,
        script_fs,
        fs,
    );
    let space = fonts.math_constant_px(MathConstant::SpaceAfterScript, fs)?;
    let total = (script_x + script_metrics.width()).max(mj_width(&base)) + space;
    let empty = base.empty && script.empty;
    let (operator, tex_class, auto_op) = script_class(&base, info);
    let operator_font_size_px = operator.and(base.operator_font_size_px);
    let right_space = operator.and(base.right_space);
    let (tree, inner_y) = lowered(script.tree, v)?;
    compose(
        base,
        0.0,
        vec![Placement {
            x: script_x,
            tree,
            inner_y,
            glyphs: script.glyphs,
        }],
        total,
        operator,
        tex_class,
        auto_op,
        operator_font_size_px,
        right_space,
        empty,
    )
}

fn mathjax_subsup<'a>(
    base: Node<'a>,
    pair: Pair<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    sub_fs: f64,
    sup_fs: f64,
    info: MathjaxBase,
) -> Result<Node<'a>, LayoutError> {
    let fs = style.font_size_px;
    let base_metrics = base.tree.metrics();
    let base_ic = mj_base_ic(&base, info);
    let w = mj_width(&base) - base_ic + mathjax::EXTRA_IC * fs;
    let adjusted = mj_adjusted_ic(base_ic, fs);
    let sub_x = w + if info.is_char { 0.0 } else { adjusted };
    let sup_x = w + adjusted;
    let sub = script_part(pair.sub)?;
    let sup = script_part(pair.sup)?;
    let mut u = mj_sup_shift(base_metrics.height(), sup.d, info, sup_fs, fs, style);
    let drop = mj_char_zero(info, base_metrics.depth() + mathjax::SUB_DROP * sub_fs);
    let mut v = drop.max(mathjax::SUB2 * fs);
    let t = 3.0 * mathjax::RULE_THICKNESS * fs;
    let q = u - sup.d - (sub.h - v);
    if q < t {
        v += t - q;
        let p = 0.8 * mathjax::X_HEIGHT * fs - (u - sup.d);
        if p > 0.0 {
            u += p;
            v -= p;
        }
    }
    let space = fonts.math_constant_px(MathConstant::SpaceAfterScript, fs)?;
    let total = (sub_x + sub.w).max(sup_x + sup.w).max(mj_width(&base)) + space;
    let empty = base.empty && sub.empty && sup.empty;
    let (operator, tex_class, auto_op) = script_class(&base, info);
    let operator = operator.filter(|text| !super::operator::is_fence(text));
    let operator_font_size_px = operator.and(base.operator_font_size_px);
    let right_space = operator.and(base.right_space);
    let (sub_tree, sub_inner) = lowered(sub.tree, v)?;
    let (sup_tree, sup_inner) = raised(sup.tree, u)?;
    compose(
        base,
        0.0,
        vec![
            Placement {
                x: sub_x,
                tree: sub_tree,
                inner_y: sub_inner,
                glyphs: sub.glyphs,
            },
            Placement {
                x: sup_x,
                tree: sup_tree,
                inner_y: sup_inner,
                glyphs: sup.glyphs,
            },
        ],
        total,
        operator,
        tex_class,
        auto_op,
        operator_font_size_px,
        right_space,
        empty,
    )
}

#[allow(clippy::too_many_arguments)]
fn mathjax_multiscripts<'a>(
    base: Node<'a>,
    post: Vec<Pair<'a>>,
    pre: Vec<Pair<'a>>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    _sub_fs: f64,
    sup_fs: f64,
    info: MathjaxBase,
) -> Result<Node<'a>, LayoutError> {
    let fs = style.font_size_px;
    let base_metrics = base.tree.metrics();
    struct PreparedPair {
        sub: ScriptPart,
        sup: ScriptPart,
        pair_w: f64,
    }
    let prepare = |pairs: Vec<Pair<'a>>| -> Result<Vec<PreparedPair>, LayoutError> {
        let mut out = Vec::with_capacity(pairs.len());
        for pair in pairs {
            let sub = script_part(pair.sub)?;
            let sup = script_part(pair.sup)?;
            let pair_w = sub.w.max(sup.w);
            out.push(PreparedPair { sub, sup, pair_w });
        }
        Ok(out)
    };
    let post_pairs = prepare(post)?;
    let pre_pairs = prepare(pre)?;
    let aggregate = |pairs: &[PreparedPair]| -> (f64, f64, f64) {
        let mut w = 0.0;
        let mut sub_h = 0.0f64;
        let mut sup_d = 0.0f64;
        for pair in pairs {
            w += pair.pair_w;
            sub_h = sub_h.max(pair.sub.h);
            sup_d = sup_d.max(pair.sup.d);
        }
        (w, sub_h, sup_d)
    };
    let (post_w, post_sub_h, post_sup_d) = aggregate(&post_pairs);
    let (pre_w, pre_sub_h, pre_sup_d) = aggregate(&pre_pairs);
    let subbox_w = post_w.max(pre_w);
    let subbox_h = post_sub_h.max(pre_sub_h);
    let supbox_d = post_sup_d.max(pre_sup_d);
    // getU reads the first superscript child's wrapper bbox.
    let first_sup_d = post_pairs
        .first()
        .map(|pair| pair.sup.d)
        .unwrap_or_else(|| pre_pairs.first().map(|pair| pair.sup.d).unwrap_or(0.0));
    let u0 = mj_sup_shift(base_metrics.height(), first_sup_d, info, sup_fs, fs, style);
    let (u, v) = if subbox_w == 0.0 {
        // No script pair carries width: getU only, nothing below.
        (u0, 0.0)
    } else {
        // CommonMsubsup.getUVQ over the combined pre/post boxes (rscale 1).
        let drop = mj_char_zero(info, base_metrics.depth() + mathjax::SUB_DROP * fs);
        let mut v = drop.max(mathjax::SUB2 * fs);
        let mut u = u0;
        let t = 3.0 * mathjax::RULE_THICKNESS * fs;
        let q = u - supbox_d - (subbox_h - v);
        if q < t {
            v += t - q;
            let p = 0.8 * mathjax::X_HEIGHT * fs - (u - supbox_d);
            if p > 0.0 {
                u += p;
                v -= p;
            }
        }
        (u, v)
    };
    let space = fonts.math_constant_px(MathConstant::SpaceAfterScript, fs)?;
    let base_w = mj_width(&base);
    let has_post = !post_pairs.is_empty();
    let mut placements = Vec::new();
    let mut all_empty = base.empty;
    let mut cursor = if pre_pairs.is_empty() { 0.0 } else { space };
    for pair in pre_pairs {
        // Prescripts align right within their pair width (`scriptalign`
        // default `right left`).
        all_empty &= pair.sub.empty && pair.sup.empty;
        let sub_x = cursor + (pair.pair_w - pair.sub.w);
        let sup_x = cursor + (pair.pair_w - pair.sup.w);
        let (sub_tree, sub_inner) = lowered(pair.sub.tree, v)?;
        placements.push(Placement {
            x: sub_x,
            tree: sub_tree,
            inner_y: sub_inner,
            glyphs: pair.sub.glyphs,
        });
        let (sup_tree, sup_inner) = raised(pair.sup.tree, u)?;
        placements.push(Placement {
            x: sup_x,
            tree: sup_tree,
            inner_y: sup_inner,
            glyphs: pair.sup.glyphs,
        });
        cursor += pair.pair_w;
    }
    let base_x = cursor;
    cursor = base_x + base_w;
    for pair in post_pairs {
        // Postscripts align left within their pair width.
        all_empty &= pair.sub.empty && pair.sup.empty;
        let (sub_tree, sub_inner) = lowered(pair.sub.tree, v)?;
        placements.push(Placement {
            x: cursor,
            tree: sub_tree,
            inner_y: sub_inner,
            glyphs: pair.sub.glyphs,
        });
        let (sup_tree, sup_inner) = raised(pair.sup.tree, u)?;
        placements.push(Placement {
            x: cursor,
            tree: sup_tree,
            inner_y: sup_inner,
            glyphs: pair.sup.glyphs,
        });
        cursor += pair.pair_w;
    }
    let total = if has_post { cursor + space } else { cursor };
    let (operator, tex_class, auto_op) = script_class(&base, info);
    let operator = operator.filter(|text| !super::operator::is_fence(text));
    let operator_font_size_px = operator.and(base.operator_font_size_px);
    let right_space = operator.and(base.right_space);
    compose(
        base,
        base_x,
        placements,
        total,
        operator,
        tex_class,
        auto_op,
        operator_font_size_px,
        right_space,
        all_empty,
    )
}
