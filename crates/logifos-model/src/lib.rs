//! The typed Formula tree: logifos's rendering model, converted at one
//! boundary from the plurimath common model (`{class: "Math::*", fields}`).
//!
//! Formula is the model; sources convert into it at plurimath's boundary.
//! The layout and rendering stages consume only this tree, so adding a
//! notation never touches them.

pub mod operator;
pub mod speech;

mod presentation;
pub use presentation::{
    ColumnAlign, IndentAlign, MathColor, MathDisplay, MathSpace, MathVariant, PresentationStyle,
    ScriptLevel, Visibility,
};

mod operator_wire;
mod text_tables;
mod text_wire;
mod wire;
pub use text_wire::{collapse_token_text, encode_token_text, token_display_text};
pub use wire::{
    canonical_operator_spelling, is_large_operator_text, operator_class_name, ContractPin,
    WireError, WireErrorCode, FORMULA_CONTRACT, MAX_DEPTH, MAX_NODES,
};

/// The unit of an authored CSS length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthUnit {
    Em,
    Ex,
    Px,
    /// A CSS point, resolved at the 96dpi default (1pt = 96/72 px).
    Pt,
    /// A CSS pica (1pc = 16 px at the 96dpi default).
    Pc,
    /// A CSS inch (1in = 96 px).
    In,
    /// A CSS centimetre (96 / 2.54 px).
    Cm,
    /// A CSS millimetre (96 / 25.4 px).
    Mm,
    /// A CSS quarter-millimetre (96 / 101.6 px).
    Q,
    /// A percentage: valid on the attribute but never an mspace extent.
    Percent,
    /// An mpadded pseudo-unit: a multiple of the content's own width.
    Width,
    /// An mpadded pseudo-unit: a multiple of the content's own height.
    Height,
    /// An mpadded pseudo-unit: a multiple of the content's own depth.
    Depth,
}

/// An authored CSS length: value with its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length {
    pub value: f64,
    pub unit: LengthUnit,
}

impl Length {
    /// An authored CSS length: a number with one of the units the engine
    /// spells (`em`, `ex`, `px`, `pt`, `%`), or the unitless px form.
    pub fn parse(value: &str) -> Option<Self> {
        let text = value.trim();
        if text.is_empty() {
            return None;
        }
        // MathJax's named mathspace lengths (length2em's table): the corpus's
        // mspace documents author them, and MathJax resolves each to its em
        // fraction.
        const MATHSPACES: [(&str, f64); 14] = [
            ("veryverythinmathspace", 1.0 / 18.0),
            ("verythinmathspace", 2.0 / 18.0),
            ("thinmathspace", 3.0 / 18.0),
            ("mediummathspace", 4.0 / 18.0),
            ("thickmathspace", 5.0 / 18.0),
            ("verythickmathspace", 6.0 / 18.0),
            ("veryverythickmathspace", 7.0 / 18.0),
            ("negativeveryverythinmathspace", -1.0 / 18.0),
            ("negativeverythinmathspace", -2.0 / 18.0),
            ("negativethinmathspace", -3.0 / 18.0),
            ("negativemediummathspace", -4.0 / 18.0),
            ("negativethickmathspace", -5.0 / 18.0),
            ("negativeverythickmathspace", -6.0 / 18.0),
            ("negativeveryverythickmathspace", -7.0 / 18.0),
        ];
        if let Some(&(_, em)) = MATHSPACES.iter().find(|(name, _)| *name == text) {
            return Some(Self {
                value: em,
                unit: LengthUnit::Em,
            });
        }
        let split = text
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
            .unwrap_or(text.len());
        let (number, unit) = text.split_at(split);
        let value: f64 = number.parse().ok()?;
        if !value.is_finite() {
            return None;
        }
        let unit = match unit {
            "em" => LengthUnit::Em,
            "ex" => LengthUnit::Ex,
            "px" => LengthUnit::Px,
            "pt" => LengthUnit::Pt,
            "pc" => LengthUnit::Pc,
            "in" => LengthUnit::In,
            "cm" => LengthUnit::Cm,
            "mm" => LengthUnit::Mm,
            "q" => LengthUnit::Q,
            "%" => LengthUnit::Percent,
            "" if number.ends_with('0') => LengthUnit::Px,
            _ => return None,
        };
        Some(Self { value, unit })
    }

    /// The CSS-pixel extent at a font size and ex height. Percentages
    /// resolve to zero, per Core's mspace presentational-hint rules;
    /// mpadded pseudo-units resolve against the content box in the layout
    /// and are zero anywhere else.
    pub fn px(&self, font_size_px: f64, ex_px: f64) -> f64 {
        match self.unit {
            LengthUnit::Em => self.value * font_size_px,
            LengthUnit::Ex => self.value * ex_px,
            LengthUnit::Px => self.value,
            LengthUnit::Pt => self.value * 96.0 / 72.0,
            LengthUnit::Pc => self.value * 16.0,
            LengthUnit::In => self.value * 96.0,
            LengthUnit::Cm => self.value * 96.0 / 2.54,
            LengthUnit::Mm => self.value * 96.0 / 25.4,
            LengthUnit::Q => self.value * 96.0 / 101.6,
            LengthUnit::Percent | LengthUnit::Width | LengthUnit::Height | LengthUnit::Depth => 0.0,
        }
    }

    /// The CSS spelling the wire and the writer carry.
    pub fn to_css(self) -> String {
        let unit = match self.unit {
            LengthUnit::Em => "em",
            LengthUnit::Ex => "ex",
            LengthUnit::Px => "px",
            LengthUnit::Pt => "pt",
            LengthUnit::Pc => "pc",
            LengthUnit::In => "in",
            LengthUnit::Cm => "cm",
            LengthUnit::Mm => "mm",
            LengthUnit::Q => "q",
            LengthUnit::Percent => "%",
            LengthUnit::Width => " width",
            LengthUnit::Height => " height",
            LengthUnit::Depth => " depth",
        };
        format!("{}{unit}", self.value)
    }
}

/// The MathML dimension an mpadded pseudo-unit names (`width`, `height`,
/// `depth`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaddedDimension {
    Width,
    Height,
    Depth,
}

impl PaddedDimension {
    /// The pseudo-unit word.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Width => "width",
            Self::Height => "height",
            Self::Depth => "depth",
        }
    }

    /// The first `width`, `height` or `depth` word in an authored spelling.
    pub fn find(text: &str) -> Option<Self> {
        [
            (text.find("width"), Self::Width),
            (text.find("height"), Self::Height),
            (text.find("depth"), Self::Depth),
        ]
        .into_iter()
        .filter_map(|(index, dimension)| index.map(|index| (index, dimension)))
        .min_by_key(|(index, _)| *index)
        .map(|(_, dimension)| dimension)
    }
}

/// MathJax's named rule-thickness lengths: `thin` (2/3), `medium` (1) and
/// `thick` (5/3) times the rule thickness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleThickness {
    Thin,
    Medium,
    Thick,
}

impl RuleThickness {
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "thin" => Self::Thin,
            "medium" => Self::Medium,
            "thick" => Self::Thick,
            _ => return None,
        })
    }

    pub fn spelling(self) -> &'static str {
        match self {
            Self::Thin => "thin",
            Self::Medium => "medium",
            Self::Thick => "thick",
        }
    }

    /// The multiplier of the rule thickness.
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Thin => 2.0 / 3.0,
            Self::Medium => 1.0,
            Self::Thick => 5.0 / 3.0,
        }
    }
}

/// An `mfrac` rule thickness (MathML `linethickness`): a named rule
/// thickness (`thin`/`medium`/`thick`, a factor of the font's rule
/// thickness), a length, or a unitless multiple of MathJax's 0.06 em
/// fallback (`length2em(value, .06)`). A percentage reads as that fallback
/// too (its share of 0.06 em); `q` is absent from MathJax's grammar and
/// reads as a plain multiple.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FractionRule {
    Named(RuleThickness),
    Length(Length),
    Multiple(f64),
}

