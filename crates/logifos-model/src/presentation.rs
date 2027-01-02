//! Typed presentation hints, independent of XML spellings.

use crate::Length;

/// The root's display mode; standalone output has no surrounding line box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathDisplay {
    Block,
    Inline,
}

/// A bounded MathML math-depth hint. A sign means addition to the inherited
/// depth; an unsigned value resets it. Decreases can produce negative depths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptLevel {
    Absolute(u8),
    Add(u8),
    Subtract(u8),
}

impl ScriptLevel {
    /// The MathML spelling: an absolute level, or a shift `+n` / `-n`.
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            v if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
                Self::Absolute(v.parse().ok()?)
            }
            v if v.starts_with('+') => Self::Add(v[1..].parse().ok()?),
            v if v.starts_with('-') => Self::Subtract(v[1..].parse().ok()?),
            _ => return None,
        })
    }
}

/// Typed hints whose owning element is validated at each stage boundary.
/// Group hints inherit; spacing, accent and alignment belong to their operator,
/// over-script construct or table cell. `display` is valid only on math.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PresentationStyle {
    pub display: Option<MathDisplay>,
    pub displaystyle: Option<bool>,
    pub script_level: Option<ScriptLevel>,
    pub math_variant: Option<MathVariant>,
    pub math_color: Option<MathColor>,
    pub right_space: Option<MathSpace>,
    pub accent: Option<bool>,
    pub column_align: Option<ColumnAlign>,
    /// A table cell's own vertical alignment (Core 3.5 `mtd@rowalign`),
    /// overriding its row's; mirroring `column_align`.
    pub row_align: Option<crate::RowAlign>,
    /// The mstyle floor the script-size scaling never drops below.
    pub script_min_size: Option<Length>,
    /// The mo stretch ceiling (Core 3.2.4): a percentage of the natural
    /// extent or an absolute length.
    pub max_size: Option<Length>,
    /// The mo stretch floor (Core 3.2.4): MathJax's `minsize`, which raises
    /// the stretch target and selects a variant reaching it without the
    /// delimiter factor or shortfall.
    pub min_size: Option<Length>,
    /// The mo left space: the named space before the operator (Core
    /// 3.2.4), mirroring `right_space`.
    pub left_space: Option<MathSpace>,
    /// The mo's explicit stretch posture: `Some(false)` forces the
    /// operator's fixed form even where the dictionary would stretch.
    pub stretchy: Option<bool>,
    /// The mo's `fence` attribute (MathML 3.2.4): the mathjax profile's
    /// fence class rule and the `<mfenced>` delimiter markers read it (rs#393).
    pub fence: Option<bool>,
    /// The painted panel behind the content (Core 3.3.6.2 mathbackground).
    pub math_background: Option<MathColor>,
    /// The mo's authored limits posture (Core 3.2.4 movablelimits): Some
    /// overrides the operator dictionary's property for under/over layout.
    pub movable_limits: Option<bool>,
    /// The mo's authored axis symmetry (Core 3.2.4 symmetric). The stretch
    /// engine centers fences on the math axis, which is the symmetric
    /// placement; the asymmetric placement is carried but not exercised by
    /// the corpora.
    pub symmetric: Option<bool>,
    /// The mstyle absolute size (Core 3.1.4 mathsize); a percentage
    /// resolves against the inherited size.
    pub math_size: Option<Length>,
    /// The CSS `visibility` hint a styled subtree carries (logifos#314):
    /// `hidden` keeps the layout space and removes the painted output.
    pub visibility: Option<Visibility>,
    /// The mstyle script-size multiplier (Core 3.1.4 scriptsizemultiplier):
    /// each scriptlevel step multiplies the size by this factor instead of
    /// the face's MATH constants.
    pub script_size_multiplier: Option<f64>,
    /// The mfrac numerator alignment (Core 3.3.2 numalign).
    pub numerator_align: Option<ColumnAlign>,
    /// The mfrac denominator alignment (Core 3.3.2 denomalign).
    pub denominator_align: Option<ColumnAlign>,
    /// The mfrac rule thickness (Core 3.3.2 linethickness): the mathjax
    /// profile draws the authored rule; the default layout keeps the face's
    /// fraction rule.
    pub fraction_rule: Option<crate::FractionRule>,
    /// The math element display indentation (Core 3.5 indentalign): the
    /// value belongs to the embedding page, so the formula's own box does
    /// not move.
    pub indent_align: Option<IndentAlign>,
}

