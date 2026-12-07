//! Validate every attribute before traversing a presentation subtree.

use logifos_model::{
    ColumnAlign, IndentAlign, MathColor, MathDisplay, MathSpace, MathVariant, PresentationStyle,
    RowAlign, ScriptLevel,
};

use super::{parse_length, refusal, Element, TransformError, TransformErrorKind};

pub(super) fn attributes(
    element: &Element,
    location: &str,
) -> Result<PresentationStyle, TransformError> {
    let mut style = PresentationStyle::default();
    let grouping = matches!(
        element.name.local.as_str(),
        "math" | "mrow" | "mstyle" | "merror" | "mpadded" | "mphantom"
    );
    for (index, attribute) in element.attributes.iter().enumerate() {
        let value = &attribute.value;
        // Namespace declarations identify names; identifiers and
        // semantic-annotation attributes carry no presentation data. All
        // drop here.
        if attribute.name.local == "xmlns"
            || attribute.name.prefix.as_deref() == Some("xmlns")
            || matches!(
                attribute.name.local.as_str(),
                "xref" | "intent" | "id" | "class" | "style" | "href"
            )
        {
            continue;
        }
        let valid = attribute.name.namespace.is_none()
            && match attribute.name.local.as_str() {
                "display" if element.name.local == "math" => {
                    style.display = if value.eq_ignore_ascii_case("block") {
                        Some(MathDisplay::Block)
                    } else if value.eq_ignore_ascii_case("inline") {
                        Some(MathDisplay::Inline)
                    } else {
                        None
                    };
                    style.display.is_some()
                }
                "displaystyle" if grouping => {
                    style.displaystyle = if value.eq_ignore_ascii_case("true") {
                        Some(true)
                    } else if value.eq_ignore_ascii_case("false") {
                        Some(false)
                    } else {
                        None
                    };
                    style.displaystyle.is_some()
                }
                "scriptlevel" if grouping => {
                    style.script_level = script_level(value);
                    style.script_level.is_some()
                }
                // A token's mathvariant styles the token itself.
                "mathvariant" if grouping || is_token(&element.name.local) => {
                    style.math_variant = MathVariant::parse(value);
                    style.math_variant.is_some()
                }
                "mathcolor" | "color" if grouping || is_token(&element.name.local) => {
                    // "color" is the legacy alias of mathcolor.
                    style.math_color = MathColor::parse(value);
                    style.math_color.is_some()
                }
                // Core 3.3.6.2: the painted panel behind the content. The
                // scoped vocabulary is the container family plus mspace.
                "mathbackground" if grouping || element.name.local == "mspace" => {
                    style.math_background = MathColor::parse(value);
                    style.math_background.is_some()
                }
                // The legacy CSS aliases ride the same variant vocabulary:
                // bold and italic map onto mathvariant; "normal" is the
                // unstyled default and carries nothing.
                "fontweight" if grouping || is_token(&element.name.local) => {
                    match value.as_str() {
                        "bold" => style.math_variant = MathVariant::parse("bold"),
                        "normal" => style.math_variant = None,
                        _ => return Err(attribute_error(element, location, index)),
                    }
                    true
                }
                "fontstyle" if grouping || is_token(&element.name.local) => {
                    match value.as_str() {
                        "italic" => style.math_variant = MathVariant::parse("italic"),
                        "normal" => style.math_variant = None,
                        _ => return Err(attribute_error(element, location, index)),
                    }
                    true
                }
                // Core 3.2.3: the literal's quote characters. The ms token
                // arm reads them; any spelling is a quote, the empty string
                // included.
                "lquote" | "rquote" if element.name.local == "ms" => true,
                // Semantic operator roles (Core 3.2.4): they select the
                // dictionary entry, never the rendering, so they drop.
                "fence" | "separator" | "form" if element.name.local == "mo" => true,
                // The legacy display alias (MathML 1).
                "mode" if element.name.local == "math" => {
                    style.display = if value.eq_ignore_ascii_case("display") {
                        Some(MathDisplay::Block)
                    } else {
                        None
                    };
                    style.display.is_some()
                }
                // The underscript accent flag: admitted like its mover
                // counterpart until the layout models the accent shift.
                "accentunder" if element.name.local == "munder" => {
                    matches!(value.as_str(), "true" | "false")
                }
                // Stretch bounds ride with mo@maxsize's treatment: the
                // model admits them; the stretch engine keeps its own
                // defaults until it consumes explicit dimensions.
                "minsize" if element.name.local == "mo" => parse_length(value).is_some(),
                "maxsize" if element.name.local == "mstyle" => parse_length(value).is_some(),
                "lspace" if element.name.local == "mo" => {
                    // The operator's left space mirrors rspace: plurimath
                    // stamps lspace defaults too; only a non-default named
                    // space or length retains.
                    if is_medium_space_stamp(value) {
                        true
                    } else {
                        style.left_space = MathSpace::parse(value);
                        style.left_space.is_some()
                    }
                }
                // The explicit limits posture (Core 3.2.4): overrides the
                // operator dictionary's movablelimits property.
                "movablelimits" if element.name.local == "mo" => {
                    style.movable_limits = match value.as_str() {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    };
                    style.movable_limits.is_some()
                }
                // The explicit axis symmetry (Core 3.2.4): the stretch
                // engine already centers on the math axis.
                "symmetric" if element.name.local == "mo" => {
                    style.symmetric = match value.as_str() {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    };
                    style.symmetric.is_some()
                }
                // The explicit stretch posture: false forces the fixed
                // form at the fence re-lay.
                "stretchy" if element.name.local == "mo" => {
                    style.stretchy = match value.as_str() {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    };
                    style.stretchy.is_some()
                }
                "rspace" if element.name.local == "mo" => {
                    // Plurimath stamps the rounded thick-space default
                    // (0.2778em = 5/18 em) on every operator it serializes;
                    // the stamp carries nothing, so it drops instead of
                    // refusing. Named spaces retain; any other length stays
                    // an explicit refusal until the spacing model carries
                    // dimensions.
                    if is_medium_space_stamp(value) {
                        true
                    } else {
                        style.right_space = MathSpace::parse(value);
                        style.right_space.is_some()
                    }
                }
                "accent" if matches!(element.name.local.as_str(), "mover" | "munderover") => {
                    style.accent = match value.as_str() {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    };
                    style.accent.is_some()
                }
                // A cell's own alignments (Core 3.5) override its column's
                // and its row's.
                "columnalign" if element.name.local == "mtd" => {
                    style.column_align = ColumnAlign::parse(value);
                    style.column_align.is_some()
                }
                "rowalign" if element.name.local == "mtd" => {
                    style.row_align = RowAlign::parse(value);
                    style.row_align.is_some()
                }
                // The fraction child alignments (Core 3.3.2): the fraction
                // layout places each child on the grid accordingly.
                "numalign" if element.name.local == "mfrac" => {
                    style.numerator_align = ColumnAlign::parse(value);
                    style.numerator_align.is_some()
                }
                "denomalign" if element.name.local == "mfrac" => {
                    style.denominator_align = ColumnAlign::parse(value);
                    style.denominator_align.is_some()
                }
                // The display-math indentation (Core 3.5): the value belongs
                // to the embedding page, so it is carried and written back;
                // the formula's own box does not move.
                "indentalign" if element.name.local == "math" => {
                    style.indent_align = IndentAlign::parse(value);
                    style.indent_align.is_some()
                }
                // The script-size floor rides mstyle into layout (Core
                // 3.1.4); a length-percentage resolves against the size.
                "scriptminsize" if element.name.local == "mstyle" => {
                    style.script_min_size = parse_length(value);
                    style.script_min_size.is_some()
                }
                // The mstyle absolute size (Core 3.1.4): a positive
                // length-percentage; the keywords are the inherited size.
                "mathsize" if element.name.local == "mstyle" => {
                    // "normal" is the inherited size. MathML-3's "small" and
                    // "big" leave the proportions unspecified, and Core
                    // admits only a length-percentage: MathJax 4 gives them
                    // no effect, so they carry nothing like "normal".
                    if ["normal", "small", "big"]
                        .iter()
                        .any(|keyword| value.eq_ignore_ascii_case(keyword))
                    {
                        true
                    } else {
                        style.math_size = positive_length(value);
                        style.math_size.is_some()
                    }
                }
                // The script-size multiplier (Core 3.1.4): a positive number.
                "scriptsizemultiplier" if element.name.local == "mstyle" => {
                    style.script_size_multiplier = positive_number(value);
                    style.script_size_multiplier.is_some()
                }
                // The stretch ceiling rides mo into layout (Core 3.2.4).
                "maxsize" if element.name.local == "mo" => {
                    style.max_size = parse_length(value);
                    style.max_size.is_some()
                }
                // columnlines="none" is the table default and carries
                // nothing; "solid" and "dashed" ride the tree's TableLines.
                // Any other spelling (per-column lists) stays a refusal.
                "columnlines" if element.name.local == "mtable" => {
                    matches!(value.as_str(), "none" | "solid" | "dashed")
                }
                // The horizontal rules take the same three spellings; an
                // empty list carries nothing.
                "rowlines" if element.name.local == "mtable" => {
                    value.is_empty() || matches!(value.as_str(), "none" | "solid" | "dashed")
                }
                // The table's per-column/row alignment lists (Core 3.5):
                // every token must be a known spelling; the mtable arm
                // carries the values, and an empty list carries nothing.
                "columnalign" if element.name.local == "mtable" => {
                    value.is_empty()
                        || value
                            .split_whitespace()
                            .all(|token| ColumnAlign::parse(token).is_some())
                }
                "rowalign" if element.name.local == "mtable" => {
                    value.is_empty()
                        || value
                            .split_whitespace()
                            .all(|token| RowAlign::parse(token).is_some())
                }
                // The table's row and column gaps: length lists, and an
                // empty list carries nothing.
                "rowspacing" | "columnspacing" if element.name.local == "mtable" => {
                    value.is_empty()
                        || value
                            .split_whitespace()
                            .all(|token| parse_length(token).is_some())
                }
                // The authored width: a nonnegative length. A percentage
                // stays a refusal, since the renderer has no containing
                // block to resolve it against.
                "width" if element.name.local == "mtable" => {
                    parse_length(value).is_some_and(|length| {
                        length.value.is_finite()
                            && length.value >= 0.0
                            && length.unit != logifos_model::LengthUnit::Percent
                    })
                }
                // The labeled-row side (Core 3.5.6).
                "side" if element.name.local == "mtable" => {
                    matches!(value.as_str(), "left" | "right")
                }
                // frame="none" is the table default and carries nothing;
                // "solid" and "dashed" ride the tree's outer-edge rules.
                // Any other spelling stays a refusal.
                "frame" if element.name.local == "mtable" => {
                    matches!(value.as_str(), "none" | "solid" | "dashed")
                }
                // mspace's extents are content, consumed by the mspace arm
                // (Core 3.2.5); presentation just admits them here.
                "width" | "height" | "depth" if element.name.local == "mspace" => true,
                // mpadded's five extents are box metrics the mpadded arm
                // parses; the walk only admits them (Core 3.3.6.2).
                "width" | "height" | "depth" if element.name.local == "mpadded" => true,
                "lspace" | "voffset" if element.name.local == "mpadded" => true,
                // A layout-owned hint: the model keeps the fraction's
                // structure, the thickness stays with the layout batch.
                "linethickness" if element.name.local == "mfrac" => true,
                // The explicit newline rides the mo's own token arm (the
                // tree's LineBreak); the hint-only linebreaking spellings
                // carry nothing — the engine breaks nowhere on its own.
                "linebreak" if element.name.local == "mo" => {
                    matches!(
                        value.as_str(),
                        "newline" | "nobreak" | "good" | "bad" | "auto"
                    )
                }
                // linebreakstyle without a newline is dropped with the mo
                // (plurimath's parse drops it too); the mo token arm reads
                // it back when the break is explicit.
                "linebreakstyle" if element.name.local == "mo" => {
                    matches!(value.as_str(), "before" | "after" | "infix" | "midpoint")
                }
                // An mspace's linebreak hint admits the same spellings as
                // the mo; the hint spellings carry nothing, and the explicit
                // newline keeps its own slice until the mspace arm rides it.
                "linebreak" if element.name.local == "mspace" => {
                    matches!(
                        value.as_str(),
                        "newline" | "nobreak" | "good" | "bad" | "auto"
                    )
                }
                // MathML-3 3.7.1: the action type names the interaction and
                // has no effect on a static render; `selection` is a positive
                // integer naming the child shown, which the maction arm
                // reads.
                "actiontype" if element.name.local == "maction" => true,
                "selection" if element.name.local == "maction" => {
                    matches!(value.trim().parse::<usize>(), Ok(index) if index > 0)
                }
                // The alignment markers are read as empty, so their own
                // hints carry nothing with them: the marker's edge, and the
                // group alignment list on the marker, the table, its rows
                // and its cells.
                "edge" if element.name.local == "malignmark" => {
                    matches!(value.as_str(), "left" | "right")
                }
                "groupalign"
                    if matches!(
                        element.name.local.as_str(),
                        "maligngroup" | "mtable" | "mtr" | "mlabeledtr" | "mtd"
                    ) =>
                {
                    groupalign_ok(value)
                }
                // MathML-3's decimal alignment character for
                // stackalign="decimalpoint": one character. The stack pass
                // aligns on the cell's right edge, so it carries nothing.
                "decimalpoint" if element.name.local == "mstyle" => value.chars().count() == 1,
                // Core 2.1.5 lists `dir` among the attributes common to every
                // element. The direction belongs to the embedding page: the
                // engine lays every formula out left to right, as MathJax's
                // output does, so both spellings carry nothing.
                "dir"
                    if ["ltr", "rtl"]
                        .iter()
                        .any(|way| value.eq_ignore_ascii_case(way)) =>
                {
                    true
                }
                // bevelled flips the fraction's layout; both boolean
                // spellings are accepted and the mfrac arm consumes it.
                "bevelled" if element.name.local == "mfrac" => {
                    matches!(value.as_str(), "true" | "false")
                }
                // The elementary-stack geometry hints are consumed by the
                // mstack/msrow/msgroup arms (the model carries them).
                "stackalign" if element.name.local == "mstack" => true,
                "position"
                    if matches!(
                        element.name.local.as_str(),
                        "msrow" | "msgroup" | "mscarries"
                    ) =>
                {
                    true
                }
                "shift" if element.name.local == "msgroup" => true,
                "length" if element.name.local == "msline" => true,
                "crossout" if matches!(element.name.local.as_str(), "mscarries" | "mscarry") => {
                    true
                }
                "location" if matches!(element.name.local.as_str(), "mscarries" | "mscarry") => {
                    true
                }
                "longdivstyle" if element.name.local == "mlongdiv" => true,
                _ => false,
            };
        if !valid {
            return Err(attribute_error(element, location, index));
        }
    }
    Ok(style)
}