impl FractionRule {
    /// Parses a `linethickness` spelling, as MathJax's `length2em` reads it.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some(named) = RuleThickness::parse(&text.to_ascii_lowercase()) {
            return Some(Self::Named(named));
        }
        if let Ok(value) = text.parse::<f64>() {
            return value.is_finite().then_some(Self::Multiple(value));
        }
        let length = Length::parse(text)?;
        Some(match length.unit {
            LengthUnit::Percent => Self::Multiple(length.value / 100.0),
            LengthUnit::Q => Self::Multiple(length.value),
            _ => Self::Length(length),
        })
    }

    /// The spelling the wire's hint map carries; `parse` reads it back.
    pub fn spelling(self) -> String {
        match self {
            Self::Named(named) => named.spelling().to_owned(),
            Self::Multiple(value) => format!("{value}"),
            Self::Length(length) => length.to_css(),
        }
    }
}

/// MathJax's named em lengths (its `Dn` table, reached by `length2em`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedLength {
    Normal,
    Big,
    Small,
    Infinity,
    VeryVeryThinMathSpace,
    VeryThinMathSpace,
    ThinMathSpace,
    MediumMathSpace,
    ThickMathSpace,
    VeryThickMathSpace,
    VeryVeryThickMathSpace,
    NegativeVeryVeryThinMathSpace,
    NegativeVeryThinMathSpace,
    NegativeThinMathSpace,
    NegativeMediumMathSpace,
    NegativeThickMathSpace,
    NegativeVeryThickMathSpace,
    NegativeVeryVeryThickMathSpace,
}

impl NamedLength {
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "normal" => Self::Normal,
            "big" => Self::Big,
            "small" => Self::Small,
            "infinity" => Self::Infinity,
            "veryverythinmathspace" => Self::VeryVeryThinMathSpace,
            "verythinmathspace" => Self::VeryThinMathSpace,
            "thinmathspace" => Self::ThinMathSpace,
            "mediummathspace" => Self::MediumMathSpace,
            "thickmathspace" => Self::ThickMathSpace,
            "verythickmathspace" => Self::VeryThickMathSpace,
            "veryverythickmathspace" => Self::VeryVeryThickMathSpace,
            "negativeveryverythinmathspace" => Self::NegativeVeryVeryThinMathSpace,
            "negativeverythinmathspace" => Self::NegativeVeryThinMathSpace,
            "negativethinmathspace" => Self::NegativeThinMathSpace,
            "negativemediummathspace" => Self::NegativeMediumMathSpace,
            "negativethickmathspace" => Self::NegativeThickMathSpace,
            "negativeverythickmathspace" => Self::NegativeVeryThickMathSpace,
            "negativeveryverythickmathspace" => Self::NegativeVeryVeryThickMathSpace,
            _ => return None,
        })
    }

    pub fn spelling(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Big => "big",
            Self::Small => "small",
            Self::Infinity => "infinity",
            Self::VeryVeryThinMathSpace => "veryverythinmathspace",
            Self::VeryThinMathSpace => "verythinmathspace",
            Self::ThinMathSpace => "thinmathspace",
            Self::MediumMathSpace => "mediummathspace",
            Self::ThickMathSpace => "thickmathspace",
            Self::VeryThickMathSpace => "verythickmathspace",
            Self::VeryVeryThickMathSpace => "veryverythickmathspace",
            Self::NegativeVeryVeryThinMathSpace => "negativeveryverythinmathspace",
            Self::NegativeVeryThinMathSpace => "negativeverythinmathspace",
            Self::NegativeThinMathSpace => "negativethinmathspace",
            Self::NegativeMediumMathSpace => "negativemediummathspace",
            Self::NegativeThickMathSpace => "negativethickmathspace",
            Self::NegativeVeryThickMathSpace => "negativeverythickmathspace",
            Self::NegativeVeryVeryThickMathSpace => "negativeveryverythickmathspace",
        }
    }

    /// The length in em.
    pub fn em(self) -> f64 {
        let space = |units: f64| units / 18.0;
        match self {
            Self::Normal => 1.0,
            Self::Big => 2.0,
            Self::Small => std::f64::consts::FRAC_1_SQRT_2,
            Self::Infinity => 1.0e6,
            Self::VeryVeryThinMathSpace => space(1.0),
            Self::VeryThinMathSpace => space(2.0),
            Self::ThinMathSpace => space(3.0),
            Self::MediumMathSpace => space(4.0),
            Self::ThickMathSpace => space(5.0),
            Self::VeryThickMathSpace => space(6.0),
            Self::VeryVeryThickMathSpace => space(7.0),
            Self::NegativeVeryVeryThinMathSpace => -space(1.0),
            Self::NegativeVeryThinMathSpace => -space(2.0),
            Self::NegativeThinMathSpace => -space(3.0),
            Self::NegativeMediumMathSpace => -space(4.0),
            Self::NegativeThickMathSpace => -space(5.0),
            Self::NegativeVeryThickMathSpace => -space(6.0),
            Self::NegativeVeryVeryThickMathSpace => -space(7.0),
        }
    }
}

/// The unit of an mpadded extent in MathJax's `length2em` grammar: a CSS or
/// MathML length, a percentage, a pseudo-unit word, a named length, or no
/// unit (a multiple of the base dimension).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaddedUnit {
    /// A number with no unit: a multiple of the base dimension.
    Unitless,
    Em,
    Ex,
    Px,
    Pt,
    Pc,
    In,
    Cm,
    Mm,
    /// MathJax's `mu`: one eighteenth of an em.
    Mu,
    /// A CSS quarter-millimetre (Core's spelling; MathJax has no `q`).
    Q,
    /// A percentage of the base dimension.
    Percent,
    /// A pseudo-unit word: a multiple of the content's width, height or
    /// depth.
    Width,
    Height,
    Depth,
    /// MathJax's named rule-thickness lengths.
    RuleThickness(RuleThickness),
    /// MathJax's named em lengths.
    Named(NamedLength),
}

/// An authored mpadded extent (`width`, `height`, `depth`, `lspace` or
/// `voffset`), kept in its authored form: Core 3.3.6.2 folds a signed
/// extent into an absolute one, while MathJax's `dimen` adds the content's
/// own dimension for a leading sign and resolves pseudo-units and
/// percentages against the content (rs#301). `value` is `None` for a bare
/// pseudo-unit word (`width`, `+height`) and for a named length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaddedExtent {
    /// The authored number, with its sign.
    pub value: Option<f64>,
    /// The unit.
    pub unit: PaddedUnit,
    /// The spelling starts with `+` or `-`.
    pub relative: bool,
    /// The first `width`/`height`/`depth` word the spelling names, if any:
    /// selects the content dimension a percentage or unitless number
    /// resolves against, and the base a leading sign adds.
    pub word: Option<PaddedDimension>,
}

