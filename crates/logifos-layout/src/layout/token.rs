use super::{node_path, operator, Budget, LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::{Direction, MathConstant};
use crate::font::FontProvider;
use crate::geometry::{add, subtract};
use crate::{BoxTree, Metrics, Point};

/// The invisible operators (Core 3.2.4): zero advance, zero spacing, no ink.
const INVISIBLE_OPERATORS: [&str; 4] = ["\u{2061}", "\u{2062}", "\u{2063}", "\u{2064}"];

/// Format controls that shaping engines paint nothing for: the invisible
/// operator markers, bidi controls and marks, the word joiner, zero-width
/// joiners, the soft hyphen (white-space is nowrap) and the BOM. A token
/// carrying one paints no glyph for it.
pub(super) fn is_invisible_format(character: char) -> bool {
    matches!(
        character,
        '\u{00ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
    )
}

/// The advance of a Unicode space character, in eighteenths of an em: the
/// layout paints it as a blank without consulting the face for a glyph. The
/// ISO 80000 profile writes its function-argument spacing (U+2009) into
/// token text, and a number's digit grouping keeps one inside its digits; a
/// face without the character must not refuse the formula.
fn space_advance_mu(character: char) -> Option<f64> {
    match character {
        // THIN SPACE: the dictionary's thin class, 3/18 em.
        '\u{2009}' => Some(3.0),
        // HAIR SPACE: half a thin space.
        '\u{200A}' => Some(1.5),
        // NO-BREAK SPACE: the width of a text space.
        '\u{00A0}' => Some(4.0),
        _ => None,
    }
}

pub(super) fn token<'a>(
    text: &str,
    operator: Option<&'a str>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    if operator.is_some_and(|text| text.is_empty()) {
        // An empty operator has no ink, spacing or embellishment.
        return super::rows::stack(Vec::new());
    }
    if operator.is_some_and(|text| INVISIBLE_OPERATORS.contains(&text)) {
        // Core 3.2.4: the four invisible operators carry no glyph and no
        // advance; spacing treats them as absent entirely.
        return super::rows::stack(Vec::new());
    }
    // The design's growth default governs the display-operator stretch
    // (Core 3.2.4.2), which carries no authored hints on this path; the
    // authored stretchy/maxsize hints attach to the fence re-lay instead.
    let grow = fonts.design().big_operator_grow().unwrap_or(true);
    if style.display && grow && operator.is_some_and(operator::large) {
        return display_operator(text, operator, fonts, style, path);
    }
    let mathjax = fonts.design().mathjax();
    let display = logifos_model::collapse_token_text(text);
    // MathJax's MmlMo output remaps the prime characters of an operator
    // whose whole text is quotes (`''` → two primes, `""` → two double
    // primes) and the ASCII hyphen-minus in a single-character operator to
    // the minus sign (rs#359).
    let display: std::borrow::Cow<'_, str> = if mathjax && operator.is_some() {
        std::borrow::Cow::Owned(mathjax_operator_display(&display))
    } else {
        std::borrow::Cow::Borrowed(display.as_str())
    };
    // MathJax's `-tex-variant` is the variant of a pseudo-script `mo` in a
    // script position whose parent is an msup/msubsup/mmultiscripts wrapper
    // (not an msub), with no authored mathvariant and not a large operator:
    // the variant glyph set's glyph, the `.var` companion in STIX Two Math
    // (rs#360). Any other `mo` takes the normal variant.
    let tex_variant = mathjax
        && style.mo_tex_variant
        && operator.is_some_and(|text| {
            !operator::large(text) && super::operator::mathjax_pseudoscript(text)
        });
    // Core 3.2.1: a single-character identifier takes the italic variant by
    // default. An explicit or inherited mathvariant (`style.variant`) wins;
    // the default applies only when none is in effect. The variant mapping
    // also reaches operator-encoded symbol classes (plurimath's Greek
    // letters), whose italic forms are the same plane-1 characters. Under
    // the mathjax profile only the `<mi>` identifier takes the default: an
    // operator token keeps its normal variant (rs#359).
    let single = display
        .chars()
        .filter(|character| !is_invisible_format(*character))
        .count()
        == 1;
    let default_variant =
        (single && !(mathjax && operator.is_some())).then_some(logifos_model::MathVariant::Italic);
    // Under the mathjax profile a symmetric operator — the large operators
    // — is centred on the math axis (rs#296).
    let symmetric = mathjax && single && operator.is_some_and(operator::large);
    let mut children = Vec::new();
    let mut italic = 0.0;
    for character in display
        .chars()
        .filter(|character| !is_invisible_format(*character))
    {
        if let Some(units) = space_advance_mu(character) {
            // MathJax's STIX Two Math font data gives the Unicode spaces the
            // face's own advances (thin space 0.125 em, hair space 0.063 em,
            // no-break space 0.235 em), so the mathjax profile measures the
            // face's glyph; a face that lacks it keeps the blank fallback.
            if mathjax {
                if let Ok(measured) = fonts.measure(character, style.font_size_px) {
                    budget.glyph()?;
                    italic = measured.glyph.italics_correction_px;
                    let origin_y = measured.metrics.baseline();
                    children.push((
                        Node {
                            tree: BoxTree::leaf(measured.metrics, measured.ink_bounds),
                            glyphs: vec![PlacedGlyph {
                                character,
                                glyph: measured.glyph,
                                origin: Point::new(0.0, origin_y)?,
                                font_size_px: style.font_size_px,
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
                        },
                        0.0,
                        0.0,
                    ));
                    continue;
                }
            }
            let advance = style.font_size_px * units / 18.0;
            children.push((
                Node {
                    tree: BoxTree::space(Metrics::new(advance, 0.0, 0.0)?),
                    glyphs: Vec::new(),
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
                },
                0.0,
                0.0,
            ));
            continue;
        }
        let character = match style.variant.or(default_variant) {
            Some(variant) => super::variant::map(character, variant, mathjax),
            None => character,
        };
        budget.glyph()?;
        let measured = if tex_variant && style.variant.is_none() {
            fonts.measure_tex_variant(character, style.font_size_px)?
        } else {
            fonts.measure(character, style.font_size_px)?
        };
        italic = measured.glyph.italics_correction_px;
        let mut metrics = measured.metrics;
        let mut ink_bounds = measured.ink_bounds;
        if mathjax && character == '\u{2212}' {
            // MathJax's STIX Two Math font data gives U+2212 the plus
            // sign's box (height 0.558 em, depth 0.04 em) while the glyph
            // draws at its own ink position; the viewBox top and bottom
            // follow the declared box (rs#359).
            let height = 0.558 * style.font_size_px;
            let depth = 0.04 * style.font_size_px;
            let delta = height - metrics.height();
            metrics = Metrics::new(metrics.width(), height, depth)?;
            ink_bounds = match ink_bounds {
                Some(bounds) => Some(bounds.translated(Point::new(0.0, delta)?)?),
                None => None,
            };
        }
        let origin_y = metrics.baseline();
        if symmetric {
            // The box centres on the math axis; the glyph keeps its own
            // ascent from the box top, filling the centred extent.
            let total = metrics.total_height();
            let axis = fonts.math_constant_px(MathConstant::AxisHeight, style.font_size_px)?;
            let depth = (total / 2.0 - axis).max(0.0);
            metrics = Metrics::new(metrics.width(), total - depth, depth)?;
        }
        children.push((
            Node {
                tree: BoxTree::leaf(metrics, ink_bounds),
                glyphs: vec![PlacedGlyph {
                    character,
                    glyph: measured.glyph,
                    origin: Point::new(0.0, origin_y)?,
                    font_size_px: style.font_size_px,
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
            },
            0.0,
            0.0,
        ));
    }
    let mut node = super::rows::stack(children)?;
    node.operator = operator;
    node.operator_token = operator.is_some();
    node.operator_font_size_px = operator.map(|_| style.font_size_px);
    // Under the mathjax profile an operator token carries its glyph's
    // italic correction as MathJax's mo wrapper does.
    node.italic = if operator.is_some() && !mathjax {
        0.0
    } else {
        italic
    };
    Ok(node)
}

/// MathJax's operator display text (`MmlMo.checkPrimes` and the font
/// data's `defaultMoMap`, rs#359): an operator made only of quote marks
/// draws the remapped prime characters, and a single hyphen-minus draws
/// the minus sign.
fn mathjax_operator_display(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|character| matches!(character, '"' | '\'' | '\u{2018}'..='\u{201f}'))
    {
        return text.chars().map(prime_remap).collect();
    }
    if text == "-" {
        return "\u{2212}".to_owned();
    }
    text.to_owned()
}

/// MathJax's `remapPrimes`: the quote characters map to their prime forms.
fn prime_remap(character: char) -> char {
    match character {
        '"' => '\u{2033}',
        '\'' => '\u{2032}',
        '\u{2018}' => '\u{2035}',
        '\u{2019}' | '\u{201a}' => '\u{2032}',
        '\u{201b}' => '\u{2035}',
        '\u{201c}' => '\u{2036}',
        '\u{201d}' | '\u{201e}' => '\u{2033}',
        '\u{201f}' => '\u{2036}',
        other => other,
    }
}

/// Core 3.2.4.2 largeop in display style: the first vertical variant at least
/// DisplayOperatorMinHeight tall (or the assembly), centred on the math axis.
fn display_operator<'a>(
    text: &str,
    operator: Option<&'a str>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let mut chars = text.chars();
    let (Some(character), None) = (chars.next(), chars.next()) else {
        return Err(LayoutError::UnsupportedOperator(text.to_owned()));
    };
    let primary = fonts.primary();
    let units = primary.math.constants.display_operator_min_height;
    let minimum = primary.scale(f64::from(units), style.font_size_px)?;
    let axis = fonts.math_constant_px(MathConstant::AxisHeight, style.font_size_px)?;
    let stretched =
        fonts.expand_stretch(character, Direction::Vertical, minimum, style.font_size_px)?;
    if fonts.design().mathjax() {
        if let [piece] = stretched.pieces.as_slice() {
            // MathJax's display large operator is its -largeop glyph (the
            // largest fixed vertical variant), centred on the math axis with
            // the glyph's own ascent from the box top (rs#296).
            let ag = piece.metrics.height();
            let dg = piece.metrics.depth();
            let total = add(ag, dg)?;
            let axis = fonts.math_constant_px(MathConstant::AxisHeight, style.font_size_px)?;
            let depth = (total / 2.0 - axis).max(0.0);
            let height = subtract(total, depth)?;
            let tree = BoxTree::leaf(
                Metrics::new(piece.glyph.advance_px, height, depth)?,
                piece.ink_bounds,
            );
            let glyphs = vec![PlacedGlyph {
                character,
                glyph: piece.glyph.clone(),
                origin: Point::new(0.0, ag)?,
                font_size_px: style.font_size_px,
                color: style.color,
                node: node_path(path),
            }];
            return Ok(Node {
                tree,
                glyphs,
                operator,
                operator_font_size_px: Some(style.font_size_px),
                tex_class: crate::layout::TexClass::Ord,
                auto_op: false,
                italic: crate::italic_width_em_largeop(character) * style.font_size_px,
                empty: false,
                right_space: None,
                left_space: None,
                stretchy_fixed: false,
                movable_limits: None,
                max_size_percent: None,
                min_size_em: None,
                symmetric: None,
                operator_token: true,
                trailing_break: false,
                fence: false,
                trailing_class: None,
            });
        }
    }
    let extent = stretched.extent_px;
    let ascent = (axis + extent / 2.0).max(0.0);
    let descent = (extent / 2.0 - axis).max(0.0);
    let tree = BoxTree::leaf(Metrics::new(stretched.advance_px, ascent, descent)?, None);
    let glyphs = super::radical::stretched_pieces(
        &stretched,
        character,
        ascent + descent - extent,
        style.font_size_px,
        style.color,
        node_path(path).as_deref(),
    )?;
    Ok(Node {
        tree,
        glyphs,
        operator,
        operator_font_size_px: Some(style.font_size_px),
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: if fonts.design().mathjax() {
            // MathJax's display large-operator variant carries its own
            // italic corrections (rs#295); the integral family's advance
            // already contains it.
            crate::italic_width_em_largeop(character) * style.font_size_px
        } else {
            0.0
        },
        empty: false,
        right_space: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: None,
        min_size_em: None,
        symmetric: None,
        operator_token: true,
        trailing_break: false,
        fence: false,
        trailing_class: None,
    })
}