/// The CSS `visibility` posture a styled subtree carries (logifos#314).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
}

impl Visibility {
    /// The CSS spelling the wire carries.
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "visible" => Self::Visible,
            "hidden" => Self::Hidden,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Hidden => "hidden",
        }
    }
}

/// A supported MathML mathvariant spelling, retained for font selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathVariant {
    Normal,
    Bold,
    Italic,
    BoldItalic,
    DoubleStruck,
    BoldFraktur,
    Script,
    BoldScript,
    Fraktur,
    SansSerif,
    BoldSansSerif,
    SansSerifItalic,
    SansSerifBoldItalic,
    Monospace,
}

impl MathVariant {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "normal" => Self::Normal,
            "bold" => Self::Bold,
            "italic" => Self::Italic,
            "bold-italic" => Self::BoldItalic,
            "double-struck" => Self::DoubleStruck,
            "bold-fraktur" => Self::BoldFraktur,
            "script" => Self::Script,
            "bold-script" => Self::BoldScript,
            "fraktur" => Self::Fraktur,
            "sans-serif" => Self::SansSerif,
            "bold-sans-serif" => Self::BoldSansSerif,
            "sans-serif-italic" => Self::SansSerifItalic,
            "sans-serif-bold-italic" => Self::SansSerifBoldItalic,
            "monospace" => Self::Monospace,
            _ => return None,
        })
    }

    /// The canonical MathML spelling; the plurimath FontStyle subclasses
    /// carry it as their second parameter.
    pub fn spelling(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::BoldItalic => "bold-italic",
            Self::DoubleStruck => "double-struck",
            Self::BoldFraktur => "bold-fraktur",
            Self::Script => "script",
            Self::BoldScript => "bold-script",
            Self::Fraktur => "fraktur",
            Self::SansSerif => "sans-serif",
            Self::BoldSansSerif => "bold-sans-serif",
            Self::SansSerifItalic => "sans-serif-italic",
            Self::SansSerifBoldItalic => "sans-serif-bold-italic",
            Self::Monospace => "monospace",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::BoldItalic => "bold-italic",
            Self::DoubleStruck => "double-struck",
            Self::BoldFraktur => "bold-fraktur",
            Self::Script => "script",
            Self::BoldScript => "bold-script",
            Self::Fraktur => "fraktur",
            Self::SansSerif => "sans-serif",
            Self::BoldSansSerif => "bold-sans-serif",
            Self::SansSerifItalic => "sans-serif-italic",
            Self::SansSerifBoldItalic => "sans-serif-bold-italic",
            Self::Monospace => "monospace",
        }
    }
}

/// A color: the CSS basic color keywords and `#rgb`/`#rrggbb` hex; other
/// CSS color names still refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathColor {
    Red,
    Blue,
    /// A `#rrggbb` spelling, resolved at paint time.
    Hex(u32),
    /// A CSS `rgb()`/`rgba()` colour with an alpha channel (0 transparent ..
    /// 255 opaque), spelled `rgba(r, g, b, a)` at paint time.
    Rgba(u32, u8),
}

impl MathColor {
    /// The MathML spelling plurimath's Color wrapper carries as its Text.
    pub fn spelling(self) -> String {
        match self {
            Self::Red => "red".into(),
            Self::Blue => "blue".into(),
            Self::Hex(value) => format!("#{value:06x}"),
            Self::Rgba(value, alpha) => format!(
                "rgba({}, {}, {}, {})",
                (value >> 16) & 0xff,
                (value >> 8) & 0xff,
                value & 0xff,
                f64::from(alpha) / 255.0
            ),
        }
    }