impl PaddedExtent {
    /// The authored spelling in MathJax's `length2em` grammar (rs#301): a
    /// CSS or MathML length (`em`, `ex`, `px`, `pt`, `pc`, `in`, `cm`, `mm`,
    /// `mu`, `q`), a percentage, a pseudo-unit word (`width`, `height`,
    /// `depth`), a named length (`thin`, `normal`, `thinmathspace`, …) or a
    /// unitless multiple, with the authored sign kept.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(kind) = RuleThickness::parse(trimmed) {
            return Some(PaddedExtent {
                value: None,
                unit: PaddedUnit::RuleThickness(kind),
                relative: false,
                word: None,
            });
        }
        if let Some(named) = NamedLength::parse(trimmed) {
            return Some(PaddedExtent {
                value: None,
                unit: PaddedUnit::Named(named),
                relative: false,
                word: None,
            });
        }
        let relative = trimmed.starts_with('+') || trimmed.starts_with('-');
        let word = PaddedDimension::find(trimmed);
        // The authored number: `[-+]?(?:\.\d+|\d+(?:\.\d*)?)`, at the start.
        // A sign may precede a bare fraction (`-.25`), as MathJax's regex
        // reads it (rs#361).
        let bytes = trimmed.as_bytes();
        let sign = usize::from(matches!(bytes.first(), Some(&b'+') | Some(&b'-')));
        let mut index = 0;
        let mut integer_end = sign;
        while integer_end < bytes.len() && bytes[integer_end].is_ascii_digit() {
            integer_end += 1;
        }
        if integer_end > sign {
            index = integer_end;
            if index < bytes.len() && bytes[index] == b'.' {
                index += 1;
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
            }
        } else if bytes.get(sign) == Some(&b'.') {
            // No integer part: a leading `.` needs at least one digit.
            let mut fraction_end = sign + 1;
            while fraction_end < bytes.len() && bytes[fraction_end].is_ascii_digit() {
                fraction_end += 1;
            }
            if fraction_end > sign + 1 {
                index = fraction_end;
            }
        }
        let (number, after) = if index > 0 {
            let value: f64 = trimmed[..index].parse().ok()?;
            if !value.is_finite() {
                return None;
            }
            (Some(value), &trimmed[index..])
        } else {
            (None, trimmed)
        };
        // The CSS/MathML unit directly after the number, no space.
        let css = [
            ("pt", PaddedUnit::Pt),
            ("em", PaddedUnit::Em),
            ("ex", PaddedUnit::Ex),
            ("mu", PaddedUnit::Mu),
            ("px", PaddedUnit::Px),
            ("pc", PaddedUnit::Pc),
            ("in", PaddedUnit::In),
            ("mm", PaddedUnit::Mm),
            ("cm", PaddedUnit::Cm),
            ("q", PaddedUnit::Q),
            ("%", PaddedUnit::Percent),
        ]
        .into_iter()
        .find(|(suffix, _)| after.starts_with(suffix));
        let (unit, word) = match (css, word) {
            (Some((_, unit)), word) => (unit, word),
            (None, Some(dimension)) => {
                let unit = match dimension {
                    PaddedDimension::Width => PaddedUnit::Width,
                    PaddedDimension::Height => PaddedUnit::Height,
                    PaddedDimension::Depth => PaddedUnit::Depth,
                };
                (unit, Some(dimension))
            }
            (None, None) => match number {
                Some(_) => (PaddedUnit::Unitless, None),
                None => return None,
            },
        };
        Some(PaddedExtent {
            value: number,
            unit,
            relative,
            word,
        })
    }

    /// The spelling the wire carries: the authored units, canonicalised
    /// (a pseudo-unit word after a number is separated by a space).
    pub fn to_css(&self) -> String {
        let number = |value: f64| {
            if self.relative && value >= 0.0 {
                format!("+{value}")
            } else {
                format!("{value}")
            }
        };
        match self.unit {
            PaddedUnit::RuleThickness(kind) => kind.spelling().to_owned(),
            PaddedUnit::Named(named) => named.spelling().to_owned(),
            PaddedUnit::Width | PaddedUnit::Height | PaddedUnit::Depth => {
                let word = match self.unit {
                    PaddedUnit::Width => "width",
                    PaddedUnit::Height => "height",
                    _ => "depth",
                };
                match self.value {
                    Some(value) => format!("{} {word}", number(value)),
                    None => format!("{}{word}", if self.relative { "+" } else { "" }),
                }
            }
            _ => {
                let value = self.value.unwrap_or(0.0);
                let mut text = match self.unit {
                    PaddedUnit::Unitless => number(value),
                    PaddedUnit::Em => format!("{}em", number(value)),
                    PaddedUnit::Ex => format!("{}ex", number(value)),
                    PaddedUnit::Px => format!("{}px", number(value)),
                    PaddedUnit::Pt => format!("{}pt", number(value)),
                    PaddedUnit::Pc => format!("{}pc", number(value)),
                    PaddedUnit::In => format!("{}in", number(value)),
                    PaddedUnit::Cm => format!("{}cm", number(value)),
                    PaddedUnit::Mm => format!("{}mm", number(value)),
                    PaddedUnit::Mu => format!("{}mu", number(value)),
                    PaddedUnit::Q => format!("{}q", number(value)),
                    PaddedUnit::Percent => format!("{}%", number(value)),
                    PaddedUnit::RuleThickness(_)
                    | PaddedUnit::Named(_)
                    | PaddedUnit::Width
                    | PaddedUnit::Height
                    | PaddedUnit::Depth => unreachable!(),
                };
                if self.unit != PaddedUnit::Unitless {
                    if let Some(word) = self.word {
                        text.push_str(word.as_str());
                    }
                }
                text
            }
        }
    }
}

/// The typed formula node shared by syntax, layout and wire conversion.
/// A stage refuses variants it cannot represent without losing information.
#[derive(Debug, Clone, PartialEq)]
pub enum Formula {
    /// A horizontal run of child formulas (the plain sequence).
    Sequence(Vec<Formula>),
    /// Presentation attributes on a retained element. The wrapper
    /// shares its content's syntax depth; nested wrappers are invalid.
    Styled {
        style: PresentationStyle,
        content: Box<Formula>,
    },
    /// An attribute-free MathML style group with inherited presentation.
    Style(Vec<Formula>),
    /// An attribute-free MathML error group.
    ErrorGroup(Vec<Formula>),
    /// An attribute-free MathML padded group with unchanged dimensions.
    Padded(Vec<Formula>),
    /// An mpadded group whose content keeps its own layout while the box
    /// reports adjusted metrics (Core 3.3.6.2; MathJax's `dimen` under the
    /// `mathjax` profile). Each extent is `None` when the attribute is
    /// absent, which resolves to the content's own extent.
    PaddedBox {
        /// The content, laid out as a row.
        content: Vec<Formula>,
        /// The box width.
        width: Option<PaddedExtent>,
        /// The box height above the content baseline.
        height: Option<PaddedExtent>,
        /// The box depth below the content baseline.
        depth: Option<PaddedExtent>,
        /// The space inserted before the content.
        left_space: Option<PaddedExtent>,
        /// The space after the content (plurimath keeps `rspace`; MathML and
        /// MathJax define no such extent, so it is carried, not laid out).
        right_space: Option<PaddedExtent>,
        /// The content's shift relative to the box baseline, positive up.
        vertical_offset: Option<PaddedExtent>,
    },
    /// A row whose contents contribute dimensions but no painted output.
    Phantom(Vec<Formula>),
    /// A fraction: numerator over denominator.
    Fraction(Box<Formula>, Box<Formula>),
    /// A fraction without its rule (MathML `mfrac@linethickness="0"`;
    /// LaTeX `\atop`): the children stack like a fraction's, with no
    /// bar between them.
    FractionNoBar(Box<Formula>, Box<Formula>),
    /// Base with a superscript (power) child.
    Superscript(Box<Formula>, Box<Formula>),
    /// Base with a subscript (index) child.
    Subscript(Box<Formula>, Box<Formula>),
    /// Base, subscript and superscript in source order.
    SubSup(Box<Formula>, Box<Formula>, Box<Formula>),
    /// Base with ordered postscript pairs and an optional prescript boundary.
    MultiScripts {
        /// The scripted base.
        base: Box<Formula>,
        /// Pairs after the base, in source order.
        postscripts: Vec<ScriptPair>,
        /// Pairs after `mprescripts`; `Some([])` preserves an empty boundary.
        prescripts: Option<Vec<ScriptPair>>,
    },
    /// A blank space of authored extents; `None` is an absent attribute,
    /// which Core resolves to zero (Core 3.2.5).
    Space(Option<Length>, Option<Length>, Option<Length>),
    /// A string literal (`ms`, Core 3.2.3): the text plus its authored
    /// quote characters; `None` is the MathML default (U+0022).
    StringLiteral {
        text: String,
        left_quote: Option<String>,
        right_quote: Option<String>,
    },
    /// A MathML-3 enclosure around one content child; the notation is the
    /// element's verbatim attribute value (space-separated spellings),
    /// interpreted at layout.
    Menclose {
        notation: Box<str>,
        content: Box<Formula>,
    },
    /// Base with an underscript child, distinct from a subscript.
    Under(Box<Formula>, Box<Formula>),
    /// Base with an overscript child, distinct from a superscript.
    Over(Box<Formula>, Box<Formula>),
    /// Base, underscript and overscript in MathML source order.
    UnderOver(Box<Formula>, Box<Formula>, Box<Formula>),
    /// A square root around one radicand child.
    Sqrt(Box<Formula>),
    /// A radicand with an explicit index child.
    Root(Box<Formula>, Box<Formula>),
    /// Rows of cells (each an anonymous row) in a table or matrix, with the
    /// table's styling vocabulary (the rule spellings, alignments, spacings,
    /// authored width and labeled-row side).
    Table(Vec<Vec<Formula>>, TableStyle),
    /// A bevelled fraction (MathML 3 `mfrac@bevelled`): the children sit on
    /// a diagonal with a slanted divider instead of the axis-aligned rule.
    Bevelled(Box<Formula>, Box<Formula>),
    /// An explicit line break (MathML 3 linebreaking): the row splits and
    /// the optional operator content starts the next line (`before`) or
    /// ends the current one (`after`). `None` content is the bare newline.
    LineBreak {
        content: Option<Box<Formula>>,
        style: LineBreakStyle,
    },
    /// An operator symbol with an implied spacing class.
    Operator(String),
    /// A text or identifier symbol.
    Symbol(String),
    /// Literal text (`mtext`): upright by default — never the Core 3.2.1
    /// single-character identifier italic default, which touches `<mi>`
    /// only — and takes a `mathvariant` from an enclosing style.
    Text(String),
    /// An elementary stack: rows stacked vertically, each a horizontal run
    /// of cells or a horizontal rule, aligned per `stackalign`.
    Stack(StackAlign, Vec<StackRow>),
    /// A long division around its working stack.
    LongDivision(Box<LongDivision>),
    /// A style-conditional (LaTeX `\mathchoice`): the layout renders the
    /// branch its own script level and display style select. No MathML
    /// element expresses it, so the wire refuses it typed.
    MathChoice {
        display: Box<Formula>,
        text: Box<Formula>,
        script: Box<Formula>,
        script_script: Box<Formula>,
    },
}

