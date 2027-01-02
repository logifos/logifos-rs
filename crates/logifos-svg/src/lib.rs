//! Font-independent, deterministic SVG emission from a validated box tree and
//! its placed glyphs. The [`outline`] module exposes typed move, line,
//! quadratic, cubic, and close commands and their SVG path serializer.
//!
//! Rules become filled rectangles; placed glyphs become `<path>` data (TrueType
//! quadratics with implied on-curve midpoints, flipped into top-left
//! coordinates at their baseline origin). Boxes paint first, the glyph layer
//! paints last. A glyph with no decodable contours paints nothing: loading a
//! glyf face refuses any glyph that claims ink bounds without contours, so a
//! missing outline can never hide measured ink. This crate neither loads
//! fonts nor substitutes text or bounding rectangles for glyphs.
//!
//! The viewport includes both logical advance and ink overhangs. Its dimensions
//! in CSS pixels equal the viewBox extents, preserving one user unit per pixel.
//! Logical metrics and ink bounds remain in the original layout coordinates;
//! the viewBox origin explicitly records any viewport padding on the top/left.
//!
//! Element/attribute order and preorder `box-N` IDs are fixed; the glyph layer
//! is a trailing `glyphs` group in glyph order. Numbers use Rust's
//! locale-independent, shortest round-trip binary64 Display representation,
//! with negative zero normalized and no rounding or quantization. Equal trees,
//! glyph lists and options produce equal bytes with the same engine artifact.

pub mod outline;

use std::fmt;

use outline::{GlyphOutline, OutlineError};

use logifos_layout::layout::{MathColor, PlacedGlyph};
use logifos_layout::{
    anti_diagonal_arrow_barbs, ArcCorner, Bounds, BoxKind, BoxTree, GeometryError, Metrics, Point,
};

/// MathJax's `createSVG` minimum viewBox extent, in em: `metrics.em /
/// 1000`, 0.016 em on both axes, so an emptied box still carries a nonzero
/// viewport (rs#361). The `mathjax` profile sets
/// [`SvgOptions::min_extent_px`] to this times the layout font size.
pub const MATHJAX_MIN_VIEWBOX_EM: f64 = 0.016;

/// Per-emission presentation. No CSS, URLs, or raw XML are accepted.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgOptions {
    /// A six-digit RGB hex color (`#RRGGBB`), emitted in lowercase.
    pub color: String,
    /// Optional plain-text SVG title, escaped as XML 1.0 character data.
    pub title: Option<String>,
    /// An empty margin added on every side of the viewport, in CSS pixels,
    /// within [0, 4096]. The viewBox origin records it.
    pub padding_px: f64,
    /// Optional six-digit RGB hex fill painted behind the whole viewport.
    pub background: Option<String>,
    /// Optional plain text written to a `<desc>` element, the alternative-text
    /// channel for the equation. With it the root `<svg>` is an accessible
    /// image: `role="img"` and `aria-label` carry the same text.
    pub desc: Option<String>,
    /// Optional plain-text accessible name for the root's `aria-label`.
    /// Without it the name is `desc`; with it `<desc>` may carry another
    /// channel — the SSML document under `speech-ssml` alt text (rs#280).
    pub aria_label: Option<String>,
    /// Share identical glyph outlines once in `<defs>` and place them with
    /// `<use>` (the `mathjax` profile sets it, rs#285). Off by default so
    /// the default emission is unchanged.
    pub reuse_glyphs: bool,
    /// Keep the root viewport at the laid-out metrics box alone: glyph ink
    /// beyond it does not widen the viewBox (the `mathjax` profile sets it,
    /// matching MathJax's `0 -h w h+d` viewBox, which clips italic
    /// overhang). Off by default so the default emission is unchanged.
    pub metrics_viewport: bool,
    /// Minimum viewport width and height in CSS pixels, anchored at the
    /// viewport origin: MathJax's `createSVG` clamps both to `metrics.em /
    /// 1000` (0.016 em), so an emptied box still carries a nonzero viewBox
    /// (rs#361). Zero leaves the laid-out extent; the `mathjax` profile
    /// sets 0.016 em. Off by default so the default emission is unchanged.
    pub min_extent_px: f64,
    /// Shrink the whole emitted document uniformly so its viewport width does
    /// not exceed this many CSS pixels (the `scale` display-overflow policy,
    /// rs#362). The root width/height still equal the viewBox extents; the
    /// content (canvas included) is scaled by a `transform`. `None` leaves
    /// the natural width and the emission unchanged.
    pub fit_width_px: Option<f64>,
    /// Clip the emitted document at this many CSS pixels of layout content
    /// (the `truncate` display-overflow policy, rs#362): the viewport ends at
    /// x = this width and an explicit `<clipPath>` cuts everything beyond it.
    /// When the content already fits, nothing changes. `None` leaves the
    /// natural viewport.
    pub clip_width_px: Option<f64>,
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self {
            color: "#000000".into(),
            title: None,
            padding_px: 0.0,
            background: None,
            desc: None,
            aria_label: None,
            reuse_glyphs: false,
            metrics_viewport: false,
            min_extent_px: 0.0,
            fit_width_px: None,
            clip_width_px: None,
        }
    }
}

