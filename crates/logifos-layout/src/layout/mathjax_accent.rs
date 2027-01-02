//! MathJax 4's accents and over/under scripts for the `mathjax` profile
//! (rs#300): the operator dictionary's accent and stretchy defaults and the
//! `defaultAccentMap` remap, CommonMover/CommonMunder/CommonMunderover's
//! vertical geometry (getOverKU, getUnderKV), getDelta/getDeltaW, and the
//! SVG mo wrapper's horizontal accent sizing (getStretchedVariant) and
//! stretch (stretchHorizontal / addExtH) over the OpenType MATH table's
//! horizontal variants and assembly parts.

use super::baseline::{ink_ascent, ink_descent};
use super::scripts::core_of;
use super::{LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::Direction;
use crate::font::{FontProvider, MeasuredGlyph, StretchConstruction};
use crate::mathjax::{DELIMITER_FACTOR, DELIMITER_SHORTFALL, RULE_THICKNESS};
use crate::mathjax_accents as tables;
use crate::{BoxTree, Metrics, Point};
use logifos_model::Formula;

/// `big_op_spacing1`: the minimum gap above a base for a non-accent over.
pub(super) const BIG_OP_SPACING1: f64 = 0.111;
/// `big_op_spacing2`: the minimum gap below a base for a non-accent under.
pub(super) const BIG_OP_SPACING2: f64 = 0.167;
/// `big_op_spacing3`: the over gap one script depth allows.
pub(super) const BIG_OP_SPACING3: f64 = 0.2;
/// `big_op_spacing4`: the under gap one script ascent allows.
pub(super) const BIG_OP_SPACING4: f64 = 0.6;
/// `big_op_spacing5`: the extra extent above an over or below an under.
pub(super) const BIG_OP_SPACING5: f64 = 0.1;
/// `separation_factor` (STIX Two Math package override).
pub(super) const SEPARATION_FACTOR: f64 = 1.5;
/// `separation_factor * rule_thickness`: the accent gap, in em.
pub(super) const ACCENT_GAP: f64 = RULE_THICKNESS * SEPARATION_FACTOR;
/// `extender_factor`: the stretch box's blend of `HDW` toward `hd`.
pub(super) const EXTENDER_FACTOR: f64 = 0.333;
/// `skewIcFactor`: the share of the base's italic correction a script
/// shifts by.
pub(super) const SKEW_IC_FACTOR: f64 = 0.75;

/// The effective accent decision for one over or under side.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Decision {
    /// MathJax's `accent` / `accentunder` attribute: explicit hint, else the
    /// script operator's dictionary default.
    pub accent: bool,
    /// The script token's source character.
    pub character: Option<char>,
    /// The `defaultAccentMap` remap of the character, when it applies.
    pub remapped: Option<char>,
    /// `isLineAbove` / `isLineBelow`: the horizontal bar U+2015.
    pub line: bool,
}