/// The elementary stack's horizontal alignment (`stackalign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackAlign {
    Left,
    Center,
    Right,
    /// The MathML default: align on the cells' decimal points.
    DecimalPoint,
}

/// A table's rule style: the vertical rules between its columns
/// (`columnlines`), the horizontal rules between its rows (`rowlines`), or
/// the rules around its outer edge (`frame`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableLines {
    /// The MathML default: no rules.
    #[default]
    None,
    /// A solid rule at every column boundary.
    Solid,
    /// A dashed rule at every column boundary (MathML-3 `dashed`).
    Dashed,
}

/// A cell's vertical alignment inside its table row (Core 3.5 `rowalign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAlign {
    Top,
    Center,
    Bottom,
    /// The MathML default: rows align on their baselines.
    Baseline,
}

impl RowAlign {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "top" => Self::Top,
            "center" => Self::Center,
            "bottom" => Self::Bottom,
            "baseline" => Self::Baseline,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "center",
            Self::Bottom => "bottom",
            Self::Baseline => "baseline",
        }
    }
}

/// The side of the `mlabeledtr` labels (`mtable@side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelSide {
    Left,
    Right,
}

impl LabelSide {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// One authored column width (`mtable@columnwidth`, rs#358): a fixed
/// length (a percentage resolves against the width left for columns), the
/// natural widest-cell width (`auto`), or a content-fitting `fit` column
/// that shares a fixed table width's leftover with other `fit` columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColumnWidth {
    Auto,
    Fit,
    Length(Length),
}

impl ColumnWidth {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.trim() {
            "auto" => Self::Auto,
            "fit" => Self::Fit,
            other => Self::Length(Length::parse(other)?),
        })
    }

    pub fn to_css(self) -> String {
        match self {
            Self::Auto => "auto".into(),
            Self::Fit => "fit".into(),
            Self::Length(length) => length.to_css(),
        }
    }
}

/// A table's vertical anchor name (`mtable@align`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableVerticalAlign {
    Axis,
    Top,
    Center,
    Bottom,
    Baseline,
}

impl TableVerticalAlign {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "axis" => Self::Axis,
            "top" => Self::Top,
            "center" => Self::Center,
            "bottom" => Self::Bottom,
            "baseline" => Self::Baseline,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Axis => "axis",
            Self::Top => "top",
            Self::Center => "center",
            Self::Bottom => "bottom",
            Self::Baseline => "baseline",
        }
    }
}

/// The table's vertical alignment (`mtable@align`): about the math axis by
/// default, or anchored to a row (`align="axis 2"`; a negative row number
/// counts from the last row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableAlign {
    pub vertical: TableVerticalAlign,
    pub row: Option<i32>,
}

impl Default for TableAlign {
    fn default() -> Self {
        Self {
            vertical: TableVerticalAlign::Axis,
            row: None,
        }
    }
}

impl TableAlign {
    pub fn parse(value: &str) -> Option<Self> {
        let mut words = value.split_whitespace();
        let vertical = TableVerticalAlign::parse(words.next()?)?;
        let row = match words.next() {
            Some(word) => Some(word.parse::<i32>().ok()?),
            None => None,
        };
        if words.next().is_some() {
            return None;
        }
        Some(Self { vertical, row })
    }

    pub fn to_css(self) -> String {
        match self.row {
            Some(row) => format!("{} {row}", self.vertical.as_str()),
            None => self.vertical.as_str().into(),
        }
    }
}

/// The table's styling vocabulary (Core 3.5 and MathJax's table defaults).
/// An empty alignment or spacing list leaves the layout's defaults in place.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableStyle {
    /// The vertical rules between columns, cycled per boundary; an empty
    /// list draws none.
    pub column_lines: Vec<TableLines>,
    /// The rules around the outer edge.
    pub frame: TableLines,
    /// The horizontal rules between rows, cycled per boundary; an empty
    /// list draws none.
    pub row_lines: Vec<TableLines>,
    /// Per-column horizontal alignment; a short list repeats its last value.
    pub column_align: Vec<ColumnAlign>,
    /// Per-row vertical alignment; a short list repeats its last value.
    pub row_align: Vec<RowAlign>,
    /// Gaps between rows.
    pub row_spacing: Vec<Length>,
    /// Gaps between columns.
    pub column_spacing: Vec<Length>,
    /// The authored table width. A percentage resolves to the natural
    /// width: the renderer has no containing block to resolve it against.
    pub width: Option<Length>,
    /// The side of `mlabeledtr` labels; carried until the label model lands.
    pub side: Option<LabelSide>,
    /// The explicit `mtable@displaystyle` (rs#358): MathJax gives the cells
    /// display style only when the table names it; absent or false keeps
    /// the compact-table inline style.
    pub displaystyle: Option<bool>,
    /// Per-column widths (`mtable@columnwidth`); a short list repeats its
    /// last entry, an empty list means every column is `auto`.
    pub column_width: Vec<ColumnWidth>,
    /// `mtable@equalrows`: every row takes the tallest row's extent.
    pub equal_rows: Option<bool>,
    /// `mtable@equalcolumns`: every column takes the widest column's width.
    pub equal_columns: Option<bool>,
    /// `mtable@align`: the vertical anchor; absent means the math axis.
    pub align: Option<TableAlign>,
    /// `mtable@framespacing`: horizontal then vertical; empty takes
    /// MathJax's 0.4em / 0.5ex default.
    pub frame_spacing: Vec<Length>,
    /// `mtable@minlabelspacing`: the gap between the grid and its labels.
    pub min_label_spacing: Option<Length>,
    /// The `mlabeledtr` labels of the rows (rs#358): one slot per row, an
    /// unlabeled row `None`; the label sits outside the grid on `side`.
    pub labels: Vec<Option<Formula>>,
    /// The display indentation (`math@indentalign`, inherited by the table):
    /// the alignment a display-block labeled table's canvas is laid out in.
    pub indent_align: Option<IndentAlign>,
    /// The display indent shift (`math@indentshift`, inherited by the
    /// table), a length in the MathJax grammar.
    pub indent_shift: Option<Length>,
}