/// An emission refusal. Errors never contain a partially emitted document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgError {
    /// Color must contain exactly `#` followed by six ASCII hex digits.
    InvalidColor,
    /// The title contains a character forbidden by XML 1.0.
    InvalidXmlCharacter,
    /// Padding must be a finite number within [0, 4096].
    InvalidPadding,
    /// The minimum viewport extent must be a finite nonnegative number.
    InvalidMinExtent,
    /// A width limit (`fit_width_px`, `clip_width_px`) must be finite and
    /// positive.
    InvalidWidth,
    /// Combining logical and ink extents exceeded representable geometry.
    Geometry(GeometryError),
    /// Invalid outline commands, non-finite points, or glyph placement overflow.
    Outline(OutlineError),
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidColor => f.write_str("SVG color must be a six-digit RGB hex string"),
            Self::InvalidXmlCharacter => f.write_str("SVG text contains an invalid XML character"),
            Self::InvalidPadding => f.write_str("SVG padding must be within [0, 4096] pixels"),
            Self::InvalidMinExtent => {
                f.write_str("SVG minimum viewport extent must be finite and nonnegative")
            }
            Self::InvalidWidth => f.write_str("SVG width limit must be a finite positive number"),
            Self::Geometry(error) => write!(f, "SVG viewport: {error}"),
            Self::Outline(error) => write!(f, "SVG {error}"),
        }
    }
}

impl std::error::Error for SvgError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Geometry(error) => Some(error),
            Self::Outline(error) => Some(error),
            _ => None,
        }
    }
}

impl From<GeometryError> for SvgError {
    fn from(value: GeometryError) -> Self {
        Self::Geometry(value)
    }
}

/// A complete self-contained SVG plus unchanged layout geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgDocument {
    svg: String,
    metrics: Metrics,
    ink_bounds: Option<Bounds>,
    viewport: Bounds,
}

impl SvgDocument {
    /// UTF-8 SVG markup, without an XML declaration or trailing newline.
    pub fn as_str(&self) -> &str {
        &self.svg
    }

    /// Logical advance, baseline height, and depth in CSS pixels.
    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// Ink bounds in the original top-left layout coordinate system.
    pub fn ink_bounds(&self) -> Option<Bounds> {
        self.ink_bounds
    }

    /// The viewBox the root `<svg>` declares; its extents are the root's
    /// width and height in CSS pixels. Without a width limit (`fit_width_px`,
    /// `clip_width_px`) it is in layout coordinates; a `fit_width_px` scale
    /// and a `clip_width_px` cut transform the viewport, not the layout
    /// geometry [`Self::metrics`] reports. Empty/zero-area trees retain zero
    /// extents and paint no ink.
    pub fn viewport(&self) -> Bounds {
        self.viewport
    }
}