    /// CSS `rgb(r, g, b)` / `rgba(r, g, b, a)`: integer or percentage
    /// channels and an alpha in 0..=1 or a percentage, comma or space
    /// separated (MathJax hands these spellings to the SVG fill, rs#402).
    fn function(text: &str) -> Option<(u32, Option<u8>)> {
        let (body, alpha_expected) = if let Some(rest) = text.strip_prefix("rgb(") {
            (rest.strip_suffix(')')?, false)
        } else {
            (text.strip_prefix("rgba(")?.strip_suffix(')')?, true)
        };
        let parts: Vec<&str> = body
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() != if alpha_expected { 4 } else { 3 } {
            return None;
        }
        let channel = |part: &str| -> Option<u8> {
            let value = if let Some(pct) = part.strip_suffix('%') {
                pct.parse::<f64>().ok()? * 2.55
            } else {
                part.parse::<f64>().ok()?
            };
            if !value.is_finite() {
                return None;
            }
            Some(value.clamp(0.0, 255.0).round() as u8)
        };
        let r = u32::from(channel(parts[0])?);
        let g = u32::from(channel(parts[1])?);
        let b = u32::from(channel(parts[2])?);
        let alpha = if alpha_expected {
            let part = parts[3];
            let value = if let Some(pct) = part.strip_suffix('%') {
                pct.parse::<f64>().ok()? / 100.0
            } else {
                part.parse::<f64>().ok()?
            };
            if !value.is_finite() {
                return None;
            }
            Some((value.clamp(0.0, 1.0) * 255.0).round() as u8)
        } else {
            None
        };
        Some(((r << 16) | (g << 8) | b, alpha))
    }