/// The character of a single-character operator or symbol formula.
pub(super) fn token_char(formula: &Formula) -> Option<char> {
    match core_of(formula) {
        Formula::Operator(text) | Formula::Symbol(text) | Formula::Text(text) => {
            let folded = logifos_model::collapse_token_text(text);
            let mut chars = folded.chars();
            match (chars.next(), chars.next()) {
                (Some(character), None) => Some(character),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Resolves one side's accent flag and glyph character: an explicit wire
/// hint wins; otherwise the operator dictionary's `accent` flag applies and
/// the character is remapped through `defaultAccentMap`.
pub(super) fn decide(formula: &Formula, hint: Option<bool>) -> Decision {
    let source = token_char(formula);
    let dictionary = source.is_some_and(tables::dictionary_accent);
    let accent = hint.unwrap_or(dictionary);
    let remapped = if accent && hint.is_none() {
        source.and_then(tables::remap_accent)
    } else {
        None
    };
    Decision {
        accent,
        character: source,
        remapped,
        line: source == Some('\u{2015}'),
    }
}

/// The mathjax-profile style of an over script: an accent keeps the base's
/// script level and size; a non-accent script takes the next level.
pub(super) fn over_script_style(
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    accent: bool,
) -> Result<ResolvedStyle, LayoutError> {
    if accent {
        Ok(style)
    } else {
        Ok(style.raise(fonts, 1, style.cramped)?)
    }
}

/// The mathjax-profile style of an under script: cramped, keeping the
/// base's level and size when it is a dictionary or explicit accent under.
pub(super) fn under_script_style(
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    accent: bool,
) -> Result<ResolvedStyle, LayoutError> {
    if accent {
        Ok(ResolvedStyle {
            cramped: true,
            ..style
        })
    } else {
        Ok(style.raise(fonts, 1, true)?)
    }
}

/// One shaped over or under script: the node, its MathJax outer bbox
/// (signed extents `h`/`d` and width `w` for getDeltaW), and the char
/// options `dx` and `sk`.
pub(super) struct AccentScript<'a> {
    pub node: Node<'a>,
    pub h: f64,
    pub d: f64,
    pub w: f64,
    pub dx: f64,
    pub sk: f64,
}

fn signed_extents(measured: &MeasuredGlyph) -> (f64, f64) {
    match measured.ink_bounds {
        Some(bounds) => {
            let baseline = measured.metrics.baseline();
            (
                baseline - bounds.origin().y(),
                bounds.origin().y() + bounds.height() - baseline,
            )
        }
        None => (measured.metrics.height(), -measured.metrics.depth()),
    }
}

/// Combines a spacing accent with the combining mark whose horizontal
/// variants the grading face carries (MathJax's STIX2 font data lists the
/// spacing and combining accents with identical size tables).
fn combining_fallback(character: char) -> Option<char> {
    match character {
        '\u{2c6}' => Some('\u{302}'),
        '\u{2dc}' => Some('\u{303}'),
        '\u{2c7}' => Some('\u{30c}'),
        '\u{2f7}' => Some('\u{330}'),
        _ => None,
    }
}

/// Replaces a single-glyph token node's glyph with the character's measured
/// glyph at the node's own size; returns whether it succeeded.
fn reglyph(
    node: &mut Node<'_>,
    character: char,
    fonts: &mut FontProvider,
) -> Result<bool, LayoutError> {
    if node.glyphs.len() != 1 {
        return Ok(false);
    }
    let fs = node.glyphs[0].font_size_px;
    let measured = match fonts.measure(character, fs) {
        Ok(measured) => measured,
        Err(_) => return Ok(false),
    };
    let origin_y = measured.metrics.baseline();
    let color = node.glyphs[0].color;
    let path = node.glyphs[0].node.clone();
    node.tree = BoxTree::leaf(measured.metrics, measured.ink_bounds);
    node.glyphs = vec![PlacedGlyph {
        character,
        glyph: measured.glyph.clone(),
        origin: Point::new(0.0, origin_y)?,
        font_size_px: fs,
        color,
        node: path,
    }];
    node.italic = measured.glyph.italics_correction_px;
    Ok(true)
}

/// The `mathaccent` property MathJax's `checkMathAccent` assigns: only a
/// direct over/under operator child (a token, whose attributes ride the same
/// node; a wrapper such as mrow, mpadded or mphantom blocks the assignment)
/// takes the property, keyed on its source character before the accent
/// remap (`→` is `mathaccentsWithWidth`, its remapped U+20D7 is a true
/// mathaccent).
pub(super) fn accent_property(formula: &Formula, decision: Decision) -> Option<bool> {
    let mut current = formula;
    while let Formula::Styled { content, .. } = current {
        current = content;
    }
    if !matches!(
        current,
        Formula::Operator(_) | Formula::Symbol(_) | Formula::Text(_)
    ) {
        return None;
    }
    decision
        .character
        .and_then(crate::mathjax_accents::mathaccent_property)
}

/// Shapes one over/under script for the mathjax profile: MathJax's
/// horizontal `stretchChildren` sizing on the source character's delimiter
/// data when the character is a stretchy dictionary accent (which bypasses
/// the accent remap, as `stretch.c` supplies the drawn character), the
/// `defaultAccentMap` remap otherwise, and the width zeroing of a
/// `mathaccent` character's mo bbox.
#[allow(clippy::too_many_arguments)]
pub(super) fn shape<'a>(
    mut node: Node<'a>,
    decision: Decision,
    property: Option<bool>,
    base_w: f64,
    fs: f64,
    fonts: &mut FontProvider,
) -> Result<AccentScript<'a>, LayoutError> {
    let Some(source) = decision.character else {
        return Ok(plain(node, None, fs));
    };
    // canStretch: the source operator's dictionary stretchy flag, unless an
    // authored stretchy=false fixed it.
    let stretchy = tables::dictionary_stretchy(source) && !node.stretchy_fixed;
    let source_delim = tables::horizontal_delimiter(source);
    let stretch_delimiter = stretchy
        && source_delim.is_some_and(|delim| !delim.sizes.is_empty() || delim.hdw.is_some());
    let mut character = node.glyphs.first().map_or(source, |glyph| glyph.character);
    let rewritten = if stretch_delimiter {
        // stretchChildren selects a delimiter variant of the source (or of
        // the delimiter's own `c` character) before the output remaps an
        // accent, so no defaultAccentMap rewrite happens here.
        source_delim.and_then(|delim| delim.default_char)
    } else {
        decision.remapped
    };
    if let Some(rewritten) = rewritten {
        if node.glyphs.len() == 1
            && node.glyphs[0].character != rewritten
            && !reglyph(&mut node, rewritten, fonts)?
        {
            return Ok(plain(node, None, fs));
        }
        character = rewritten;
    }
    if node.glyphs.len() != 1 || node.glyphs[0].character != character {
        return Ok(plain(node, None, fs));
    }
    let color = node.glyphs[0].color;
    let path = node.glyphs[0].node.clone();
    let Some(delim) = tables::horizontal_delimiter(character) else {
        return fixed_variant(
            node, character, None, false, 0, property, fs, color, path, fonts,
        );
    };
    if !stretchy || (delim.sizes.is_empty() && delim.hdw.is_none()) {
        return fixed_variant(
            node, character, None, false, 0, property, fs, color, path, fonts,
        );
    }
    let c_em = base_w / fs;
    let mathaccent = property == Some(true);
    let a_em = if mathaccent {
        (c_em / DELIMITER_FACTOR).min(c_em + DELIMITER_SHORTFALL)
    } else {
        (c_em * DELIMITER_FACTOR).max(c_em - DELIMITER_SHORTFALL)
    };
    let resolved_default = delim.default_char.unwrap_or(character);
    let direct = fonts.stretch_construction(resolved_default, Direction::Horizontal);
    let (construction, is_mapped) = match direct {
        Some(construction) => (Some(construction), false),
        None => match combining_fallback(resolved_default) {
            Some(combining) => match fonts.stretch_construction(combining, Direction::Horizontal) {
                Some(construction) => (Some(construction), true),
                None => (None, false),
            },
            None => (None, false),
        },
    };

    let mut chosen = None;
    for (index, size) in delim.sizes.iter().enumerate() {
        if *size >= a_em {
            let mut index = index;
            if mathaccent && index > 0 {
                index -= 1;
            }
            chosen = Some(index);
            break;
        }
    }
    if let Some(size_index) = chosen {
        return fixed_variant(
            node,
            character,
            construction.as_ref(),
            is_mapped,
            size_index,
            property,
            fs,
            color,
            path,
            fonts,
        );
    }
    // No fixed size reaches the target: stretch through the horizontal
    // assembly when the face provides one, else the largest fixed variant.
    if let Some(construction) = &construction {
        if construction.assembly.is_some() && !is_mapped {
            if let Some(script) = stretched(
                &node,
                character,
                &delim,
                construction,
                c_em,
                fs,
                color,
                path.clone(),
                fonts,
            )? {
                return Ok(script);
            }
        }
    }
    if let Some(last) = delim.sizes.len().checked_sub(1) {
        return fixed_variant(
            node,
            character,
            construction.as_ref(),
            is_mapped,
            last,
            property,
            fs,
            color,
            path,
            fonts,
        );
    }
    Ok(plain(node, Some(character), fs))
}

fn plain<'a>(node: Node<'a>, character: Option<char>, fs: f64) -> AccentScript<'a> {
    let tree_h = node.tree.metrics().height();
    let tree_d = node.tree.metrics().depth();
    let h = if tree_h > 0.0 {
        tree_h
    } else {
        ink_ascent(&node.tree)
    };
    let d = if tree_d > 0.0 {
        tree_d
    } else {
        ink_descent(&node.tree)
    };
    let w = node.tree.metrics().width() + node.italic;
    let (dx, sk) = match character {
        Some(c) => (tables::dx_em(c) * fs, tables::skew_em(c) * fs),
        None => (0.0, 0.0),
    };
    AccentScript {
        node,
        h,
        d,
        w,
        dx,
        sk,
    }
}