/// Emits rules, inkless leaves, stacks and placed glyphs in stable input order.
///
/// No external resources, host fonts, scripts, styles, or event handlers appear
/// in the output. Traversal uses an explicit stack rather than recursive calls.
/// Geometry validation remains owned by `logifos-layout`; a contourless glyph
/// contributes no path data.
///
/// # Errors
///
/// Refuses invalid presentation, outline geometry, and arithmetic overflow.
/// No partial SVG is returned.
///
/// # Examples
///
/// ```
/// use logifos_layout::BoxTree;
/// use logifos_svg::{emit, SvgOptions};
///
/// let rule = BoxTree::rule(8.0, 0.5, 0.0)?;
/// let document = emit(&rule, &[], &SvgOptions::default())?;
/// assert_eq!(document.metrics().width(), 8.0);
/// assert!(document.as_str().contains("<rect"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn emit(
    tree: &BoxTree,
    glyphs: &[PlacedGlyph],
    options: &SvgOptions,
) -> Result<SvgDocument, SvgError> {
    if options.color.len() != 7
        || !options.color.starts_with('#')
        || !options.color.as_bytes()[1..]
            .iter()
            .all(u8::is_ascii_hexdigit)
    {
        return Err(SvgError::InvalidColor);
    }
    if let Some(background) = &options.background {
        if background.len() != 7
            || !background.starts_with('#')
            || !background.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Err(SvgError::InvalidColor);
        }
    }
    if !options.padding_px.is_finite() || !(0.0..=4096.0).contains(&options.padding_px) {
        return Err(SvgError::InvalidPadding);
    }
    if !options.min_extent_px.is_finite() || options.min_extent_px < 0.0 {
        return Err(SvgError::InvalidMinExtent);
    }
    for limit in [options.fit_width_px, options.clip_width_px]
        .into_iter()
        .flatten()
    {
        if !limit.is_finite() || limit <= 0.0 {
            return Err(SvgError::InvalidWidth);
        }
    }
    for text in [&options.title, &options.desc].into_iter().flatten() {
        if !text.chars().all(is_xml_character) {
            return Err(SvgError::InvalidXmlCharacter);
        }
    }

    let metrics = tree.metrics();
    let logical = Bounds::new(0.0, 0.0, metrics.width(), metrics.total_height())?;
    let base = if options.metrics_viewport {
        logical
    } else {
        match tree.ink_bounds() {
            Some(ink) => logical.union(ink)?,
            None => logical,
        }
    };
    let padding = options.padding_px;
    let mut viewport = Bounds::new(
        base.origin().x() - padding,
        base.origin().y() - padding,
        (base.width() + padding * 2.0).max(options.min_extent_px),
        (base.height() + padding * 2.0).max(options.min_extent_px),
    )?;
    // The truncate policy (rs#362): content wider than the clip boundary is
    // cut at x = boundary in layout coordinates. The right canvas padding
    // stays an empty margin beyond the cut, and the clip rectangle spans the
    // viewport up to the boundary.
    let mut clip_rect = None;
    if let Some(limit) = options.clip_width_px {
        if base.origin().x() + base.width() > limit {
            let left = base.origin().x() - padding;
            let top = base.origin().y() - padding;
            viewport = Bounds::new(
                left,
                top,
                ((limit + padding) - left).max(options.min_extent_px),
                viewport.height(),
            )?;
            clip_rect = Some((left, top, (limit - left).max(0.0), viewport.height()));
        }
    }
    // The scale policy (rs#362): the whole document (canvas included) shrinks
    // uniformly until its viewport fits the width. The content is drawn at
    // layout coordinates inside a `scale` transform, so the root width and
    // height still equal the scaled viewBox extents.
    let mut scale = 1.0;
    if let Some(limit) = options.fit_width_px {
        if viewport.width() > limit {
            scale = limit / viewport.width();
            viewport = Bounds::new(
                viewport.origin().x() * scale,
                viewport.origin().y() * scale,
                viewport.width() * scale,
                viewport.height() * scale,
            )?;
        }
    }
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}px\" height=\"{}px\" viewBox=\"{} {} {} {}\"",
        number(viewport.width()),
        number(viewport.height()),
        number(viewport.origin().x()),
        number(viewport.origin().y()),
        number(viewport.width()),
        number(viewport.height()),
    );
    // Alternative text makes the root an accessible image: assistive
    // technology announces the label without the `<desc>` fallback.
    if let Some(label) = options.aria_label.as_ref().or(options.desc.as_ref()) {
        svg.push_str(" role=\"img\" aria-label=\"");
        escape_attribute(label, &mut svg);
        svg.push('"');
    }
    svg.push('>');
    if let Some(title) = &options.title {
        svg.push_str("<title>");
        escape_text(title, &mut svg);
        svg.push_str("</title>");
    }
    if let Some(desc) = &options.desc {
        svg.push_str("<desc>");
        escape_text(desc, &mut svg);
        svg.push_str("</desc>");
    }
    if let Some(background) = &options.background {
        svg.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
            number(viewport.origin().x()),
            number(viewport.origin().y()),
            number(viewport.width()),
            number(viewport.height()),
            background.to_ascii_lowercase()
        ));
    }
    if let Some((x, y, width, height)) = clip_rect {
        svg.push_str(&format!(
            "<defs><clipPath id=\"logifos-clip\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath></defs>",
            number(x),
            number(y),
            number(width),
            number(height),
        ));
    }
    svg.push_str(&format!(
        "<g fill=\"{}\">",
        options.color.to_ascii_lowercase()
    ));
    if scale != 1.0 {
        svg.push_str(&format!("<g transform=\"scale({})\">", number(scale)));
    }
    if clip_rect.is_some() {
        svg.push_str("<g clip-path=\"url(#logifos-clip)\">");
    }

    enum Visit<'a> {
        Open(&'a BoxTree, Point),
        Close,
    }
    let mut pending = vec![Visit::Open(tree, Point::default())];
    let mut id = 0_usize;
    while let Some(visit) = pending.pop() {
        let Visit::Open(node, offset) = visit else {
            svg.push_str("</g>");
            continue;
        };
        svg.push_str(&format!(
            "<g id=\"box-{id}\" transform=\"translate({} {})\">",
            number(offset.x()),
            number(offset.y()),
        ));
        id += 1;
        if node.kind() == BoxKind::Rule && node.ink_bounds().is_some() {
            svg.push_str(&format!(
                "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\"/>",
                number(node.metrics().width()),
                number(node.metrics().total_height()),
            ));
        }
        match node.kind() {
            BoxKind::ColoredRule(color) => {
                if node.ink_bounds().is_some() {
                    svg.push_str(&format!(
                        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
                        number(node.metrics().width()),
                        number(node.metrics().total_height()),
                        color.spelling(),
                    ));
                }
            }
            BoxKind::Background(color) => {
                if node.ink_bounds().is_some() {
                    svg.push_str(&format!(
                        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
                        number(node.metrics().width()),
                        number(node.metrics().total_height()),
                        color.spelling(),
                    ));
                }
            }
            BoxKind::Ellipse => {
                let width = node.metrics().width();
                let height = node.metrics().total_height();
                svg.push_str(&format!(
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    number(width / 2.0),
                    number(height / 2.0),
                    number(width / 2.0),
                    number(height / 2.0),
                    options.color.to_ascii_lowercase(),
                    number(node.stroke_width()),
                ));
            }
            BoxKind::DashedRule => {
                if node.ink_bounds().is_some() {
                    // A stroke down the long axis spanning the rule's full
                    // length, in dashes and gaps two strokes wide: MathJax's
                    // `.mjx-dashed` stylesheet rule (`stroke-dasharray: 140`
                    // for the 70-unit rule) with its line endpoints at the
                    // box edges (`makeVLine`/`makeHLine` inset only dotted
                    // lines).
                    let width = node.metrics().width();
                    let height = node.metrics().total_height();
                    let stroke = node.stroke_width();
                    let dash = 2.0 * stroke;
                    let (from, to) = if width < height {
                        let x = number(width / 2.0);
                        // MathJax's y-flipped group draws a vertical line
                        // from the box's bottom edge upward, so the dash
                        // pattern starts at the bottom.
                        (format!("{x} {}", number(height)), format!("{x} 0"))
                    } else {
                        let y = number(height / 2.0);
                        (format!("0 {y}"), format!("{} {y}", number(width)))
                    };
                    svg.push_str(&format!(
                        "<path d=\"M {from} L {to}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>",
                        options.color.to_ascii_lowercase(),
                        number(stroke),
                        number(dash),
                        number(dash),
                    ));
                }
            }
            BoxKind::DashedFrame => {
                if node.ink_bounds().is_some() {
                    // One closed stroked rectangle inset half a stroke, its
                    // dash pattern running continuously around the perimeter
                    // from the top-left corner (MathJax's `.mjx-dashed`
                    // `rect[data-frame]`, `stroke-dasharray: 140`).
                    let width = node.metrics().width();
                    let height = node.metrics().total_height();
                    let stroke = node.stroke_width();
                    let dash = 2.0 * stroke;
                    svg.push_str(&format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>",
                        number(stroke / 2.0),
                        number(stroke / 2.0),
                        number((width - stroke).max(0.0)),
                        number((height - stroke).max(0.0)),
                        options.color.to_ascii_lowercase(),
                        number(stroke),
                        number(dash),
                        number(dash),
                    ));
                }
            }
            BoxKind::Diagonal => {
                let width = node.metrics().width();
                let height = node.metrics().total_height();
                svg.push_str(&format!(
                    "<path d=\"M 0 0 L {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    number(width),
                    number(height),
                    options.color.to_ascii_lowercase(),
                    number(node.stroke_width()),
                ));
            }
            BoxKind::AntiDiagonal => {
                let width = node.metrics().width();
                let height = node.metrics().total_height();
                svg.push_str(&format!(
                    "<path d=\"M 0 {} L {} 0\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    number(height),
                    number(width),
                    options.color.to_ascii_lowercase(),
                    number(node.stroke_width()),
                ));
            }
            BoxKind::AntiDiagonalArrow => {
                let width = node.metrics().width();
                let height = node.metrics().total_height();
                let (left, right) = anti_diagonal_arrow_barbs(width, height, node.stroke_width());
                svg.push_str(&format!(
                    "<path d=\"M 0 {} L {} 0 M {} {} L {} 0 L {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    number(height),
                    number(width),
                    number(left.0),
                    number(left.1),
                    number(width),
                    number(right.0),
                    number(right.1),
                    options.color.to_ascii_lowercase(),
                    number(node.stroke_width()),
                ));
            }
            BoxKind::FilledPolygon => {
                let points = node.path();
                if points.len() >= 3 {
                    svg.push_str("<path d=\"M");
                    for (index, point) in points.iter().enumerate() {
                        let separator = match index {
                            0 => " ",
                            _ => " L ",
                        };
                        svg.push_str(separator);
                        svg.push_str(&number(point.x()));
                        svg.push(' ');
                        svg.push_str(&number(point.y()));
                    }
                    svg.push_str(" Z\" fill=\"");
                    svg.push_str(&options.color.to_ascii_lowercase());
                    svg.push_str("\"/>");
                }
            }
            BoxKind::StrokedPolyline => {
                let points = node.path();
                if points.len() >= 2 {
                    svg.push_str("<path d=\"M");
                    for (index, point) in points.iter().enumerate() {
                        let separator = match index {
                            0 => " ",
                            _ => " L ",
                        };
                        svg.push_str(separator);
                        svg.push_str(&number(point.x()));
                        svg.push(' ');
                        svg.push_str(&number(point.y()));
                    }
                    svg.push_str("\" fill=\"none\" stroke=\"");
                    svg.push_str(&options.color.to_ascii_lowercase());
                    svg.push_str("\" stroke-width=\"");
                    svg.push_str(&number(node.stroke_width()));
                    svg.push_str("\" stroke-linecap=\"round\" stroke-linejoin=\"mitre\"/>");
                }
            }
            BoxKind::Arc(corner) => {
                let width = node.metrics().width();
                let height = node.metrics().total_height();
                // The quarter ellipse is centered on `corner` and connects
                // the two bbox corners adjacent to it, bulging toward the
                // opposite corner. Start point and sweep follow from the
                // centered ellipse's angle range.
                let (from, to, sweep) = match corner {
                    ArcCorner::TopLeft => ((0.0, height), (width, 0.0), 0),
                    ArcCorner::TopRight => ((0.0, 0.0), (width, height), 0),
                    ArcCorner::BottomLeft => ((0.0, 0.0), (width, height), 1),
                    ArcCorner::BottomRight => ((width, 0.0), (0.0, height), 0),
                };
                svg.push_str(&format!(
                    "<path d=\"M {} {} A {} {} 0 0 {} {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    number(from.0),
                    number(from.1),
                    number(width),
                    number(height),
                    sweep,
                    number(to.0),
                    number(to.1),
                    options.color.to_ascii_lowercase(),
                    number(node.stroke_width()),
                ));
            }
            _ => {}
        }
        pending.push(Visit::Close);
        for child in node.children().iter().rev() {
            pending.push(Visit::Open(child.node(), child.offset()));
        }
    }
    let layer = glyph_layer(glyphs, options.reuse_glyphs)?;
    if !layer.is_empty() {
        svg.push_str("<g id=\"glyphs\">");
        svg.push_str(&layer);
        svg.push_str("</g>");
    }
    if clip_rect.is_some() {
        svg.push_str("</g>");
    }
    if scale != 1.0 {
        svg.push_str("</g>");
    }
    svg.push_str("</g></svg>");
    Ok(SvgDocument {
        svg,
        metrics,
        ink_bounds: tree.ink_bounds(),
        viewport,
    })
}

