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
    /// The mo left space: the named space before the operator (Core
    /// 3.2.4), mirroring `right_space`.
    pub left_space: Option<MathSpace>,
    /// The mo's explicit stretch posture: `Some(false)` forces the
    /// operator's fixed form even where the dictionary would stretch.
    pub stretchy: Option<bool>,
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
    /// The mstyle script-size multiplier (Core 3.1.4 scriptsizemultiplier):
    /// each scriptlevel step multiplies the size by this factor instead of
    /// the face's MATH constants.
    pub script_size_multiplier: Option<f64>,
    /// The mfrac numerator alignment (Core 3.3.2 numalign).
    pub numerator_align: Option<ColumnAlign>,
    /// The mfrac denominator alignment (Core 3.3.2 denomalign).
    pub denominator_align: Option<ColumnAlign>,
    /// The math element display indentation (Core 3.5 indentalign): the
    /// value belongs to the embedding page, so the formula's own box does
    /// not move.
    pub indent_align: Option<IndentAlign>,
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
}

impl MathColor {
    /// The MathML spelling plurimath's Color wrapper carries as its Text.
    pub fn spelling(self) -> String {
        match self {
            Self::Red => "red".into(),
            Self::Blue => "blue".into(),
            Self::Hex(value) => format!("#{value:06x}"),
        }
    }

    /// The CSS basic color keywords in their `#rrggbb` value.
    fn named(name: &str) -> Option<u32> {
        Some(match name {
            "black" => 0x000000,
            "silver" => 0xc0c0c0,
            "gray" | "grey" => 0x808080,
            "white" => 0xffffff,
            "maroon" => 0x800000,
            "purple" => 0x800080,
            "fuchsia" | "magenta" => 0xff00ff,
            "green" => 0x008000,
            "lime" => 0x00ff00,
            "olive" => 0x808000,
            "yellow" => 0xffff00,
            "navy" => 0x000080,
            "teal" => 0x008080,
            "aqua" | "cyan" => 0x00ffff,
            "orange" => 0xffa500,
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
            left_space: inner.left_space.or(self.left_space),
            stretchy: inner.stretchy.or(self.stretchy),
            math_background: inner.math_background.or(self.math_background),
            movable_limits: inner.movable_limits.or(self.movable_limits),
            symmetric: inner.symmetric.or(self.symmetric),
            math_size: inner.math_size.or(self.math_size),
            script_size_multiplier: inner.script_size_multiplier.or(self.script_size_multiplier),
            numerator_align: inner.numerator_align.or(self.numerator_align),
            denominator_align: inner.denominator_align.or(self.denominator_align),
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
                || ((self.numerator_align.is_some() || self.denominator_align.is_some())
                    && matches!(content, Formula::Fraction(..) | Formula::Bevelled(..))))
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
            && (self.script_size_multiplier.is_none() || grouping)
            && (self.numerator_align.is_none()
                || matches!(content, Formula::Fraction(..) | Formula::Bevelled(..)))
            && (self.denominator_align.is_none()
                || matches!(content, Formula::Fraction(..) | Formula::Bevelled(..)))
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