/// The side of an explicit line break its operator content sits on
/// (MathML 3 `linebreakstyle`; the default is `before`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineBreakStyle {
    /// The content starts the next line.
    Before,
    /// The content ends the current line.
    After,
}

/// One elementary-stack row.
#[derive(Debug, Clone, PartialEq)]
pub enum StackRow {
    /// A horizontal run of cells, offset by `position` columns.
    Cells {
        position: Option<i32>,
        cells: Vec<Formula>,
    },
    /// A subgroup whose rows carry a starting `position` and a per-row
    /// `shift`.
    Group {
        position: Option<i32>,
        shift: Option<i32>,
        rows: Vec<StackRow>,
    },
    /// A carries row: cells drawn small above the row they annotate;
    /// `None` content is an explicit `none` placeholder.
    Carries {
        position: Option<i32>,
        /// The group's own `location` default; cells may override it.
        location: Option<CarryLocation>,
        cells: Vec<CarryCell>,
    },
    /// A horizontal rule under the rows above it, starting at `position`
    /// and spanning `length` columns.
    Line {
        position: Option<i32>,
        length: Option<i32>,
    },
}

/// One carries cell: the carry itself plus the strike drawn on the digit
/// below it.
#[derive(Debug, Clone, PartialEq)]
pub struct CarryCell {
    /// `None` preserves an explicit `none` placeholder.
    pub content: Option<Formula>,
    pub crossout: Option<Crossout>,
    /// The carry's placement relative to the digit below (`location`).
    pub location: Option<CarryLocation>,
}

/// The MathML-3 `location` spellings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryLocation {
    N,
    Nw,
    Ne,
    W,
    E,
    S,
    Sw,
    Se,
}

/// The MathML-3 crossout spellings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crossout {
    Updiagonal,
    Downdiagonal,
    Vertical,
    Horizontal,
}

/// A long division (MathML-3 `mlongdiv`): the head children compose per
/// `style` above the working stack.
#[derive(Debug, Clone, PartialEq)]
pub struct LongDivision {
    pub style: LongDivStyle,
    /// Divisor, dividend, result, then the intermediate rows in source
    /// order.
    pub children: Vec<Formula>,
}

/// The `longdivstyle` spellings the corpus carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongDivStyle {
    Lefttop,
    Stackedleftlinetop,
}