/// A coordinate or length for the document: rounded to a thousandth of a
/// CSS pixel (0.056 MathJax font units at the 18 px/em layout), trailing
/// zeros trimmed, and negative zero normalized to "0". The full binary64
/// expansion is never emitted (rs#316).
fn number(value: f64) -> String {
    if !value.is_finite() || value.abs() > 1e12 {
        return value.to_string();
    }
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 {
        return "0".into();
    }
    let mut text = format!("{rounded:.3}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

/// One `<path>` per placed glyph with contours, in glyph order. Font contour
/// decoding is separate from command serialization and final placement.
///
/// The explorer's node groups (rs#266): a glyph carrying a node path is
/// wrapped in `<g data-logifos-node="...">` groups named by the path's
/// prefixes — the root `n` around every glyph, each child's group inside its
/// parent's — so a subtree's glyphs are one element to address. With the
/// explorer off every glyph carries no node and the layer is the flat list
/// of paths, byte-identical to before.
fn glyph_layer(glyphs: &[PlacedGlyph], reuse: bool) -> Result<String, SvgError> {
    let mut layer = String::new();
    // Shared outlines under `<defs>` with ids `g0`, `g1`, … in first-use
    // order (rs#285): every distinct glyph-local outline is written once and
    // placed with `<use href="#gN" x="…" y="…"/>` (the origin translation).
    let mut defs = String::new();
    let mut shared: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let zero = Point::new(0.0, 0.0).map_err(SvgError::Geometry)?;
    let mut open: Vec<String> = Vec::new();
    for glyph in glyphs {
        let Some(outline) = &glyph.glyph.outline_px else {
            continue;
        };
        let outline = GlyphOutline::try_from(outline).map_err(SvgError::Outline)?;
        // With reuse the serialized data is glyph-local (the origin becomes
        // the `<use>` translation); otherwise each glyph is placed in place.
        let data = if reuse {
            outline.to_svg_path(zero).map_err(SvgError::Outline)?
        } else {
            outline
                .to_svg_path(glyph.origin)
                .map_err(SvgError::Outline)?
        };
        if data.is_empty() {
            continue;
        }
        match glyph.node.as_deref() {
            None => {
                while open.pop().is_some() {
                    layer.push_str("</g>");
                }
            }
            Some(path) => {
                let prefixes = path_prefixes(path);
                let common = open
                    .iter()
                    .zip(&prefixes)
                    .take_while(|(open, prefix)| open == prefix)
                    .count();
                for _ in common..open.len() {
                    layer.push_str("</g>");
                }
                open.truncate(common);
                for prefix in prefixes.into_iter().skip(common) {
                    layer.push_str("<g data-logifos-node=\"");
                    escape_attribute(&prefix, &mut layer);
                    layer.push_str("\">");
                    open.push(prefix);
                }
            }
        }
        let fill = match glyph.color {
            Some(MathColor::Red) => " fill=\"#ff0000\"",
            Some(MathColor::Blue) => " fill=\"#0000ff\"",
            Some(MathColor::Hex(value)) => format!(" fill=\"#{value:06x}\"").leak() as &'static str,
            Some(color @ MathColor::Rgba(..)) => {
                format!(" fill=\"{}\"", color.spelling()).leak() as &'static str
            }
            None => "",
        };
        if reuse {
            let next = shared.len();
            let id = *shared.entry(data.clone()).or_insert_with(|| {
                defs.push_str(&format!("<path id=\"g{next}\" d=\"{data}\"/>"));
                next
            });
            layer.push_str(&format!(
                "<use{fill} href=\"#g{id}\" x=\"{}\" y=\"{}\"/>",
                number(glyph.origin.x()),
                number(glyph.origin.y())
            ));
        } else {
            layer.push_str(&format!("<path{fill} d=\"{data}\"/>"));
        }
    }
    for _ in 0..open.len() {
        layer.push_str("</g>");
    }
    if !defs.is_empty() {
        layer.insert_str(0, &format!("<defs>{defs}</defs>"));
    }
    Ok(layer)
}

/// The node path's prefixes in order: `n/0/1` opens `n`, then `n/0`, then
/// `n/0/1`.
fn path_prefixes(path: &str) -> Vec<String> {
    let mut prefixes = Vec::new();
    let mut current = String::new();
    for segment in path.split('/') {
        if !current.is_empty() {
            current.push('/');
        }
        current.push_str(segment);
        prefixes.push(current.clone());
    }
    prefixes
}

fn is_xml_character(value: char) -> bool {
    matches!(value, '\u{9}' | '\u{a}' | '\u{d}' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

fn escape_text(text: &str, output: &mut String) {
    for value in text.chars() {
        match value {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            '\r' => output.push_str("&#13;"),
            _ => output.push(value),
        }
    }
}

/// Attribute values additionally reference-encode the whitespace an XML parser
/// would otherwise normalize to spaces.
fn escape_attribute(text: &str, output: &mut String) {
    for value in text.chars() {
        match value {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            '\r' => output.push_str("&#13;"),
            '\n' => output.push_str("&#10;"),
            '\t' => output.push_str("&#9;"),
            _ => output.push(value),
        }
    }
}

#[cfg(test)]
mod number_tests {
    use super::number;

    #[test]
    fn rounds_to_thousandths_and_trims() {
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1.2240000000000002), "1.224");
        assert_eq!(number(0.30000000000000004), "0.3");
        assert_eq!(number(2.5), "2.5");
        assert_eq!(number(5.4825), "5.483");
        assert_eq!(number(-1.0005), "-1.001");
        assert_eq!(number(0.0004), "0");
        assert_eq!(number(1e-7), "0");
        assert_eq!(number(123456.7891), "123456.789");
    }
}