    /// The CSS Color 4 named colours in their `#rrggbb` value (the full
    /// keyword table MathML colour values may name; MathJax passes the
    /// keyword through to the SVG fill, the engine resolves it to hex).
    /// `red` and `blue` are matched by `parse` before this table.
    fn named(name: &str) -> Option<u32> {
        Some(match name {
            "aliceblue" => 0xf0f8ff,
            "antiquewhite" => 0xfaebd7,
            "aqua" => 0x00ffff,
            "aquamarine" => 0x7fffd4,
            "azure" => 0xf0ffff,
            "beige" => 0xf5f5dc,
            "bisque" => 0xffe4c4,
            "black" => 0x000000,
            "blanchedalmond" => 0xffebcd,
            "blueviolet" => 0x8a2be2,
            "brown" => 0xa52a2a,
            "burlywood" => 0xdeb887,
            "cadetblue" => 0x5f9ea0,
            "chartreuse" => 0x7fff00,
            "chocolate" => 0xd2691e,
            "coral" => 0xff7f50,
            "cornflowerblue" => 0x6495ed,
            "cornsilk" => 0xfff8dc,
            "crimson" => 0xdc143c,
            "cyan" => 0x00ffff,
            "darkblue" => 0x00008b,
            "darkcyan" => 0x008b8b,
            "darkgoldenrod" => 0xb8860b,
            "darkgray" => 0xa9a9a9,
            "darkgreen" => 0x006400,
            "darkgrey" => 0xa9a9a9,
            "darkkhaki" => 0xbdb76b,
            "darkmagenta" => 0x8b008b,
            "darkolivegreen" => 0x556b2f,
            "darkorange" => 0xff8c00,
            "darkorchid" => 0x9932cc,
            "darkred" => 0x8b0000,
            "darksalmon" => 0xe9967a,
            "darkseagreen" => 0x8fbc8f,
            "darkslateblue" => 0x483d8b,
            "darkslategray" => 0x2f4f4f,
            "darkslategrey" => 0x2f4f4f,
            "darkturquoise" => 0x00ced1,
            "darkviolet" => 0x9400d3,
            "deeppink" => 0xff1493,
            "deepskyblue" => 0x00bfff,
            "dimgray" => 0x696969,
            "dimgrey" => 0x696969,
            "dodgerblue" => 0x1e90ff,
            "firebrick" => 0xb22222,
            "floralwhite" => 0xfffaf0,
            "forestgreen" => 0x228b22,
            "fuchsia" => 0xff00ff,
            "gainsboro" => 0xdcdcdc,
            "ghostwhite" => 0xf8f8ff,
            "gold" => 0xffd700,
            "goldenrod" => 0xdaa520,
            "gray" => 0x808080,
            "green" => 0x008000,
            "greenyellow" => 0xadff2f,
            "grey" => 0x808080,
            "honeydew" => 0xf0fff0,
            "hotpink" => 0xff69b4,
            "indianred" => 0xcd5c5c,
            "indigo" => 0x4b0082,
            "ivory" => 0xfffff0,
            "khaki" => 0xf0e68c,
            "lavender" => 0xe6e6fa,
            "lavenderblush" => 0xfff0f5,
            "lawngreen" => 0x7cfc00,
            "lemonchiffon" => 0xfffacd,
            "lightblue" => 0xadd8e6,
            "lightcoral" => 0xf08080,
            "lightcyan" => 0xe0ffff,
            "lightgoldenrodyellow" => 0xfafad2,
            "lightgray" => 0xd3d3d3,
            "lightgreen" => 0x90ee90,
            "lightgrey" => 0xd3d3d3,
            "lightpink" => 0xffb6c1,
            "lightsalmon" => 0xffa07a,
            "lightseagreen" => 0x20b2aa,
            "lightskyblue" => 0x87cefa,
            "lightslategray" => 0x778899,
            "lightslategrey" => 0x778899,
            "lightsteelblue" => 0xb0c4de,
            "lightyellow" => 0xffffe0,
            "lime" => 0x00ff00,
            "limegreen" => 0x32cd32,
            "linen" => 0xfaf0e6,
            "magenta" => 0xff00ff,
            "maroon" => 0x800000,
            "mediumaquamarine" => 0x66cdaa,
            "mediumblue" => 0x0000cd,
            "mediumorchid" => 0xba55d3,
            "mediumpurple" => 0x9370db,
            "mediumseagreen" => 0x3cb371,
            "mediumslateblue" => 0x7b68ee,
            "mediumspringgreen" => 0x00fa9a,
            "mediumturquoise" => 0x48d1cc,
            "mediumvioletred" => 0xc71585,
            "midnightblue" => 0x191970,
            "mintcream" => 0xf5fffa,
            "mistyrose" => 0xffe4e1,
            "moccasin" => 0xffe4b5,
            "navajowhite" => 0xffdead,
            "navy" => 0x000080,
            "oldlace" => 0xfdf5e6,
            "olive" => 0x808000,
            "olivedrab" => 0x6b8e23,
            "orange" => 0xffa500,
            "orangered" => 0xff4500,
            "orchid" => 0xda70d6,
            "palegoldenrod" => 0xeee8aa,
            "palegreen" => 0x98fb98,
            "paleturquoise" => 0xafeeee,
            "palevioletred" => 0xdb7093,
            "papayawhip" => 0xffefd5,
            "peachpuff" => 0xffdab9,
            "peru" => 0xcd853f,
            "pink" => 0xffc0cb,
            "plum" => 0xdda0dd,
            "powderblue" => 0xb0e0e6,
            "purple" => 0x800080,
            "rebeccapurple" => 0x663399,
            "rosybrown" => 0xbc8f8f,
            "royalblue" => 0x4169e1,
            "saddlebrown" => 0x8b4513,
            "salmon" => 0xfa8072,
            "sandybrown" => 0xf4a460,
            "seagreen" => 0x2e8b57,
            "seashell" => 0xfff5ee,
            "sienna" => 0xa0522d,
            "silver" => 0xc0c0c0,
            "skyblue" => 0x87ceeb,
            "slateblue" => 0x6a5acd,
            "slategray" => 0x708090,
            "slategrey" => 0x708090,
            "snow" => 0xfffafa,
            "springgreen" => 0x00ff7f,
            "steelblue" => 0x4682b4,
            "tan" => 0xd2b48c,
            "teal" => 0x008080,
            "thistle" => 0xd8bfd8,
            "tomato" => 0xff6347,
            "turquoise" => 0x40e0d0,
            "violet" => 0xee82ee,
            "wheat" => 0xf5deb3,
            "white" => 0xffffff,
            "whitesmoke" => 0xf5f5f5,
            "yellow" => 0xffff00,
            "yellowgreen" => 0x9acd32,
            _ => return None,
        })
    }