/// One ordered subscript/superscript pair in a multiscript construct.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptPair {
    /// `None` preserves an explicit `none` placeholder, not an empty row.
    pub subscript: Option<Box<Formula>>,
    /// `None` preserves an explicit `none` placeholder, not an empty row.
    pub superscript: Option<Box<Formula>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineBreakStyle;
    use serde_json::{json, Map, Value};

    #[test]
    #[should_panic(expected = "UnsupportedField")]
    fn refuses_bootstrap_sequence_spelling() {
        let mut symbol = Map::new();
        symbol.insert("class".into(), Value::from("Math::Symbol"));
        symbol.insert("fields".into(), serde_json::json!({"value": "x"}));
        let mut model = Map::new();
        model.insert("class".into(), Value::from("Math::Formula"));
        model.insert("fields".into(), serde_json::json!({"parameter1": [symbol]}));
        let formula = Formula::from_wire(&model).unwrap();
        assert_eq!(
            formula,
            Formula::Sequence(vec![Formula::Symbol("x".into())])
        );
    }

    #[test]
    fn stack_wire_chain_roundtrips() {
        let stack = Formula::Stack(
            StackAlign::DecimalPoint,
            vec![
                StackRow::Cells {
                    position: None,
                    cells: vec![Formula::Symbol("424".into())],
                },
                StackRow::Line {
                    position: None,
                    length: None,
                },
                StackRow::Cells {
                    position: None,
                    cells: vec![Formula::Symbol("33".into())],
                },
            ],
        );
        let wire = stack.to_wire().unwrap();
        assert_eq!(wire["class"], "Math::Function::Stackrel");
        // The chain: the top row rides parameter_two, the rest rides
        // parameter_one.
        assert_eq!(
            wire["fields"]["parameter_one"]["class"],
            "Math::Function::Stackrel"
        );
        assert_eq!(
            wire["fields"]["parameter_two"]["fields"]["value"][0]["class"],
            "Math::Symbols::Symbol"
        );
        let decoded = Formula::from_wire(wire.as_object().unwrap()).unwrap();
        assert_eq!(decoded, stack);
    }

    #[test]
    fn stack_align_and_positions_cross_in_the_extension_map() {
        let aligned = Formula::Stack(
            StackAlign::Right,
            vec![StackRow::Cells {
                position: Some(1),
                cells: vec![Formula::Symbol("1".into())],
            }],
        );
        let wire = aligned.to_wire().unwrap();
        assert_eq!(wire["fields"]["options"]["position"], 1);
        assert_eq!(wire["fields"]["options"]["stackalign"], "right");
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            aligned
        );
        let rule = Formula::Stack(
            StackAlign::DecimalPoint,
            vec![StackRow::Line {
                position: Some(2),
                length: Some(3),
            }],
        );
        let wire = rule.to_wire().unwrap();
        assert_eq!(wire["fields"]["options"]["position"], 2);
        assert_eq!(wire["fields"]["options"]["length"], 3);
        assert_eq!(Formula::from_wire(wire.as_object().unwrap()).unwrap(), rule);
    }

    #[test]
    fn refuses_unknown_wire_classes() {
        let mut model = Map::new();
        model.insert("class".into(), Value::from("Math::Unknown"));
        model.insert("fields".into(), serde_json::json!({}));
        assert!(Formula::from_wire(&model).is_err());
    }

    #[test]
    fn radical_wire_shapes_match_the_upstream_fixtures() {
        // The portable fixture shape: Sqrt carries only parameter_one; Root
        // carries the index in parameter_one and the radicand in
        // parameter_two (plurimath's order; its writer emits parameter_two
        // first inside mroot).
        let radicand = json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x"}});
        let index = json!({"class": "Math::Symbols::Symbol", "fields": {"value": "3"}});
        let sqrt = json!({"class": "Math::Function::Sqrt", "fields": {"parameter_one": radicand}});
        let formula = Formula::from_wire(sqrt.as_object().unwrap()).unwrap();
        assert_eq!(
            formula,
            Formula::Sqrt(Box::new(Formula::Symbol("x".into())))
        );
        assert_eq!(formula.to_wire().unwrap(), sqrt);
        let root = json!({
            "class": "Math::Function::Root",
            "fields": {"parameter_one": index, "parameter_two": radicand},
        });
        let formula = Formula::from_wire(root.as_object().unwrap()).unwrap();
        assert_eq!(
            formula,
            Formula::Root(
                Box::new(Formula::Symbol("x".into())),
                Box::new(Formula::Symbol("3".into())),
            )
        );
        assert_eq!(formula.to_wire().unwrap(), root);
    }

    #[test]
    fn radicals_refuse_fields_the_tree_cannot_carry() {
        let model = json!({
            "class": "Math::Function::Sqrt",
            "fields": {
                "parameter_one": {"class": "Math::Symbols::Symbol", "fields": {"value": "x"}},
                "hide_function_name": false,
            },
        });
        assert!(Formula::from_wire(model.as_object().unwrap()).is_err());
        let model = json!({
            "class": "Math::Function::Root",
            "fields": {"parameter_one": {"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}},
        });
        assert!(Formula::from_wire(model.as_object().unwrap()).is_err());
    }

    #[test]
    fn table_wire_shapes_match_the_upstream_fixtures() {
        let cell = |text: &str| {
            json!({
                "class": "Math::Function::Td",
                "fields": {
                    "parameter_one": [{"class": "Math::Symbols::Symbol", "fields": {"value": text}}],
                    "parameter_two": null,
                },
            })
        };
        let table = json!({
            "class": "Math::Function::Table",
            "fields": {
                "value": [
                    {"class": "Math::Function::Tr", "fields": {"parameter_one": [cell("1"), cell("2")]}},
                    {"class": "Math::Function::Tr", "fields": {"parameter_one": [cell("3"), cell("4")]}},
                ],
                "open_paren": null,
                "close_paren": null,
                "options": {},
            },
        });
        let formula = Formula::from_wire(table.as_object().unwrap()).unwrap();
        let expected_cell = |text: &str| Formula::Sequence(vec![Formula::Symbol(text.into())]);
        assert_eq!(
            formula,
            Formula::Table(
                vec![
                    vec![expected_cell("1"), expected_cell("2")],
                    vec![expected_cell("3"), expected_cell("4")],
                ],
                TableStyle::default(),
            )
        );
        // The minimal emitted shape reparses to the same tree.
        let minimal = formula.to_wire().unwrap();
        assert_eq!(
            Formula::from_wire(minimal.as_object().unwrap()).unwrap(),
            formula
        );
    }

    #[test]
    fn fence_operators_keep_their_paren_classes() {
        let lround = json!({"class": "Math::Symbols::Paren::Lround", "fields": {"value": null}});
        let formula = Formula::from_wire(lround.as_object().unwrap()).unwrap();
        assert_eq!(formula, Formula::Operator("(".into()));
        assert_eq!(formula.to_wire().unwrap(), lround);
        // Both square-bracket classes carry the same character; decoding
        // collapses them, encoding uses the primary spelling.
        for class in ["Lsquare", "Lbrack"] {
            let wire = json!({
                "class": format!("Math::Symbols::Paren::{class}"),
                "fields": {"value": null},
            });
            assert_eq!(
                Formula::from_wire(wire.as_object().unwrap()).unwrap(),
                Formula::Operator("[".into())
            );
        }
        let back = json!({"class": "Math::Symbols::Paren::Lsquare", "fields": {"value": null}});
        assert_eq!(Formula::Operator("[".into()).to_wire().unwrap(), back);
    }

    #[test]
    fn tables_refuse_options_the_tree_cannot_carry() {
        let rows = json!({"class": "Math::Function::Tr", "fields": {"parameter_one": []}});
        let fence = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [rows], "open_paren": {"class": "Math::Symbols::Paren::Lsquare", "fields": {"value": null}}},
        });
        assert_eq!(
            Formula::from_wire(fence.as_object().unwrap()).unwrap(),
            Formula::Sequence(vec![
                Formula::Operator("[".into()),
                Formula::Table(vec![vec![]], TableStyle::default()),
            ])
        );
        let unknown = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [rows], "options": {"columnlines": "dotted"}},
        });
        assert!(Formula::from_wire(unknown.as_object().unwrap()).is_err());
        // The rule spellings and the alignment lists ride the options map now
        // (rs#161); an unknown spelling inside a known key still refuses.
        let rowlines = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [rows], "options": {"rowlines": "solid"}},
        });
        let formula = Formula::from_wire(rowlines.as_object().unwrap()).unwrap();
        assert_eq!(
            formula,
            Formula::Table(
                vec![vec![]],
                TableStyle {
                    row_lines: vec![TableLines::Solid],
                    ..TableStyle::default()
                },
            )
        );
        let dotted = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [rows], "options": {"rowlines": "dotted"}},
        });
        assert!(Formula::from_wire(dotted.as_object().unwrap()).is_err());
        // A malformed row position holding a bare node is one cell.
        let bare_cell = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [{"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}]},
        });
        assert_eq!(
            Formula::from_wire(bare_cell.as_object().unwrap()).unwrap(),
            Formula::Table(
                vec![vec![Formula::Symbol("x".into())]],
                TableStyle::default()
            )
        );
    }

    #[test]
    fn table_columnlines_ride_the_options_map() {
        let cell = json!({
            "class": "Math::Function::Td",
            "fields": {"parameter_one": [{"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}]},
        });
        let row = json!({
            "class": "Math::Function::Tr",
            "fields": {"parameter_one": [cell]},
        });
        let solid = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [row], "options": {"columnlines": "solid"}},
        });
        let expected = Formula::Table(
            vec![vec![Formula::Sequence(vec![Formula::Symbol("x".into())])]],
            TableStyle {
                column_lines: vec![TableLines::Solid],
                ..TableStyle::default()
            },
        );
        assert_eq!(
            Formula::from_wire(solid.as_object().unwrap()).unwrap(),
            expected
        );
        // The minimal emission keeps the rules; the default omits the map.
        assert_eq!(
            expected.to_wire().unwrap(),
            json!({
                "class": "Math::Function::Table",
                "fields": {
                    "value": [{
                        "class": "Math::Function::Tr",
                        "fields": {"parameter_one": [{
                            "class": "Math::Function::Td",
                            "fields": {"parameter_one": [{"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}]},
                        }]},
                    }],
                    "options": {"columnlines": "solid"},
                },
            })
        );
        let plain = Formula::Table(
            vec![vec![Formula::Sequence(vec![Formula::Symbol("x".into())])]],
            TableStyle::default(),
        );
        assert_eq!(
            Formula::from_wire(plain.to_wire().unwrap().as_object().unwrap()).unwrap(),
            plain
        );
        assert!(plain.to_wire().unwrap()["fields"].get("options").is_none());
    }

    #[test]
    fn table_dashed_rules_cross_the_wire() {
        // The dashed spelling rides the two rule slots the envelope carries.
        let dashed = Formula::Table(
            Vec::new(),
            TableStyle {
                column_lines: vec![TableLines::Dashed],
                frame: TableLines::Dashed,
                ..TableStyle::default()
            },
        );
        let wire = json!({
            "class": "Math::Function::Table",
            "fields": {"value": [], "options": {"columnlines": "dashed", "frame": "dashed"}},
        });
        assert_eq!(dashed.to_wire().unwrap(), wire);
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            dashed
        );
        let mut foreign = wire.clone();
        foreign["fields"]["options"]["frame"] = json!("dotted");
        assert_eq!(
            Formula::from_wire(foreign.as_object().unwrap()).unwrap_err(),
            WireError {
                code: WireErrorCode::UnsupportedField,
                path: "/fields/options/frame".into(),
            }
        );
    }

    #[test]
    fn linebreak_rides_the_upstream_linebreak_class() {
        let bare = json!({
            "class": "Math::Function::Linebreak",
            "fields": {"parameter_one": null},
        });
        assert_eq!(
            Formula::from_wire(bare.as_object().unwrap()).unwrap(),
            Formula::LineBreak {
                content: None,
                style: LineBreakStyle::Before
            }
        );
        let carried = json!({
            "class": "Math::Function::Linebreak",
            "fields": {
                "parameter_one": {"class": "Math::Symbols::Symbol", "fields": {"value": "="}},
                "attributes": {"linebreakstyle": "after"},
            },
        });
        let expected = Formula::LineBreak {
            content: Some(Box::new(Formula::Symbol("=".into()))),
            style: LineBreakStyle::After,
        };
        assert_eq!(
            Formula::from_wire(carried.as_object().unwrap()).unwrap(),
            expected
        );
        let wire = expected.to_wire().unwrap();
        assert_eq!(
            wire["fields"]["attributes"],
            json!({"linebreakstyle": "after"})
        );
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            expected
        );
        // The default style carries the empty attributes map.
        let plain = Formula::LineBreak {
            content: None,
            style: LineBreakStyle::Before,
        };
        assert_eq!(plain.to_wire().unwrap()["fields"]["attributes"], json!({}));
        // An empty payload crosses as the conversion's empty Symbol token.
        let empty_payload = Formula::LineBreak {
            content: Some(Box::new(Formula::Sequence(Vec::new()))),
            style: LineBreakStyle::Before,
        };
        let wire = empty_payload.to_wire().unwrap();
        assert_eq!(
            wire["fields"]["parameter_one"],
            json!({"class": "Math::Symbols::Symbol", "fields": {"value": null}})
        );
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            empty_payload
        );
        // Foreign attribute keys and non-string spellings refuse; an empty
        // map is plurimath's attribute-free record of the break.
        let foreign = json!({
            "class": "Math::Function::Linebreak",
            "fields": {"parameter_one": null, "attributes": {"align": "center"}},
        });
        assert!(Formula::from_wire(foreign.as_object().unwrap()).is_err());
        let empty = json!({
            "class": "Math::Function::Linebreak",
            "fields": {"parameter_one": null, "attributes": {}},
        });
        assert_eq!(
            Formula::from_wire(empty.as_object().unwrap()).unwrap(),
            Formula::LineBreak {
                content: None,
                style: LineBreakStyle::Before
            }
        );
        let mspace = json!({
            "class": "Math::Function::Linebreak",
            "fields": {"parameter_one": null, "attributes": {"linebreak": "newline"}},
        });
        assert_eq!(
            Formula::from_wire(mspace.as_object().unwrap()).unwrap(),
            Formula::LineBreak {
                content: None,
                style: LineBreakStyle::Before
            }
        );
        let spelled = json!({
            "class": "Math::Function::Linebreak",
            "fields": {"parameter_one": null, "attributes": {"linebreakstyle": 3}},
        });
        assert!(Formula::from_wire(spelled.as_object().unwrap()).is_err());
    }

    #[test]
    fn frac_options_carry_bevelled() {
        let child = json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x"}});
        let bevelled = json!({
            "class": "Math::Function::Frac",
            "fields": {
                "parameter_one": child,
                "parameter_two": child,
                "options": {"bevelled": "true"},
            },
        });
        let expected = Formula::Bevelled(
            Box::new(Formula::Symbol("x".into())),
            Box::new(Formula::Symbol("x".into())),
        );
        assert_eq!(
            Formula::from_wire(bevelled.as_object().unwrap()).unwrap(),
            expected
        );
        let wire = expected.to_wire().unwrap();
        assert_eq!(wire["fields"]["options"], json!({"bevelled": "true"}));
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            expected
        );
        // The plain fraction keeps the two-field shape.
        let plain = Formula::Fraction(
            Box::new(Formula::Symbol("x".into())),
            Box::new(Formula::Symbol("x".into())),
        );
        assert!(plain.to_wire().unwrap()["fields"].get("options").is_none());
        // linethickness is the ruleless fraction's spelling: zero is the
        // barless fraction (which encodes back the same way), any other
        // length draws the rule.
        let barless = json!({
            "class": "Math::Function::Frac",
            "fields": {
                "parameter_one": child,
                "parameter_two": child,
                "options": {"linethickness": "0"},
            },
        });
        let expected_barless = Formula::FractionNoBar(
            Box::new(Formula::Symbol("x".into())),
            Box::new(Formula::Symbol("x".into())),
        );
        assert_eq!(
            Formula::from_wire(barless.as_object().unwrap()).unwrap(),
            expected_barless
        );
        let wire = expected_barless.to_wire().unwrap();
        assert_eq!(wire["fields"]["options"], json!({"linethickness": "0"}));
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            expected_barless
        );
        let thin = json!({
            "class": "Math::Function::Frac",
            "fields": {
                "parameter_one": child,
                "parameter_two": child,
                "options": {"linethickness": "thick"},
            },
        });
        assert_eq!(
            Formula::from_wire(thin.as_object().unwrap()).unwrap(),
            plain
        );
        // Unknown option keys refuse; an unreadable linethickness spelling
        // is ignored (the default rule), as MathML ignores invalid values.
        let foreign = json!({
            "class": "Math::Function::Frac",
            "fields": {
                "parameter_one": child,
                "parameter_two": child,
                "options": {"weight": "bold"},
            },
        });
        assert!(Formula::from_wire(foreign.as_object().unwrap()).is_err());
        let unreadable = json!({
            "class": "Math::Function::Frac",
            "fields": {
                "parameter_one": child,
                "parameter_two": child,
                "options": {"linethickness": "verythick"},
            },
        });
        assert_eq!(
            Formula::from_wire(unreadable.as_object().unwrap()).unwrap(),
            plain
        );
        let spelled = json!({
            "class": "Math::Function::Frac",
            "fields": {
                "parameter_one": child,
                "parameter_two": child,
                "options": {"bevelled": 1},
            },
        });
        assert!(Formula::from_wire(spelled.as_object().unwrap()).is_err());
    }

    #[test]
    fn plurimath_vocabulary_shapes_decode_to_the_native_tree() {
        let symbol =
            |text: &str| json!({"class": "Math::Symbols::Symbol", "fields": {"value": text}});
        // Fenced: delimiter nodes, content array, empty options; separators
        // cycle between children.
        let fenced = json!({
            "class": "Math::Function::Fenced",
            "fields": {
                "parameter_one": {"class": "Math::Symbols::Paren::Lround", "fields": {"value": null}},
                "parameter_two": [symbol("a"), symbol("b"), symbol("c")],
                "parameter_three": {"class": "Math::Symbols::Paren::Rround", "fields": {"value": null}},
                "options": {"separators": ";+"},
            },
        });
        assert_eq!(
            Formula::from_wire(fenced.as_object().unwrap()).unwrap(),
            Formula::Sequence(vec![
                Formula::Operator("(".into()),
                Formula::Symbol("a".into()),
                Formula::Operator(";".into()),
                Formula::Symbol("b".into()),
                Formula::Operator("+".into()),
                Formula::Symbol("c".into()),
                Formula::Operator(")".into()),
            ])
        );
        // Accent classes: the class fixes the accent operator; the
        // attributes map is descriptive.
        for (class, accent, under) in [
            ("Math::Function::Hat", "^", false),
            ("Math::Function::Bar", "\u{00af}", false),
            ("Math::Function::Tilde", "~", false),
            ("Math::Function::Obrace", "\u{23de}", false),
            ("Math::Function::Ul", "_", true),
        ] {
            let node = json!({
                "class": class,
                "fields": {"parameter_one": symbol("x"), "attributes": {"accent": true}},
            });
            let content = Box::new(Formula::Symbol("x".into()));
            let accent = Box::new(Formula::Operator(accent.into()));
            let construct = if under {
                Formula::Under(content, accent)
            } else {
                Formula::Over(content, accent)
            };
            let expected = Formula::Styled {
                style: crate::PresentationStyle {
                    accent: Some(true),
                    ..crate::PresentationStyle::default()
                },
                content: Box::new(construct),
            };
            assert_eq!(
                Formula::from_wire(node.as_object().unwrap()).unwrap(),
                expected,
                "{class}"
            );
        }
        // A null slot is an empty row (plurimath's absent / <none/> child).
        let power = json!({
            "class": "Math::Function::Power",
            "fields": {"parameter_one": symbol("x"), "parameter_two": null},
        });
        assert_eq!(
            Formula::from_wire(power.as_object().unwrap()).unwrap(),
            Formula::Superscript(
                Box::new(Formula::Symbol("x".into())),
                Box::new(Formula::Sequence(Vec::new())),
            )
        );
        // mstack: the Stackrel carrying a row array behind a null second
        // parameter is a Stack.
        let stack = json!({
            "class": "Math::Function::Stackrel",
            "fields": {
                "parameter_one": {
                    "class": "Math::Formula",
                    "fields": {"value": [
                        symbol("12"),
                        {"class": "Math::Function::Msline", "fields": {"parameter_one": null}},
                        symbol("3"),
                    ]},
                },
                "parameter_two": null,
            },
        });
        assert_eq!(
            Formula::from_wire(stack.as_object().unwrap()).unwrap(),
            Formula::Stack(
                StackAlign::DecimalPoint,
                vec![
                    StackRow::Cells {
                        position: None,
                        cells: vec![Formula::Symbol("12".into())],
                    },
                    StackRow::Line {
                        position: None,
                        length: None,
                    },
                    StackRow::Cells {
                        position: None,
                        cells: vec![Formula::Symbol("3".into())],
                    },
                ],
            )
        );
        // Prod with both limits; a generic Nary sign.
        let prod = json!({
            "class": "Math::Function::Prod",
            "fields": {"parameter_one": symbol("i"), "parameter_two": symbol("n"), "parameter_three": null},
        });
        assert_eq!(
            Formula::from_wire(prod.as_object().unwrap()).unwrap(),
            Formula::Sequence(vec![Formula::UnderOver(
                Box::new(Formula::Operator("\u{220f}".into())),
                Box::new(Formula::Symbol("i".into())),
                Box::new(Formula::Symbol("n".into())),
            )])
        );
        // Msgroup outside a stack is its row.
        let group = json!({
            "class": "Math::Function::Msgroup",
            "fields": {"parameter_one": [symbol("a"), symbol("b")]},
        });
        assert_eq!(
            Formula::from_wire(group.as_object().unwrap()).unwrap(),
            Formula::Sequence(vec![
                Formula::Symbol("a".into()),
                Formula::Symbol("b".into()),
            ])
        );
    }

    #[test]
    fn mpadded_pseudo_units_and_table_rule_lists_cross_the_wire() {
        let symbol = json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x"}});
        let padded = json!({
            "class": "Math::Function::Mpadded",
            "fields": {
                "parameter_one": symbol,
                "options": {"height": "150% height", "width": "3 width", "depth": "0.5 depth"},
            },
        });
        let formula = Formula::from_wire(padded.as_object().unwrap()).unwrap();
        match &formula {
            Formula::PaddedBox {
                height,
                width,
                depth,
                ..
            } => {
                assert_eq!(
                    height.map(|extent| (extent.value, extent.unit)),
                    Some((Some(150.0), PaddedUnit::Percent))
                );
                assert_eq!(
                    width.map(|extent| (extent.value, extent.unit)),
                    Some((Some(3.0), PaddedUnit::Width))
                );
                assert_eq!(
                    depth.map(|extent| (extent.value, extent.unit)),
                    Some((Some(0.5), PaddedUnit::Depth))
                );
            }
            other => panic!("expected PaddedBox, got {other:?}"),
        }
        let wire = formula.to_wire().unwrap();
        assert_eq!(wire["fields"]["options"]["height"], json!("150%height"));
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            formula
        );
        let table = json!({
            "class": "Math::Function::Table",
            "fields": {
                "value": [{"class": "Math::Function::Tr", "fields": {"parameter_one": []}}],
                "options": {"rowlines": "solid none", "columnlines": "dashed"},
            },
        });
        let formula = Formula::from_wire(table.as_object().unwrap()).unwrap();
        let Formula::Table(_, style) = &formula else {
            panic!("expected Table");
        };
        assert_eq!(style.row_lines, vec![TableLines::Solid, TableLines::None]);
        assert_eq!(style.column_lines, vec![TableLines::Dashed]);
        let wire = formula.to_wire().unwrap();
        assert_eq!(wire["fields"]["options"]["rowlines"], json!("solid none"));
        assert_eq!(wire["fields"]["options"]["columnlines"], json!("dashed"));
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            formula
        );
    }
}