pub(super) fn attribute_error(element: &Element, location: &str, index: usize) -> TransformError {
    let mut error = refusal(
        TransformErrorKind::UnsupportedAttribute,
        element,
        &format!("{location}/attributes/{index}"),
    );
    error.attribute = Some(Box::new(element.attributes[index].name.clone()));
    error
}

/// Plurimath's operator rspace stamp: the thick space (5/18 em), emitted
/// rounded to four decimal places.
fn is_medium_space_stamp(value: &str) -> bool {
    value
        .trim()
        .strip_suffix("em")
        .and_then(|number| number.parse::<f64>().ok())
        .is_some_and(|em| (em - 5.0 / 18.0).abs() < 1e-4)
}

/// A CSS length-percentage a font size can take: zero and negative sizes
/// are invalid.
fn positive_length(value: &str) -> Option<logifos_model::Length> {
    let length = parse_length(value)?;
    (length.value.is_finite() && length.value > 0.0).then_some(length)
}

/// A positive, finite number: the scriptsizemultiplier grammar.
/// MathML-3's `groupalign` list: brace-wrapped, comma-separated groups of
/// the four alignment keywords. The values are checked, never carried.
fn groupalign_ok(value: &str) -> bool {
    value
        .split(['{', '}', ',', ' ', '\t', '\n', '\r'])
        .filter(|token| !token.is_empty())
        .all(|token| matches!(token, "left" | "center" | "right" | "decimalpoint"))
}

fn positive_number(value: &str) -> Option<f64> {
    let number = value.trim().parse::<f64>().ok()?;
    (number.is_finite() && number > 0.0).then_some(number)
}

fn script_level(value: &str) -> Option<ScriptLevel> {
    let (digits, sign) = match value.as_bytes().first() {
        Some(b'+') => (&value[1..], 1),
        Some(b'-') => (&value[1..], -1),
        _ => (value, 0),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let level = digits.parse::<u8>().ok()?;
    Some(match sign {
        1 => ScriptLevel::Add(level),
        -1 => ScriptLevel::Subtract(level),
        _ => ScriptLevel::Absolute(level),
    })
}

/// The MathML token elements: identifiers, numbers, operators, text and
/// aligned strings.
fn is_token(name: &str) -> bool {
    matches!(name, "mi" | "mn" | "mo" | "mtext" | "ms")
}