    pub fn parse(value: &str) -> Option<Self> {
        // MathML color values are case-insensitive.
        let text = value.trim().to_ascii_lowercase();
        if text == "red" {
            return Some(Self::Red);
        }
        if text == "blue" {
            return Some(Self::Blue);
        }
        if let Some(hex) = Self::named(&text) {
            return Some(Self::Hex(hex));
        }
        if let Some((channels, alpha)) = Self::function(&text) {
            return Some(match alpha {
                None | Some(255) => Self::Hex(channels),
                Some(alpha) => Self::Rgba(channels, alpha),
            });
        }
        let digits = text.strip_prefix('#')?;
        // CSS's short hex expands each digit: #f00 is #ff0000.
        let digits = match digits.len() {
            6 => digits.to_owned(),
            3 if digits.bytes().all(|b| b.is_ascii_hexdigit()) => digits
                .bytes()
                .flat_map(|b| [b, b])
                .map(|b| b as char)
                .collect(),
            _ => return None,
        };
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(Self::Hex(
            u32::from_str_radix(&digits.to_ascii_lowercase(), 16).ok()?,
        ))
    }
}

/// MathML spaces, measured in eighteenths of an em: the named spaces plus
/// an authored em length (Core deprecates the names in favor of lengths;
/// both carry here).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MathSpace {
    VeryVeryThin,
    VeryThin,
    Thin,
    Medium,
    Thick,
    VeryThick,
    VeryVeryThick,
    /// An authored em length; parse rejects non-finite values, so equality
    /// stays reflexive.
    Em(f64),
}

impl Eq for MathSpace {}

impl MathSpace {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "veryverythinmathspace" => Self::VeryVeryThin,
            "verythinmathspace" => Self::VeryThin,
            "thinmathspace" => Self::Thin,
            "mediummathspace" => Self::Medium,
            "thickmathspace" => Self::Thick,
            "verythickmathspace" => Self::VeryThick,
            "veryverythickmathspace" => Self::VeryVeryThick,
            _ => {
                let text = value.trim();
                let number = text
                    .strip_suffix("em")
                    .unwrap_or(text)
                    .parse::<f64>()
                    .ok()?;
                if !number.is_finite() {
                    return None;
                }
                Self::Em(number)
            }
        })
    }

    /// The space in eighteenths of an em (MathML Core named spaces).
    pub fn units(self) -> f64 {
        match self {
            Self::VeryVeryThin => 1.0,
            Self::VeryThin => 2.0,
            Self::Thin => 3.0,
            Self::Medium => 4.0,
            Self::Thick => 5.0,
            Self::VeryThick => 6.0,
            Self::VeryVeryThick => 7.0,
            Self::Em(em) => em * 18.0,
        }
    }

    /// The CSS value the writer serializes; lengths render as their em
    /// spelling.
    pub fn to_css(self) -> String {
        match self {
            Self::Em(em) => format!("{em}em"),
            Self::VeryVeryThin => "veryverythinmathspace".to_owned(),
            Self::VeryThin => "verythinmathspace".to_owned(),
            Self::Thin => "thinmathspace".to_owned(),
            Self::Medium => "mediummathspace".to_owned(),
            Self::Thick => "thickmathspace".to_owned(),
            Self::VeryThick => "verythickmathspace".to_owned(),
            Self::VeryVeryThick => "veryverythickmathspace".to_owned(),
        }
    }
}