#[cfg(test)]
mod fraction_rule_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fraction_rule_reads_mathjax_length2em_spellings() {
        assert_eq!(
            FractionRule::parse("thin"),
            Some(FractionRule::Named(RuleThickness::Thin))
        );
        assert_eq!(
            FractionRule::parse("thick"),
            Some(FractionRule::Named(RuleThickness::Thick))
        );
        // A unitless number is MathJax's 0.06 em fallback multiple.
        assert_eq!(FractionRule::parse("5"), Some(FractionRule::Multiple(5.0)));
        assert_eq!(
            FractionRule::parse("0.5"),
            Some(FractionRule::Multiple(0.5))
        );
        // A percentage is its share of that fallback; `q` is unitless.
        assert_eq!(
            FractionRule::parse("200%"),
            Some(FractionRule::Multiple(2.0))
        );
        assert_eq!(FractionRule::parse("2q"), Some(FractionRule::Multiple(2.0)));
        assert_eq!(
            FractionRule::parse("3px"),
            Some(FractionRule::Length(Length {
                value: 3.0,
                unit: LengthUnit::Px
            }))
        );
        assert_eq!(
            FractionRule::parse("0.5em"),
            Some(FractionRule::Length(Length {
                value: 0.5,
                unit: LengthUnit::Em
            }))
        );
        assert_eq!(FractionRule::parse("verythick"), None);
        for spelling in [
            "thin", "medium", "thick", "5", "0.5", "200%", "3px", "0.5em",
        ] {
            let rule = FractionRule::parse(spelling).unwrap();
            assert_eq!(FractionRule::parse(&rule.spelling()), Some(rule));
        }
    }

    #[test]
    fn fraction_hints_round_trip_through_the_wire() {
        let child = json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x"}});
        let styled = json!({
            "class": "Math::Formula::Styled",
            "fields": {
                "hints": {
                    "numalign": "left",
                    "denomalign": "right",
                    "linethickness": "thick",
                },
                "value": [{
                    "class": "Math::Function::Frac",
                    "fields": {"parameter_one": child, "parameter_two": child},
                }],
            },
        });
        let formula = Formula::from_wire(styled.as_object().unwrap()).unwrap();
        let Formula::Styled { style, content } = &formula else {
            panic!("expected Styled, got {formula:?}");
        };
        assert_eq!(style.numerator_align, Some(ColumnAlign::Left));
        assert_eq!(style.denominator_align, Some(ColumnAlign::Right));
        assert_eq!(
            style.fraction_rule,
            Some(FractionRule::Named(RuleThickness::Thick))
        );
        assert!(matches!(**content, Formula::Fraction(..)));
        let wire = formula.to_wire().unwrap();
        assert_eq!(
            wire["fields"]["hints"],
            json!({"numalign": "left", "denomalign": "right", "linethickness": "thick"})
        );
        assert_eq!(
            Formula::from_wire(wire.as_object().unwrap()).unwrap(),
            formula
        );
        let barless = json!({
            "class": "Math::Formula::Styled",
            "fields": {
                "hints": {"numalign": "left"},
                "value": [{
                    "class": "Math::Function::Frac",
                    "fields": {
                        "parameter_one": child,
                        "parameter_two": child,
                        "options": {"linethickness": "0"},
                    },
                }],
            },
        });
        assert!(Formula::from_wire(barless.as_object().unwrap()).is_ok());
    }
}