#[allow(clippy::too_many_arguments)]
fn fixed_variant<'a>(
    mut node: Node<'a>,
    character: char,
    construction: Option<&StretchConstruction>,
    is_mapped: bool,
    size_index: usize,
    property: Option<bool>,
    fs: f64,
    color: Option<logifos_model::MathColor>,
    path: Option<String>,
    fonts: &mut FontProvider,
) -> Result<AccentScript<'a>, LayoutError> {
    let measured = match construction {
        Some(construction)
            if !(is_mapped && size_index == 0) && !construction.variants.is_empty() =>
        {
            let index = size_index.min(construction.variants.len() - 1);
            let variant = construction.variants[index];
            fonts.measure_construction_part(construction, variant.glyph_id, fs)
        }
        _ => fonts.measure(character, fs),
    };
    let measured = match measured {
        Ok(measured) => measured,
        Err(_) => return Ok(plain(node, Some(character), fs)),
    };
    let width_px = measured.glyph.advance_px;
    let (h, d) = signed_extents(&measured);
    let mathaccent = property == Some(true);
    let offset_x = if mathaccent { -width_px / 2.0 } else { 0.0 };
    let baseline = measured.metrics.baseline();
    let height = measured.metrics.height();
    let depth = measured.metrics.depth();
    let glyph = PlacedGlyph {
        character,
        glyph: measured.glyph.clone(),
        origin: Point::new(offset_x, baseline)?,
        font_size_px: fs,
        color,
        node: path,
    };
    let leaf_metrics = Metrics::new(width_px, height, depth)?;
    let leaf = BoxTree::leaf(leaf_metrics, measured.ink_bounds);
    let tree = if mathaccent && offset_x != 0.0 {
        BoxTree::composed(
            crate::BoxKind::HBox,
            Metrics::new(0.0, height, depth)?,
            vec![crate::PositionedBox::place(
                Point::new(offset_x, 0.0)?,
                leaf,
            )],
        )?
    } else {
        leaf
    };
    node.tree = tree;
    node.glyphs = vec![glyph];
    let w = if mathaccent { 0.0 } else { width_px };
    Ok(AccentScript {
        node,
        h,
        d,
        w,
        dx: tables::dx_em(character) * fs,
        sk: tables::skew_em(character) * fs,
    })
}