/// A horizontal alignment: the mfrac child alignments (numalign/denomalign)
/// and the table cell alignment (columnalign).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnAlign {
    Left,
    Center,
    Right,
}

impl ColumnAlign {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "left" => Self::Left,
            "center" => Self::Center,
            "right" => Self::Right,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

/// The math element's display indentation (Core 3.5 indentalign). The
/// value belongs to the embedding page, so layout carries it without
/// moving the formula's own box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentAlign {
    Auto,
    Left,
    Center,
    Right,
    Id,
}

impl IndentAlign {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "auto" => Self::Auto,
            "left" => Self::Left,
            "center" => Self::Center,
            "right" => Self::Right,
            "id" => Self::Id,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Id => "id",
        }
    }
}

impl PresentationStyle {
    /// Flattens an inner hint set into this one: the inner wrapper sits
    /// closer to the token, so its hint wins where both name a field (an
    /// explicit `mathvariant` on the `mi` over its `mstyle`'s inherited
    /// one). Plurimath stacks wrappers (a font variant outside, the row's
    /// displaystyle or color inside) into one Styled node.
    pub fn merge(self, inner: Self) -> Self {
        Self {
            display: inner.display.or(self.display),
            displaystyle: inner.displaystyle.or(self.displaystyle),
            script_level: inner.script_level.or(self.script_level),
            math_variant: inner.math_variant.or(self.math_variant),
            math_color: inner.math_color.or(self.math_color),
            right_space: inner.right_space.or(self.right_space),
            accent: inner.accent.or(self.accent),
            column_align: inner.column_align.or(self.column_align),
            row_align: inner.row_align.or(self.row_align),
            script_min_size: inner.script_min_size.or(self.script_min_size),
            max_size: inner.max_size.or(self.max_size),
            min_size: inner.min_size.or(self.min_size),
            left_space: inner.left_space.or(self.left_space),
            stretchy: inner.stretchy.or(self.stretchy),
            fence: inner.fence.or(self.fence),
            math_background: inner.math_background.or(self.math_background),
            movable_limits: inner.movable_limits.or(self.movable_limits),
            symmetric: inner.symmetric.or(self.symmetric),
            math_size: inner.math_size.or(self.math_size),
            visibility: inner.visibility.or(self.visibility),
            script_size_multiplier: inner.script_size_multiplier.or(self.script_size_multiplier),
            numerator_align: inner.numerator_align.or(self.numerator_align),
            denominator_align: inner.denominator_align.or(self.denominator_align),
            fraction_rule: inner.fraction_rule.or(self.fraction_rule),
            indent_align: inner.indent_align.or(self.indent_align),
        }
    }

    /// Validates ownership even for directly constructed Formula values.
    /// Cell styles are only valid in an mtd context, never on an ordinary row.
    pub fn valid_for(self, content: &crate::Formula, root: bool, cell: bool) -> bool {
        use crate::Formula;
        let grouping = matches!(
            content,
            Formula::Sequence(_)
                | Formula::Style(_)
                | Formula::ErrorGroup(_)
                | Formula::Padded(_)
                | Formula::PaddedBox { .. }
                | Formula::Phantom(_)
        );
        // A variant or color names a token: a Symbol, or an Operator carrying
        // a symbol-table character (plurimath's Greek letters arrive as
        // operator-table classes, rs#94).
        let variant_symbol = (self.math_variant.is_some() || self.math_color.is_some())
            && matches!(
                content,
                Formula::Symbol(_) | Formula::Text(_) | Formula::Operator(_)
            );
        // Plurimath's wrappers also put a variant, color, background, size
        // or script level over fractions, tables and over-scripts (an
        // inherited style the layout applies down the tree), so they ride
        // any content.
        let style_any = self.math_variant.is_some()
            || self.math_color.is_some()
            || self.math_background.is_some()
            || self.math_size.is_some()
            || self.visibility.is_some()
            || self.script_level.is_some();
        self != Self::default()
            && !matches!(content, Formula::Styled { .. })
            && (grouping
                // Displaystyle alone rides on any content: MathML Core lets
                // mstyle carry it over a bare token, where it is a no-op the
                // style keeps - and plurimath wraps every converted formula
                // in exactly that (#94).
                || (self.displaystyle.is_some()
                    && self
                        == Self {
                            displaystyle: self.displaystyle,
                            ..Self::default()
                        })
                || variant_symbol
                || style_any
                || (self.math_background.is_some() && matches!(content, Formula::Space(..)))
                || matches!(
                    content,
                    Formula::Operator(_) | Formula::Over(..) | Formula::UnderOver(..)
                )
                // The accent hint (accentunder) rides an under script too.
                || (self.accent.is_some() && matches!(content, Formula::Under(..)))
                // Plurimath's lspace/rspace hints ride a mo whose token
                // resolved to a generic Symbol as well.
                || ((self.right_space.is_some() || self.left_space.is_some())
                    && matches!(content, Formula::Symbol(_)))
                || ((self.numerator_align.is_some()
                    || self.denominator_align.is_some()
                    || self.fraction_rule.is_some())
                    && matches!(
                        content,
                        Formula::Fraction(..)
                            | Formula::FractionNoBar(..)
                            | Formula::Bevelled(..)
                    )))
            && (self.display.is_none() || (root && matches!(content, Formula::Sequence(_))))
            && ((self.displaystyle.is_none()
                && self.script_level.is_none()
                && self.math_variant.is_none()
                && self.math_color.is_none())
                || (grouping && !cell)
                // Displaystyle alone rides on any content: MathML Core lets
                // mstyle carry it over a bare token, where it is a no-op the
                // style keeps - and plurimath wraps every converted formula
                // in exactly that (#94).
                || (self.displaystyle.is_some() && self.script_level.is_none())
                || (variant_symbol
                    && self.display.is_none()
                    && self.displaystyle.is_none()
                    && self.script_level.is_none()
                    && self.accent.is_none()
                    && !cell)
                || (style_any
                    && self.display.is_none()
                    && self.displaystyle.is_none()
                    && self.accent.is_none()
                    && !cell))
            && (self.right_space.is_none()
                || matches!(content, Formula::Operator(_) | Formula::Symbol(_)))
            && (self.left_space.is_none()
                || matches!(content, Formula::Operator(_) | Formula::Symbol(_)))
            && (self.movable_limits.is_none() || matches!(content, Formula::Operator(_)))
            && (self.symmetric.is_none() || matches!(content, Formula::Operator(_)))
            && (self.fence.is_none() || matches!(content, Formula::Operator(_)))
            && (self.script_size_multiplier.is_none() || grouping)
            && (self.numerator_align.is_none()
                || matches!(
                    content,
                    Formula::Fraction(..) | Formula::FractionNoBar(..) | Formula::Bevelled(..)
                ))
            && (self.denominator_align.is_none()
                || matches!(
                    content,
                    Formula::Fraction(..) | Formula::FractionNoBar(..) | Formula::Bevelled(..)
                ))
            && (self.fraction_rule.is_none()
                || matches!(
                    content,
                    Formula::Fraction(..) | Formula::FractionNoBar(..) | Formula::Bevelled(..)
                ))
            && (self.indent_align.is_none() || (root && matches!(content, Formula::Sequence(_))))
            && (self.accent.is_none()
                || matches!(
                    content,
                    Formula::Over(..) | Formula::Under(..) | Formula::UnderOver(..)
                ))
            && (self.column_align.is_none() || (cell && matches!(content, Formula::Sequence(_))))
            && (self.row_align.is_none() || (cell && matches!(content, Formula::Sequence(_))))
    }
}