#[allow(clippy::too_many_arguments)]
fn stretched<'a>(
    node: &Node<'a>,
    character: char,
    delim: &tables::HorizontalDelimiter,
    construction: &StretchConstruction,
    c_em: f64,
    fs: f64,
    color: Option<logifos_model::MathColor>,
    path: Option<String>,
    fonts: &mut FontProvider,
) -> Result<Option<AccentScript<'a>>, LayoutError> {
    let (Some(hdw), Some(hd)) = (delim.hdw, delim.hd) else {
        return Ok(None);
    };
    let Some(assembly) = &construction.assembly else {
        return Ok(None);
    };
    let Some(first_ext) = assembly.parts.iter().position(|part| part.extender) else {
        return Ok(None);
    };
    let last_ext = assembly
        .parts
        .iter()
        .rposition(|part| part.extender)
        .unwrap_or(first_ext);
    let c_px = (c_em * fs).max(0.0);
    let t = EXTENDER_FACTOR;
    let h = (hdw[0] * (1.0 - t) + hd[0] * t) * fs;
    let d = (hdw[1] * (1.0 - t) + hd[1] * t) * fs;
    let height = h.max(0.0);
    let depth = d.max(0.0);

    let measure =
        |fonts: &mut FontProvider, part_index: usize| -> Result<MeasuredGlyph, LayoutError> {
            let part = &assembly.parts[part_index];
            Ok(fonts.measure_construction_part(construction, part.glyph_id, fs)?)
        };
    // Left pieces run in from x = 0.
    let mut left_end = 0.0;
    let mut pieces: Vec<(f64, MeasuredGlyph)> = Vec::new();
    for index in 0..first_ext {
        let measured = measure(fonts, index)?;
        let advance = measured.glyph.advance_px;
        pieces.push((left_end, measured));
        left_end += advance;
    }
    // Right pieces end at the box's right edge.
    let mut right_start = c_px;
    let mut right_pieces = Vec::new();
    for index in (last_ext + 1..assembly.parts.len()).rev() {
        let measured = measure(fonts, index)?;
        let advance = measured.glyph.advance_px;
        right_start -= advance;
        right_pieces.push((right_start, measured));
    }
    let mut middle: Option<(f64, f64)> = None;
    let mid_index = first_ext + 1;
    if mid_index < last_ext {
        let measured = measure(fonts, mid_index)?;
        let advance = measured.glyph.advance_px;
        let x = (c_px - advance) / 2.0;
        middle = Some((x, x + advance));
        pieces.push((x, measured));
    }
    pieces.extend(right_pieces);

    let mut children = Vec::new();
    let mut glyphs = Vec::new();
    for (x, measured) in &pieces {
        let top = height - measured.metrics.height();
        let leaf = BoxTree::leaf(measured.metrics, measured.ink_bounds);
        children.push(crate::PositionedBox::place(Point::new(*x, top)?, leaf));
        glyphs.push(PlacedGlyph {
            character,
            glyph: measured.glyph.clone(),
            origin: Point::new(*x, top + measured.metrics.baseline())?,
            font_size_px: fs,
            color,
            node: path.clone(),
        });
    }
    // Extenders fill the gaps (MathJax boxes the scaled extender at 1.5
    // times the gap and clips it; STIX Two's extenders are flat connectors,
    // so scaling to the gap draws the same ink).
    let extender = measure(fonts, first_ext)?;
    let ext_advance = extender.glyph.advance_px;
    if ext_advance <= 0.0 {
        return Ok(None);
    }
    let gaps: Vec<(f64, f64)> = match middle {
        Some((mid_start, mid_end)) => vec![(left_end, mid_start), (mid_end, right_start)],
        None => vec![(left_end, right_start)],
    };
    for (start, end) in gaps {
        let gap = end - start;
        if gap <= 0.0 {
            continue;
        }
        let scale = gap / ext_advance;
        let mut glyph = extender.glyph.clone();
        glyph.advance_px = gap;
        if let Some(outline) = &mut glyph.outline_px {
            for contour in &mut outline.contours {
                for point in &mut contour.points {
                    point.x *= scale;
                }
            }
        }
        let top = height - extender.metrics.height();
        glyphs.push(PlacedGlyph {
            character,
            glyph,
            origin: Point::new(start, top + extender.metrics.baseline())?,
            font_size_px: fs,
            color,
            node: path.clone(),
        });
    }

    let tree = BoxTree::composed(
        crate::BoxKind::HBox,
        Metrics::new(c_px, height, depth)?,
        children,
    )?;
    Ok(Some(AccentScript {
        node: Node {
            tree,
            glyphs,
            operator: node.operator,
            operator_font_size_px: node.operator_font_size_px,
            tex_class: node.tex_class,
            auto_op: node.auto_op,
            italic: 0.0,
            empty: node.empty,
            right_space: node.right_space,
            max_size_percent: node.max_size_percent,
            min_size_em: node.min_size_em,
            symmetric: node.symmetric,
            operator_token: node.operator_token,
            trailing_break: node.trailing_break,
            fence: false,
            trailing_class: None,
            left_space: node.left_space,
            stretchy_fixed: node.stretchy_fixed,
            movable_limits: node.movable_limits,
        },
        h,
        d,
        w: c_px,
        dx: 0.0,
        sk: tables::skew_em(character) * fs,
    }))
}
