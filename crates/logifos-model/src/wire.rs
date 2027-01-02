//! Lossless conversion for the pinned upstream common-node subset.

use std::fmt;

use serde_json::{json, Map, Value};

use crate::{
    CarryCell, CarryLocation, ColumnAlign, ColumnWidth, Crossout, Formula, LineBreakStyle,
    LongDivStyle, LongDivision, MathColor, MathDisplay, MathVariant, PresentationStyle, StackAlign,
    StackRow, TableAlign, TableLines, TableStyle,
};

/// Immutable upstream definition identity; this is Rust source, not a JSON schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractPin {
    /// Upstream repository URL.
    pub origin: &'static str,
    /// Full upstream Git revision.
    pub revision: &'static str,
    /// Primary upstream common-node definition.
    pub definition_path: &'static str,
    /// SHA-256 of the exact primary definition bytes.
    pub sha256: &'static str,
}

/// Source authority for this boundary. See the crate's migration notes for the subset.
pub const FORMULA_CONTRACT: ContractPin = ContractPin {
    origin: "https://github.com/plurimath/plurimath-rs",
    revision: "b1f9db1524f7adcf563345efdd278201ddabb471",
    definition_path: "plurimath/src/model.rs",
    sha256: "6fc084ad002863b5910b556b8a18b3ebf666b147b8a4d700202460fa3402e7e1",
};

/// Maximum tree depth, counting the root as one.
pub const MAX_DEPTH: usize = 128;
/// Maximum number of nodes in a single conversion.
pub const MAX_NODES: usize = 100_000;

/// Stable categories for malformed or unrepresentable wire information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireErrorCode {
    /// A required field is absent.
    MissingField,
    /// A value has an incompatible JSON type or value.
    InvalidValue,
    /// A field has no lossless representation, including explicit null fields.
    UnsupportedField,
    /// A class has no lossless representation.
    UnsupportedClass,
    /// A typed operator has no supported upstream class identity.
    UnsupportedOperator,
    /// The tree exceeds a conversion budget.
    ResourceLimit,
}

/// A conversion refusal. No partial tree or wire value is returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireError {
    /// Machine-readable refusal category.
    pub code: WireErrorCode,
    /// RFC 6901 JSON Pointer; the empty string denotes the root.
    pub path: String,
}

impl fmt::Display for WireError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} at {:?}", self.code, self.path)
    }
}

impl std::error::Error for WireError {}

fn refusal(code: WireErrorCode, path: &str) -> WireError {
    WireError {
        code,
        path: path.to_owned(),
    }
}

/// The plurimath FontStyle subclass suffix -> the variant it carries.
fn font_style_class(variant: MathVariant) -> &'static str {
    match variant {
        MathVariant::Normal => "Math::Function::FontStyle::Normal",
        MathVariant::Bold => "Math::Function::FontStyle::Bold",
        MathVariant::Italic => "Math::Function::FontStyle::Italic",
        MathVariant::BoldItalic => "Math::Function::FontStyle::BoldItalic",
        MathVariant::DoubleStruck => "Math::Function::FontStyle::DoubleStruck",
        MathVariant::BoldFraktur => "Math::Function::FontStyle::BoldFraktur",
        MathVariant::Script => "Math::Function::FontStyle::Script",
        MathVariant::BoldScript => "Math::Function::FontStyle::BoldScript",
        MathVariant::Fraktur => "Math::Function::FontStyle::Fraktur",
        MathVariant::SansSerif => "Math::Function::FontStyle::SansSerif",
        MathVariant::BoldSansSerif => "Math::Function::FontStyle::BoldSansSerif",
        MathVariant::SansSerifItalic => "Math::Function::FontStyle::SansSerifItalic",
        MathVariant::SansSerifBoldItalic => "Math::Function::FontStyle::SansSerifBoldItalic",
        MathVariant::Monospace => "Math::Function::FontStyle::Monospace",
    }
}

/// The LaTeX font commands plurimath's parameter_two carries; a command only
/// passes when it names the same variant the class already does.
fn font_command(name: &str) -> Option<MathVariant> {
    MathVariant::parse(match name {
        "mathbf" | "textbf" => "bold",
        "mathrm" | "textrm" | "textnormal" | "textup" | "textmd" | "rm" => "normal",
        "mathit" | "textit" | "it" | "textsl" | "sl" | "emph" | "mathnormal" => "italic",
        "mathbfit" | "boldsymbol" | "bm" => "bold-italic",
        "mathbb" => "double-struck",
        "mathfrak" => "fraktur",
        "mathsf" | "textsf" | "sf" => "sans-serif",
        "mathsfit" => "sans-serif-italic",
        "mathtt" | "texttt" | "tt" => "monospace",
        "mathcal" | "mathscr" | "textsc" | "sc" => "script",
        _ => return None,
    })
}

fn font_variant(suffix: &str) -> Option<MathVariant> {
    MathVariant::parse(match suffix {
        "Normal" => "normal",
        "Bold" => "bold",
        "Italic" => "italic",
        "BoldItalic" => "bold-italic",
        "DoubleStruck" => "double-struck",
        "BoldFraktur" => "bold-fraktur",
        "Script" => "script",
        "BoldScript" => "bold-script",
        "Fraktur" => "fraktur",
        "SansSerif" => "sans-serif",
        "BoldSansSerif" => "bold-sans-serif",
        "SansSerifItalic" => "sans-serif-italic",
        "SansSerifBoldItalic" => "sans-serif-bold-italic",
        "Monospace" => "monospace",
        _ => return None,
    })
}

/// Applies the under/over options hash: an accent flag crosses as the accent
/// hint over the construct; any other option key refuses. Plurimath emits an
/// empty options map when the source carries no attribute, and spells the
/// flag with the attribute's own name (`accent`, `accentunder`, `accentover`).
fn with_accent(fields: &Map<String, Value>, construct: Formula) -> Result<Formula, WireError> {
    match fields.get("options") {
        None | Some(Value::Null) => Ok(construct),
        Some(options) => {
            let object = options
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, "/options"))?;
            if object.is_empty() {
                return Ok(construct);
            }
            closed(object, &["accent", "accentunder", "accentover"], "/options")?;
            let mut accent = None;
            for key in ["accent", "accentunder", "accentover"] {
                if let Some(value) = object.get(key) {
                    let flag = value.as_bool().ok_or_else(|| {
                        refusal(WireErrorCode::InvalidValue, &format!("/options/{key}"))
                    })?;
                    accent = Some(flag);
                }
            }
            Ok(Formula::Styled {
                style: PresentationStyle {
                    accent,
                    ..PresentationStyle::default()
                },
                content: Box::new(construct),
            })
        }
    }
}

/// A parameter slot: plurimath spells an absent or `<none/>` child null,
/// which is an empty row in the tree.
fn decode_slot(
    value: &Value,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Formula, WireError> {
    match value {
        Value::Null => Ok(Formula::Sequence(Vec::new())),
        _ => decode_value(value, path, depth, budget),
    }
}

/// Decodes plurimath's parallel sub/sup lists (null, a lone node, or an
/// array) into aligned script pairs; a hole or a length mismatch refuses.
/// Children of a container node: plurimath wraps one child bare and several
/// in a Formula sequence, the engine's own shape is an array, and a null
/// parameter is the empty container. Accept every spelling.
fn children_or_single<'a>(
    value: &'a Value,
    path: &str,
) -> Result<(Vec<&'a Value>, bool), WireError> {
    match value {
        Value::Null => Ok((Vec::new(), false)),
        Value::Array(items) => Ok((items.iter().collect(), false)),
        Value::Object(_) => Ok((vec![value], true)),
        _ => Err(refusal(WireErrorCode::InvalidValue, path)),
    }
}

/// The empty-slot marker of a paired script: plurimath spells `<none/>`
/// Math::Function::None.
fn is_none_function(value: &Value) -> bool {
    value.get("class").and_then(Value::as_str) == Some("Math::Function::None")
}

/// Expands one side of plurimath's parallel script lists: a null or
/// Math::Function::None slot is empty; a JSON array holds the entries; a
/// Math::Formula value array is plurimath's wrap of several entries; any
/// other node is one script.
fn expand_script_list(
    value: &Value,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Vec<Option<Formula>>, WireError> {
    fn entry(
        value: &Value,
        path: &str,
        depth: usize,
        budget: &mut Budget,
        out: &mut Vec<Option<Formula>>,
    ) -> Result<(), WireError> {
        if value.is_null() || is_none_function(value) {
            out.push(None);
            return Ok(());
        }
        if let Value::Object(object) = value {
            if object.get("class").and_then(Value::as_str) == Some("Math::Formula") {
                if let Some(items) = object
                    .get("fields")
                    .and_then(Value::as_object)
                    .and_then(|fields| fields.get("value"))
                    .and_then(Value::as_array)
                {
                    let items_path = pointer(&pointer(path, "fields"), "value");
                    for (index, item) in items.iter().enumerate() {
                        let item_path = pointer(&items_path, &index.to_string());
                        if item.is_null() || is_none_function(item) {
                            out.push(None);
                        } else {
                            out.push(Some(decode_value(item, &item_path, depth + 1, budget)?));
                        }
                    }
                    return Ok(());
                }
            }
        }
        out.push(Some(decode_value(value, path, depth + 1, budget)?));
        Ok(())
    }
    let mut out = Vec::new();
    match value {
        Value::Null => {}
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                entry(
                    item,
                    &pointer(path, &index.to_string()),
                    depth,
                    budget,
                    &mut out,
                )?;
            }
        }
        _ => entry(value, path, depth, budget, &mut out)?,
    }
    Ok(out)
}

fn script_pairs(
    subs: Value,
    sups: Value,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Vec<crate::ScriptPair>, WireError> {
    let mut subs = expand_script_list(&subs, &pointer(path, "parameter_two"), depth, budget)?;
    let mut sups = expand_script_list(&sups, &pointer(path, "parameter_three"), depth, budget)?;
    // Plurimath's parallel lists can differ in length when its conversion
    // dropped an empty slot: the shorter side pads with empty slots.
    let len = subs.len().max(sups.len());
    subs.resize(len, None);
    sups.resize(len, None);
    Ok(subs
        .into_iter()
        .zip(sups)
        .map(|(subscript, superscript)| crate::ScriptPair {
            subscript: subscript.map(Box::new),
            superscript: superscript.map(Box::new),
        })
        .collect())
}

/// The wrapped content of a styled group: a lone child stays itself,
/// several children become their sequence.
fn group_content(nodes: Vec<Formula>) -> Formula {
    match nodes.len() {
        1 => nodes.into_iter().next().expect("one child"),
        _ => Formula::Sequence(nodes),
    }
}

/// A stack row's own geometry options (`position`, `length`, `shift`),
/// which an mstack reads from the row: outside a stack the row paints as
/// its sequence or as nothing, so the keys are validated and ignored
/// (rs#326, plurimath 0.1.9 keeps them on the MathML rows).
fn accept_row_geometry(
    fields: &Map<String, Value>,
    fields_path: &str,
    allowed: &[&str],
) -> Result<(), WireError> {
    let options_path = pointer(fields_path, "options");
    let Some(options) = fields.get("options") else {
        return Ok(());
    };
    // An options map that carries no geometry is additional information the
    // row does not support, refused like any other unknown field.
    let map = match options.as_object() {
        Some(map) if !map.is_empty() => map,
        _ => return Err(refusal(WireErrorCode::UnsupportedField, &options_path)),
    };
    for (key, value) in map {
        if !allowed.contains(&key.as_str()) {
            return Err(refusal(
                WireErrorCode::UnsupportedField,
                &pointer(&options_path, key),
            ));
        }
        let valid = if key == "location" {
            value.is_string()
        } else {
            value
                .as_i64()
                .and_then(|number| i32::try_from(number).ok())
                .is_some()
        };
        if !valid {
            return Err(refusal(
                WireErrorCode::InvalidValue,
                &pointer(&options_path, key),
            ));
        }
    }
    Ok(())
}

/// Wraps `content` in a Styled node, flattening an inner Styled wrapper
/// into one hint set (plurimath stacks its wrappers; nested Styled refuses
/// at the layout).
fn wrap_styled(style: PresentationStyle, content: Formula) -> Formula {
    match content {
        Formula::Styled {
            style: inner,
            content: inner_content,
        } => Formula::Styled {
            style: style.merge(inner),
            content: inner_content,
        },
        content => Formula::Styled {
            style,
            content: Box::new(content),
        },
    }
}

/// A table row inside its authored delimiter fences.
fn fence_row(fences: Vec<Formula>, table: Formula) -> Formula {
    if fences.is_empty() {
        return table;
    }
    let mut line = Vec::with_capacity(fences.len() + 1);
    line.push(fences[0].clone());
    line.push(table);
    if fences.len() > 1 {
        line.push(fences[1].clone());
    }
    Formula::Sequence(line)
}

/// A table fence delimiter decoded as an operator token, with the Core
/// token whitespace processing applied.
fn fence_delimiter(fence: Formula) -> Option<Formula> {
    match fence {
        Formula::Operator(text) | Formula::Symbol(text) => {
            Some(Formula::Operator(crate::collapse_token_text(&text)))
        }
        _ => None,
    }
}

fn pointer(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// A CSS length spelling as [`crate::Length::to_css`] emits it. A bare number
/// is pixels, matching the transform's reading of authored extents.
fn parse_css_length(text: &str) -> Option<crate::Length> {
    let text = text.trim();
    let (number, unit) = if let Some(rest) = text.strip_suffix('%') {
        (rest, crate::LengthUnit::Percent)
    } else if let Some(rest) = text.strip_suffix("em") {
        (rest, crate::LengthUnit::Em)
    } else if let Some(rest) = text.strip_suffix("ex") {
        (rest, crate::LengthUnit::Ex)
    } else if let Some(rest) = text.strip_suffix("px") {
        (rest, crate::LengthUnit::Px)
    } else if let Some(rest) = text.strip_suffix("pt") {
        (rest, crate::LengthUnit::Pt)
    } else if let Some(rest) = text.strip_suffix("pc") {
        (rest, crate::LengthUnit::Pc)
    } else if let Some(rest) = text.strip_suffix("in") {
        (rest, crate::LengthUnit::In)
    } else if let Some(rest) = text.strip_suffix("cm") {
        (rest, crate::LengthUnit::Cm)
    } else if let Some(rest) = text.strip_suffix("mm") {
        (rest, crate::LengthUnit::Mm)
    } else if let Some(rest) = text.strip_suffix('q') {
        (rest, crate::LengthUnit::Q)
    } else {
        (text, crate::LengthUnit::Px)
    };
    let value: f64 = number.parse().ok()?;
    value.is_finite().then_some(crate::Length { value, unit })
}

/// A `mathsize` spelling (MathML Core 3.1.4, as MathJax's `length2em`
/// reads it with base 1): the named sizes (`normal`, `big`, `small`), or a
/// number with a CSS unit, `mu` (a math unit, 1/18 em) or none, which
/// resolves in em of the inherited size.
fn parse_math_size(text: &str) -> Option<crate::Length> {
    let text = text.trim();
    let named = match text {
        "normal" => Some(1.0),
        "big" => Some(2.0),
        "small" => Some(std::f64::consts::FRAC_1_SQRT_2),
        _ => None,
    };
    if let Some(value) = named {
        return Some(crate::Length {
            value,
            unit: crate::LengthUnit::Em,
        });
    }
    let (number, unit) = if let Some(rest) = text.strip_suffix('%') {
        (rest, crate::LengthUnit::Percent)
    } else if let Some(rest) = text.strip_suffix("mu") {
        let value: f64 = rest.trim().parse().ok()?;
        return value.is_finite().then_some(crate::Length {
            value: value / 18.0,
            unit: crate::LengthUnit::Em,
        });
    } else if let Some(rest) = text.strip_suffix("em") {
        (rest, crate::LengthUnit::Em)
    } else if let Some(rest) = text.strip_suffix("ex") {
        (rest, crate::LengthUnit::Ex)
    } else if let Some(rest) = text.strip_suffix("px") {
        (rest, crate::LengthUnit::Px)
    } else if let Some(rest) = text.strip_suffix("pt") {
        (rest, crate::LengthUnit::Pt)
    } else if let Some(rest) = text.strip_suffix("pc") {
        (rest, crate::LengthUnit::Pc)
    } else if let Some(rest) = text.strip_suffix("in") {
        (rest, crate::LengthUnit::In)
    } else if let Some(rest) = text.strip_suffix("cm") {
        (rest, crate::LengthUnit::Cm)
    } else if let Some(rest) = text.strip_suffix("mm") {
        (rest, crate::LengthUnit::Mm)
    } else if let Some(rest) = text.strip_suffix('q') {
        (rest, crate::LengthUnit::Q)
    } else {
        // A bare number is the inherited size times the number (MathJax's
        // `length2em` base 1), which is the same as that many em.
        (text, crate::LengthUnit::Em)
    };
    let value: f64 = number.trim().parse().ok()?;
    value.is_finite().then_some(crate::Length { value, unit })
}

/// A MathML rule list (`rowlines`/`columnlines`): space-separated spellings
/// cycled over the boundaries; an unknown word refuses.
fn line_list(text: &str) -> Option<Vec<TableLines>> {
    text.split_whitespace()
        .map(|word| match word {
            "none" => Some(TableLines::None),
            "solid" => Some(TableLines::Solid),
            "dashed" => Some(TableLines::Dashed),
            _ => None,
        })
        .collect()
}

/// Whether a MathML `linethickness` spelling is zero: the ruleless
/// fraction. `thin`/`medium`/`thick` and any nonzero length draw the rule;
/// an unreadable spelling refuses.
fn zero_linethickness(text: &str) -> Option<bool> {
    let trimmed = text.trim();
    if matches!(trimmed, "thin" | "medium" | "thick") {
        return Some(false);
    }
    if let Some(length) = parse_css_length(trimmed) {
        return Some(length.value == 0.0);
    }
    // A CSS absolute unit the Length model does not spell (cm, mm, in, pc,
    // q): the value still reads zero or nonzero.
    let split = trimmed
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(trimmed.len());
    let (number, unit) = trimmed.split_at(split);
    let value: f64 = number.parse().ok()?;
    if !value.is_finite() || !matches!(unit, "cm" | "mm" | "in" | "pc" | "q") {
        return None;
    }
    Some(value == 0.0)
}

fn closed(object: &Map<String, Value>, allowed: &[&str], path: &str) -> Result<(), WireError> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(refusal(
                WireErrorCode::UnsupportedField,
                &pointer(path, key),
            ));
        }
    }
    Ok(())
}

/// Plurimath describes its `Math::Formula` with two extra fields - the source
/// text it parsed and a wrapper preference. They describe the input, not the
/// formula: decode accepts them and does not carry them, and the writer never
/// emits them.
fn accept_descriptive(fields: &Map<String, Value>, fields_path: &str) -> Result<(), WireError> {
    if let Some(text) = fields.get("input_string") {
        if !text.is_string() {
            return Err(refusal(
                WireErrorCode::InvalidValue,
                &pointer(fields_path, "input_string"),
            ));
        }
    }
    if let Some(wrapper) = fields.get("left_right_wrapper") {
        if !wrapper.is_boolean() {
            return Err(refusal(
                WireErrorCode::InvalidValue,
                &pointer(fields_path, "left_right_wrapper"),
            ));
        }
    }
    Ok(())
}

/// An absent or null parameter carries no node; anything else decodes.
fn optional_node(
    fields: &Map<String, Value>,
    name: &str,
    fields_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Option<Formula>, WireError> {
    match fields.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => Ok(Some(decode_value(
            value,
            &pointer(fields_path, name),
            depth + 1,
            budget,
        )?)),
    }
}

fn required<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    path: &str,
) -> Result<&'a Value, WireError> {
    object
        .get(key)
        .ok_or_else(|| refusal(WireErrorCode::MissingField, &pointer(path, key)))
}

#[derive(Default)]
struct Budget {
    nodes: usize,
}

impl Budget {
    fn enter(&mut self, depth: usize, path: &str) -> Result<(), WireError> {
        if depth > MAX_DEPTH || self.nodes >= MAX_NODES {
            return Err(refusal(WireErrorCode::ResourceLimit, path));
        }
        self.nodes += 1;
        Ok(())
    }
}

// Explicit identities keep named operators distinct from generic symbol text.
// The arithmetic spellings and the fence classes stay hand-written, as
// plurimath's inventory lists them (the gem loads its fence classes on first
// reference, so the generator cannot enumerate them); every other spelling
// resolves through the generated plurimath symbol inventory.
fn operator_class(text: &str) -> Option<&'static str> {
    hand_operator_class(text)
        .or_else(|| lookup_sorted(crate::operator_wire::OPERATOR_CLASSES, text))
}

/// The wire's hint carrier: `Math::Formula::Styled` with a `hints` map whose
/// keys are the MathML attribute spellings. A logifos extension (rs#161):
/// plurimath carries several of these hints only implicitly, and its model
/// has no wrapper for most of them, so the decode maps each key to the
/// PresentationStyle field the layout already resolves.
fn hints_map(style: &crate::PresentationStyle, displaystyle: Option<bool>) -> Value {
    let mut hints = serde_json::Map::new();
    let mut insert = |key: &str, value: Value| {
        hints.insert(key.to_owned(), value);
    };
    if let Some(displaystyle) = displaystyle.or(style.displaystyle) {
        insert("displaystyle", json!(displaystyle));
    }
    match style.script_level {
        Some(crate::ScriptLevel::Absolute(n)) => insert("scriptlevel", json!(n)),
        Some(crate::ScriptLevel::Add(n)) => insert("scriptlevel", json!(format!("+{n}"))),
        Some(crate::ScriptLevel::Subtract(n)) => insert("scriptlevel", json!(format!("-{n}"))),
        None => {}
    }
    if let Some(variant) = style.math_variant {
        insert("mathvariant", json!(variant.spelling()));
    }
    if let Some(color) = style.math_color {
        insert("mathcolor", json!(color.spelling()));
    }
    if let Some(color) = style.math_background {
        insert("mathbackground", json!(color.spelling()));
    }
    if let Some(size) = style.math_size {
        insert("mathsize", json!(size.to_css()));
    }
    if let Some(visibility) = style.visibility {
        insert("visibility", json!(visibility.as_str()));
    }
    if let Some(size) = style.script_min_size {
        insert("scriptminsize", json!(size.to_css()));
    }
    if let Some(size) = style.max_size {
        insert("maxsize", json!(size.to_css()));
    }
    if let Some(size) = style.min_size {
        insert("minsize", json!(size.to_css()));
    }
    if let Some(multiplier) = style.script_size_multiplier {
        insert("scriptsizemultiplier", json!(multiplier));
    }
    if let Some(space) = style.left_space {
        insert("lspace", json!(space.to_css()));
    }
    if let Some(space) = style.right_space {
        insert("rspace", json!(space.to_css()));
    }
    if let Some(stretchy) = style.stretchy {
        insert("stretchy", json!(stretchy));
    }
    if let Some(fence) = style.fence {
        insert("fence", json!(fence));
    }
    if let Some(accent) = style.accent {
        insert("accent", json!(accent));
    }
    if let Some(movable) = style.movable_limits {
        insert("movablelimits", json!(movable));
    }
    if let Some(symmetric) = style.symmetric {
        insert("symmetric", json!(symmetric));
    }
    let align_spelling = |align: &crate::ColumnAlign| match align {
        crate::ColumnAlign::Left => "left",
        crate::ColumnAlign::Center => "center",
        crate::ColumnAlign::Right => "right",
    };
    let row_spelling = |align: &crate::RowAlign| match align {
        crate::RowAlign::Top => "top",
        crate::RowAlign::Center => "center",
        crate::RowAlign::Bottom => "bottom",
        crate::RowAlign::Baseline => "baseline",
    };
    let indent_spelling = |align: &crate::IndentAlign| match align {
        crate::IndentAlign::Auto => "auto",
        crate::IndentAlign::Left => "left",
        crate::IndentAlign::Center => "center",
        crate::IndentAlign::Right => "right",
        crate::IndentAlign::Id => "id",
    };
    if let Some(align) = style.indent_align {
        insert("indentalign", json!(indent_spelling(&align)));
    }
    if let Some(align) = style.column_align {
        insert("columnalign", json!(align_spelling(&align)));
    }
    if let Some(align) = style.row_align {
        insert("rowalign", json!(row_spelling(&align)));
    }
    if let Some(align) = style.numerator_align {
        insert("numalign", json!(align_spelling(&align)));
    }
    if let Some(align) = style.denominator_align {
        insert("denomalign", json!(align_spelling(&align)));
    }
    if let Some(rule) = style.fraction_rule {
        insert("linethickness", json!(rule.spelling()));
    }
    Value::Object(hints)
}

fn styled_from_hints(
    hints: &Value,
    hints_path: &str,
    content: &[Value],
    value_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Formula, WireError> {
    let map = hints
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, hints_path))?;
    if map.is_empty() {
        return Err(refusal(WireErrorCode::InvalidValue, hints_path));
    }
    let mut style = crate::PresentationStyle::default();
    let mut displaystyle = None;
    for (key, value) in map {
        let key_path = pointer(hints_path, key);
        match key.as_str() {
            "displaystyle" => {
                displaystyle = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            "scriptlevel" => {
                // The MathML string spellings ("+1", "-1", "2") and the
                // bare number the encode emits for an absolute level
                // (Absolute(n) crosses as n) both decode.
                let level = match value.as_str().and_then(crate::ScriptLevel::parse) {
                    Some(level) => Some(level),
                    None => value
                        .as_u64()
                        .filter(|level| *level <= u8::MAX as u64)
                        .map(|level| crate::ScriptLevel::Absolute(level as u8)),
                }
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.script_level = Some(level);
            }
            "mathvariant" => {
                let name = value
                    .as_str()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.math_variant = Some(
                    crate::MathVariant::parse(name)
                        .ok_or_else(|| refusal(WireErrorCode::UnsupportedField, &key_path))?,
                );
            }
            "mathcolor" | "mathbackground" => {
                let name = value
                    .as_str()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                // MathJax hands an unmapped colour name to the SVG fill,
                // where CSS ignores it and the ink stays the default
                // (rs#402): the hint is dropped rather than refused.
                if let Some(color) = crate::MathColor::parse(name) {
                    if key == "mathcolor" {
                        style.math_color = Some(color);
                    } else {
                        style.math_background = Some(color);
                    }
                }
            }
            "mathsize" | "scriptminsize" | "maxsize" | "minsize" => {
                let spelling = value
                    .as_str()
                    .and_then(|spelling| {
                        if key == "mathsize" {
                            parse_math_size(spelling)
                        } else {
                            crate::Length::parse(spelling)
                        }
                    })
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                match key.as_str() {
                    "mathsize" => style.math_size = Some(spelling),
                    "scriptminsize" => style.script_min_size = Some(spelling),
                    "minsize" => style.min_size = Some(spelling),
                    _ => style.max_size = Some(spelling),
                }
            }
            "visibility" => {
                let spelling = value
                    .as_str()
                    .and_then(crate::Visibility::parse)
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.visibility = Some(spelling);
            }
            "scriptsizemultiplier" => {
                let multiplier = value
                    .as_f64()
                    .filter(|m| m.is_finite() && *m > 0.0)
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.script_size_multiplier = Some(multiplier);
            }
            "lspace" | "rspace" => {
                let spelling = value
                    .as_str()
                    .and_then(crate::MathSpace::parse)
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                if key == "lspace" {
                    style.left_space = Some(spelling);
                } else {
                    style.right_space = Some(spelling);
                }
            }
            "stretchy" => {
                style.stretchy = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            "fence" => {
                style.fence = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            "accent" => {
                style.accent = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            "movablelimits" => {
                style.movable_limits = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            "symmetric" => {
                style.symmetric = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            "indentalign" => {
                let name = value
                    .as_str()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.indent_align = Some(
                    crate::IndentAlign::parse(name)
                        .ok_or_else(|| refusal(WireErrorCode::UnsupportedField, &key_path))?,
                );
            }
            "columnalign" | "numalign" | "denomalign" => {
                let name = value
                    .as_str()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                let align = crate::ColumnAlign::parse(name)
                    .ok_or_else(|| refusal(WireErrorCode::UnsupportedField, &key_path))?;
                match key.as_str() {
                    "columnalign" => style.column_align = Some(align),
                    "numalign" => style.numerator_align = Some(align),
                    _ => style.denominator_align = Some(align),
                }
            }
            "rowalign" => {
                let name = value
                    .as_str()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.row_align = Some(
                    crate::RowAlign::parse(name)
                        .ok_or_else(|| refusal(WireErrorCode::UnsupportedField, &key_path))?,
                );
            }
            "linethickness" => {
                let spelling = value
                    .as_str()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                style.fraction_rule = Some(
                    crate::FractionRule::parse(spelling)
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                );
            }
            _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
        }
    }
    let mut nodes = Vec::with_capacity(content.len());
    for (index, child) in content.iter().enumerate() {
        nodes.push(decode_value(
            child,
            &pointer(value_path, &index.to_string()),
            depth + 1,
            budget,
        )?);
    }
    let content = if nodes.len() == 1 {
        nodes.pop().unwrap()
    } else {
        Formula::Sequence(nodes)
    };
    if displaystyle.is_some() {
        style.displaystyle = displaystyle;
    }
    // A hint carrier over a stacked wrapper (an mstyle whose own displaystyle
    // is a Styled too) flattens into one hint set the way the dedicated
    // carriers do; the layout refuses a directly nested Styled.
    Ok(wrap_styled(style, content))
}

/// The spelling the wire's operator table canonically carries for `text`,/// The spelling the wire's operator table canonically carries for `text`,
/// when the table knows it under a different spelling (`-` is plurimath's
/// Minus, whose spelling is the minus sign). The MathML token path uses it
/// so a native formula renders and re-encodes exactly like its wire form
/// (rs#155b).
pub fn canonical_operator_spelling(text: &str) -> Option<&'static str> {
    let class = operator_class(text)?;
    operator_text(class)
}

fn operator_text(class: &str) -> Option<&'static str> {
    hand_operator_text(class).or_else(|| lookup_sorted(crate::operator_wire::OPERATOR_TEXTS, class))
}

/// The plurimath symbol class the wire's operator table gives `text`, when
/// the table knows it: the class name the conversion's model carries for
/// the spelling (a source pass's token alignment).
pub fn operator_class_name(text: &str) -> Option<&'static str> {
    operator_class(text)
}

/// Whether `text` names a Core dictionary large operator in some form: a
/// large operator is an operator token even when plurimath's symbol table
/// carries it as a generic Symbol (the finite-part integral U+2A0D has no
/// plurimath class), taking the dictionary category and spacing the other
/// integral signs have (Core B.1).
fn is_large_operator_spelling(text: &str) -> bool {
    use crate::operator::{category, OperatorForm};
    [
        OperatorForm::Infix,
        OperatorForm::Prefix,
        OperatorForm::Postfix,
    ]
    .into_iter()
    .any(|form| category(text, form).is_large())
}

/// Whether a token spelling is a Core dictionary large operator in any
/// form, after the Core token whitespace fold: the spellings the wire
/// decode otherwise promotes from a plain symbol to an operator token.
pub fn is_large_operator_text(text: &str) -> bool {
    is_large_operator_spelling(&crate::collapse_token_text(text))
}

/// A generic symbol token: a large-operator spelling becomes an operator
/// token with the Core whitespace processing applied, anything else stays
/// the plain symbol with its source bytes.
fn symbol_token(text: String) -> Formula {
    let folded = crate::collapse_token_text(&text);
    if is_large_operator_spelling(&folded) {
        Formula::Operator(folded)
    } else {
        Formula::Symbol(text)
    }
}

fn lookup_sorted(
    table: &'static [(&'static str, &'static str)],
    key: &str,
) -> Option<&'static str> {
    table
        .binary_search_by(|probe| probe.0.cmp(key))
        .ok()
        .map(|at| table[at].1)
}

fn hand_operator_class(text: &str) -> Option<&'static str> {
    match text {
        "+" => Some("Math::Symbols::Plus"),
        // Minus is both spellings in plurimath; it decodes to its own, U+2212.
        "-" | "\u{2212}" => Some("Math::Symbols::Minus"),
        "=" => Some("Math::Symbols::Equal"),
        "&" => Some("Math::Symbols::Ampersand"),
        "*" => Some("Math::Symbols::Asterisk"),
        "×" => Some("Math::Symbols::Times"),
        "(" => Some("Math::Symbols::Paren::Lround"),
        ")" => Some("Math::Symbols::Paren::Rround"),
        "[" => Some("Math::Symbols::Paren::Lsquare"),
        "]" => Some("Math::Symbols::Paren::Rsquare"),
        "{" => Some("Math::Symbols::Paren::Lbrace"),
        "}" => Some("Math::Symbols::Paren::Rbrace"),
        // A single bar is plurimath's Vert; Norm is the double bar.
        "|" => Some("Math::Symbols::Paren::Vert"),
        "\u{2016}" => Some("Math::Symbols::Paren::Norm"),
        "\u{2308}" => Some("Math::Symbols::Paren::Lceil"),
        "\u{2309}" => Some("Math::Symbols::Paren::Rceil"),
        "\u{230a}" => Some("Math::Symbols::Paren::Lfloor"),
        "\u{230b}" => Some("Math::Symbols::Paren::Rfloor"),
        "\u{27e8}" => Some("Math::Symbols::Paren::Langle"),
        // The deprecated confusable spellings encode as the same classes and
        // decode to the mathematical primaries (the Lbrack/Rbrack convention).
        "\u{2329}" => Some("Math::Symbols::Paren::Langle"),
        "\u{232a}" => Some("Math::Symbols::Paren::Rangle"),
        "\u{27e9}" => Some("Math::Symbols::Paren::Rangle"),
        "\u{27e6}" => Some("Math::Symbols::Paren::Lbbrack"),
        "\u{27e7}" => Some("Math::Symbols::Paren::Rbbrack"),
        "\u{3016}" => Some("Math::Symbols::Paren::OpenParen"),
        "\u{3017}" => Some("Math::Symbols::Paren::CloseParen"),
        "\u{27ea}" => Some("Math::Symbols::Paren::UpcaseLangle"),
        "\u{27eb}" => Some("Math::Symbols::Paren::UpcaseRangle"),
        // The word operators carry Function classes, not Symbols spellings.
        "mod" => Some("Math::Function::Mod"),
        _ => None,
    }
}

fn hand_operator_text(class: &str) -> Option<&'static str> {
    match class {
        "Math::Symbols::Plus" => Some("+"),
        "Math::Symbols::Minus" => Some("\u{2212}"),
        "Math::Symbols::Equal" => Some("="),
        "Math::Symbols::Ampersand" => Some("&"),
        "Math::Symbols::Asterisk" => Some("*"),
        "Math::Symbols::Times" => Some("×"),
        "Math::Symbols::Paren::Lround" => Some("("),
        "Math::Symbols::Paren::Rround" => Some(")"),
        "Math::Symbols::Paren::Lsquare" | "Math::Symbols::Paren::Lbrack" => Some("["),
        "Math::Symbols::Paren::Rsquare" | "Math::Symbols::Paren::Rbrack" => Some("]"),
        "Math::Symbols::Paren::Lbrace" | "Math::Symbols::Paren::Lcurly" => Some("{"),
        "Math::Symbols::Paren::Rbrace" | "Math::Symbols::Paren::Rcurly" => Some("}"),
        "Math::Symbols::Paren::Vert" => Some("|"),
        "Math::Symbols::Paren::Norm" => Some("\u{2016}"),
        "Math::Symbols::Paren::Lbbrack" => Some("\u{27e6}"),
        "Math::Symbols::Paren::Rbbrack" => Some("\u{27e7}"),
        "Math::Symbols::Paren::OpenParen" => Some("\u{3016}"),
        "Math::Symbols::Paren::CloseParen" => Some("\u{3017}"),
        "Math::Symbols::Paren::UpcaseLangle" => Some("\u{27ea}"),
        "Math::Symbols::Paren::UpcaseRangle" => Some("\u{27eb}"),
        "Math::Symbols::Paren::Lceil" => Some("\u{2308}"),
        "Math::Symbols::Paren::Rceil" => Some("\u{2309}"),
        "Math::Symbols::Paren::Lfloor" => Some("\u{230a}"),
        "Math::Symbols::Paren::Rfloor" => Some("\u{230b}"),
        "Math::Symbols::Paren::Langle" => Some("\u{27e8}"),
        "Math::Symbols::Paren::Rangle" => Some("\u{27e9}"),
        "Math::Function::Mod" => Some("mod"),
        _ => None,
    }
}

impl Formula {
    /// Converts a closed upstream node, refusing all information the tree cannot carry.
    /// This replaces the bootstrap spellings and returns a typed error.
    pub fn from_wire(model: &Map<String, Value>) -> Result<Self, WireError> {
        decode_node(model, "", 1, &mut Budget::default())
    }

    /// Converts back to the same supported wire shape without adding defaults.
    /// Syntax-only under/over nodes, arbitrary operator strings and trees
    /// beyond the budgets are refused.
    pub fn to_wire(&self) -> Result<Value, WireError> {
        encode_node(self, "", 1, &mut Budget::default())
    }

    /// The children of a sequence; other variants have none.
    fn sequence(&self) -> Option<&[Formula]> {
        match self {
            Formula::Sequence(children) => Some(children),
            _ => None,
        }
    }
}

impl TryFrom<&Value> for Formula {
    type Error = WireError;

    fn try_from(value: &Value) -> Result<Self, Self::Error> {
        decode_value(value, "", 1, &mut Budget::default())
    }
}

fn decode_value(
    value: &Value,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Formula, WireError> {
    let model = value
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, path))?;
    decode_node(model, path, depth, budget)
}

fn decode_node(
    model: &Map<String, Value>,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Formula, WireError> {
    budget.enter(depth, path)?;
    closed(model, &["class", "fields"], path)?;
    let class = required(model, "class", path)?
        .as_str()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(path, "class")))?;
    let fields_path = pointer(path, "fields");
    let fields = required(model, "fields", path)?
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
    if class == "Math::Function::Color" {
        closed(
            fields,
            &["parameter_one", "parameter_two", "options"],
            &fields_path,
        )?;
        // Plurimath's mstyle mathbackground spelling: a Color whose options
        // mark backgroundcolor true paints the panel behind the content
        // instead of coloring the ink (rs#326).
        let background = match fields.get("options") {
            None => false,
            Some(options) => {
                let options_path = pointer(&fields_path, "options");
                let map = options
                    .as_object()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?;
                for key in map.keys() {
                    if key != "backgroundcolor" {
                        return Err(refusal(
                            WireErrorCode::UnsupportedField,
                            &pointer(&options_path, key),
                        ));
                    }
                }
                match map.get("backgroundcolor") {
                    None => false,
                    Some(value) => value.as_bool().ok_or_else(|| {
                        refusal(
                            WireErrorCode::InvalidValue,
                            &pointer(&options_path, "backgroundcolor"),
                        )
                    })?,
                }
            }
        };
        let name_node = required(fields, "parameter_one", &fields_path)?;
        let name_object = name_node.as_object().ok_or_else(|| {
            refusal(
                WireErrorCode::InvalidValue,
                &pointer(&fields_path, "parameter_one"),
            )
        })?;
        // The canonical name carrier is a Text token whose parameter_one is
        // the color (the LaTeX conversion spells it as a `value` field);
        // plurimath hands over a Symbol whose value is (rs#94).
        let name_owner = pointer(&fields_path, "parameter_one");
        let name = match name_object.get("class").and_then(Value::as_str) {
            Some("Math::Function::Text") => {
                let fields = name_object.get("fields").and_then(Value::as_object);
                let field = |key: &str| {
                    fields
                        .and_then(|fields| fields.get(key))
                        .and_then(Value::as_str)
                };
                match field("parameter_one") {
                    Some(text) => (Some(text), pointer(&name_owner, "parameter_one")),
                    None => (field("value"), pointer(&name_owner, "value")),
                }
            }
            Some("Math::Symbols::Symbol") => (
                name_object
                    .get("fields")
                    .and_then(Value::as_object)
                    .and_then(|fields| fields.get("value"))
                    .and_then(Value::as_str),
                pointer(&name_owner, "value"),
            ),
            _ => (None, name_owner.clone()),
        };
        let (name, _name_path) = name;
        let name = name.ok_or_else(|| refusal(WireErrorCode::UnsupportedClass, &name_owner))?;
        let content = decode_value(
            required(fields, "parameter_two", &fields_path)?,
            &pointer(&fields_path, "parameter_two"),
            depth + 1,
            budget,
        )?;
        // An unmapped colour spelling paints nothing in MathJax (CSS ignores
        // the invalid fill): the wrapper decodes as its content (rs#402).
        let Some(color) = MathColor::parse(name) else {
            return Ok(content);
        };
        return Ok(wrap_styled(
            if background {
                PresentationStyle {
                    math_background: Some(color),
                    ..PresentationStyle::default()
                }
            } else {
                PresentationStyle {
                    math_color: Some(color),
                    ..PresentationStyle::default()
                }
            },
            content,
        ));
    }
    if class == "Math::Function::FontStyle" {
        closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
        let content = decode_slot(
            required(fields, "parameter_one", &fields_path)?,
            &pointer(&fields_path, "parameter_one"),
            depth + 1,
            budget,
        )?;
        let command = required(fields, "parameter_two", &fields_path)?
            .as_str()
            .ok_or_else(|| {
                refusal(
                    WireErrorCode::InvalidValue,
                    &pointer(&fields_path, "parameter_two"),
                )
            })?;
        let mut style = PresentationStyle::default();
        let mut styled = false;
        match command {
            "displaystyle" => {
                style.displaystyle = Some(true);
                styled = true;
            }
            "textstyle" => {
                style.displaystyle = Some(false);
                styled = true;
            }
            "scriptstyle" => {
                style.script_level = Some(crate::ScriptLevel::Absolute(1));
                styled = true;
            }
            "scriptscriptstyle" => {
                style.script_level = Some(crate::ScriptLevel::Absolute(2));
                styled = true;
            }
            "textbf" | "bf" => {
                style.math_variant = Some(MathVariant::Bold);
                styled = true;
            }
            "textit" | "it" => {
                style.math_variant = Some(MathVariant::Italic);
                styled = true;
            }
            "rm" => {
                style.math_variant = Some(MathVariant::Normal);
                styled = true;
            }
            "textsf" | "sf" => {
                style.math_variant = Some(MathVariant::SansSerif);
                styled = true;
            }
            "texttt" | "tt" => {
                style.math_variant = Some(MathVariant::Monospace);
                styled = true;
            }
            // The LaTeX size commands carry their scale as an em math size.
            "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize" | "large" | "Large"
            | "LARGE" | "huge" | "Huge" => {
                let factor = match command {
                    "tiny" => 0.5,
                    "scriptsize" => 0.7,
                    "footnotesize" => 0.8,
                    "small" => 0.9,
                    "normalsize" => 1.0,
                    "large" => 1.2,
                    "Large" => 1.44,
                    "LARGE" => 1.728,
                    "huge" => 2.074,
                    _ => 2.488,
                };
                style.math_size = Some(crate::Length {
                    value: factor,
                    unit: crate::LengthUnit::Em,
                });
                styled = true;
            }
            "widecheck" => {
                // KaTeX's stretchy check accent rides the generic font
                // wrapper; the engine renders it as its accent over.
                return Ok(Formula::Over(
                    Box::new(content),
                    Box::new(Formula::Operator("\u{02c7}".to_owned())),
                ));
            }
            // Sizing, operator-class and layout-only commands the tree has
            // no slot for: their content crosses unchanged.
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" | "Biggl" | "Biggr" | "mathbin" | "mathop" | "mathrel" | "mathord"
            | "mathinner" | "smash" | "tag" | "rlap" | "llap" | "clap" | "mathrlap"
            | "mathllap" | "mathclap" | "hbox" | "mathchoice" | "raisebox" | "htmlId"
            | "htmlStyle" => {}
            _ => {
                return Err(refusal(
                    WireErrorCode::UnsupportedField,
                    &pointer(&fields_path, "parameter_two"),
                ))
            }
        }
        return Ok(if styled {
            wrap_styled(style, content)
        } else {
            content
        });
    }
    if let Some(suffix) = class.strip_prefix("Math::Function::FontStyle::") {
        let variant =
            font_variant(suffix).ok_or_else(|| refusal(WireErrorCode::UnsupportedClass, path))?;
        closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
        // parameter_two must agree with the class: the engine's own spelling,
        // or plurimath's LaTeX command naming the same variant (rs#94).
        let agreed = required(fields, "parameter_two", &fields_path)?
            .as_str()
            .is_some_and(|spelling| {
                spelling == variant.spelling() || font_command(spelling) == Some(variant)
            });
        if !agreed {
            return Err(refusal(
                WireErrorCode::InvalidValue,
                &pointer(&fields_path, "parameter_two"),
            ));
        }
        let content = decode_value(
            required(fields, "parameter_one", &fields_path)?,
            &pointer(&fields_path, "parameter_one"),
            depth + 1,
            budget,
        )?;
        // Plurimath stacks its wrappers: the font style outside, the row's
        // displaystyle or color inside. One Styled carries all the hints.
        return Ok(wrap_styled(
            PresentationStyle {
                math_variant: Some(variant),
                ..PresentationStyle::default()
            },
            content,
        ));
    }
    match class {
        "Math::Formula" | "Math::Formula::Mrow" => {
            closed(
                fields,
                &[
                    "value",
                    "displaystyle",
                    "input_string",
                    "left_right_wrapper",
                    "is_mrow",
                    "options",
                ],
                &fields_path,
            )?;
            accept_descriptive(fields, &fields_path)?;
            accept_row_geometry(fields, &fields_path, &["position"])?;
            match fields.get("is_mrow") {
                None => {}
                Some(value) if value.is_boolean() => {}
                Some(_) => {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "is_mrow"),
                    ))
                }
            }
            let value_path = pointer(&fields_path, "value");
            let children = required(fields, "value", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            let nodes = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    decode_value(
                        child,
                        &pointer(&value_path, &index.to_string()),
                        depth + 1,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            match fields.get("displaystyle") {
                None => Ok(Formula::Sequence(nodes)),
                Some(style) => {
                    let displaystyle = style.as_bool().ok_or_else(|| {
                        refusal(
                            WireErrorCode::InvalidValue,
                            &pointer(&fields_path, "displaystyle"),
                        )
                    })?;
                    let content = group_content(nodes);
                    // Plurimath stacks the displaystyle outside a group's
                    // wrapper (mrow is a nested Math::Formula too): one
                    // Styled carries the hints, a nested Styled refuses at
                    // the layout.
                    match content {
                        Formula::Styled {
                            style: inner,
                            content: inner_content,
                        } => Ok(Formula::Styled {
                            style: PresentationStyle {
                                displaystyle: Some(displaystyle),
                                ..inner
                            },
                            content: inner_content,
                        }),
                        content => Ok(Formula::Styled {
                            style: PresentationStyle {
                                displaystyle: Some(displaystyle),
                                ..PresentationStyle::default()
                            },
                            content: Box::new(content),
                        }),
                    }
                }
            }
        }
        "Math::Number" => {
            closed(
                fields,
                &["value", "base", "mini_sub_sized", "mini_sup_sized"],
                &fields_path,
            )?;
            // Plurimath's number is the mn token; its base and mini
            // script-size flags stay at their defaults (its own writer
            // refuses to format them), so only the defaults decode.
            if fields.get("base").is_some_and(|value| !value.is_null()) {
                return Err(refusal(
                    WireErrorCode::UnsupportedField,
                    &pointer(&fields_path, "base"),
                ));
            }
            for name in ["mini_sub_sized", "mini_sup_sized"] {
                if fields
                    .get(name)
                    .is_some_and(|value| value.as_bool() == Some(true))
                {
                    return Err(refusal(
                        WireErrorCode::UnsupportedField,
                        &pointer(&fields_path, name),
                    ));
                }
            }
            let text = required(fields, "value", &fields_path)?
                .as_str()
                .ok_or_else(|| {
                    refusal(WireErrorCode::InvalidValue, &pointer(&fields_path, "value"))
                })?;
            Ok(Formula::Symbol(crate::text_wire::resolve(text)))
        }
        "Math::Function::Text" => {
            closed(fields, &["parameter_one", "lang"], &fields_path)?;
            // Plurimath's mtext token; lang is descriptive and null in every
            // export. The literal-text node is upright by default, so an
            // enclosing mathvariant (a FontStyle wrapper) is not overridden
            // by the Core 3.2.1 single-character identifier italic default.
            let text = required(fields, "parameter_one", &fields_path)?
                .as_str()
                .ok_or_else(|| {
                    refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "parameter_one"),
                    )
                })?;
            Ok(Formula::Text(crate::text_wire::resolve(text)))
        }
        "Math::Function::Left" | "Math::Function::Right" => {
            closed(fields, &["parameter_one"], &fields_path)?;
            // The delimiter plurimath peels off \left and \right: an operator
            // token, exactly what the native fence row carries. A null,
            // empty or whitespace-only delimiter renders as plurimath's
            // empty <mo/>: a no-op.
            match required(fields, "parameter_one", &fields_path)? {
                Value::Null => Ok(Formula::Sequence(Vec::new())),
                Value::String(fence) => {
                    let fence = crate::text_wire::resolve_operator(fence);
                    if fence.is_empty() {
                        Ok(Formula::Sequence(Vec::new()))
                    } else {
                        Ok(Formula::Operator(fence))
                    }
                }
                _ => Err(refusal(
                    WireErrorCode::InvalidValue,
                    &pointer(&fields_path, "parameter_one"),
                )),
            }
        }
        "Math::Function::Fenced" => {
            closed(
                fields,
                &[
                    "parameter_one",
                    "parameter_two",
                    "parameter_three",
                    "options",
                ],
                &fields_path,
            )?;
            let options_path = pointer(&fields_path, "options");
            let mut separators: Option<String> = None;
            let mut mathjax = false;
            match fields.get("options") {
                None | Some(Value::Null) => {}
                Some(Value::Object(map)) => {
                    closed(map, &["separators", "mathjax"], &options_path)?;
                    if let Some(value) = map.get("separators") {
                        separators = Some(
                            value
                                .as_str()
                                .ok_or_else(|| {
                                    refusal(
                                        WireErrorCode::InvalidValue,
                                        &pointer(&options_path, "separators"),
                                    )
                                })?
                                .to_owned(),
                        );
                    }
                    if let Some(value) = map.get("mathjax") {
                        mathjax = value.as_bool().ok_or_else(|| {
                            refusal(
                                WireErrorCode::InvalidValue,
                                &pointer(&options_path, "mathjax"),
                            )
                        })?;
                    }
                }
                Some(_) => {
                    return Err(refusal(WireErrorCode::InvalidValue, &options_path));
                }
            }
            // Each delimiter is a node or null; the fence row carries the
            // operator token the delimiter names. Core 3.2.4 strips an
            // operator token's boundary whitespace before the operator gate,
            // and a fence of nothing but whitespace omits the fence. A
            // styled delimiter keeps its hints on the token (`rs#393`: the
            // mathjax profile's upright `<mfenced>` fake delimiters carry
            // `mathvariant: normal` and `fence: true`).
            let mut delimiter = |name: &str| -> Result<Option<Formula>, WireError> {
                let value = match fields.get(name) {
                    None | Some(Value::Null) => return Ok(None),
                    Some(value) => value,
                };
                let decoded = decode_value(value, &pointer(&fields_path, name), depth + 1, budget)?;
                let (decoded, style) = match decoded {
                    Formula::Styled { style, content } => (*content, Some(style)),
                    content => (content, None),
                };
                let text = match decoded {
                    Formula::Operator(text) | Formula::Symbol(text) => text,
                    Formula::Sequence(mut nodes) => match nodes.len() {
                        0 => return Ok(None),
                        1 => match nodes.remove(0) {
                            Formula::Operator(text) | Formula::Symbol(text) => text,
                            _ => {
                                return Err(refusal(
                                    WireErrorCode::InvalidValue,
                                    &pointer(&fields_path, name),
                                ))
                            }
                        },
                        _ => {
                            return Err(refusal(
                                WireErrorCode::InvalidValue,
                                &pointer(&fields_path, name),
                            ))
                        }
                    },
                    _ => {
                        return Err(refusal(
                            WireErrorCode::InvalidValue,
                            &pointer(&fields_path, name),
                        ))
                    }
                };
                let folded = crate::collapse_token_text(&text);
                if folded.is_empty() {
                    return Ok(None);
                }
                let token = Formula::Operator(folded);
                if style.is_none() && !mathjax {
                    return Ok(Some(token));
                }
                let mut style = style.unwrap_or_default();
                if mathjax {
                    style.math_variant = style.math_variant.or(Some(crate::MathVariant::Normal));
                    style.fence = style.fence.or(Some(true));
                }
                Ok(Some(wrap_styled(style, token)))
            };
            let open = delimiter("parameter_one")?;
            let close = delimiter("parameter_three")?;
            let content_path = pointer(&fields_path, "parameter_two");
            let (children, single) = children_or_single(
                fields.get("parameter_two").unwrap_or(&Value::Null),
                &content_path,
            )?;
            let mut nodes = Vec::with_capacity(children.len() + 2);
            if let Some(open) = open {
                nodes.push(open);
            }
            for (index, child) in children.iter().enumerate() {
                if index > 0 {
                    if let Some(separators) = &separators {
                        if !separators.is_empty() {
                            let separator = separators
                                .chars()
                                .nth((index - 1) % separators.chars().count())
                                .expect("a nonempty separator list has a character");
                            if !matches!(separator, ' ' | '\t' | '\r' | '\n') {
                                let token = Formula::Operator(separator.to_string());
                                // MathJax's `<mfenced>` separators are upright
                                // fake `<mo>` nodes without the fence flag.
                                let node = if mathjax {
                                    wrap_styled(
                                        crate::PresentationStyle {
                                            math_variant: Some(crate::MathVariant::Normal),
                                            ..crate::PresentationStyle::default()
                                        },
                                        token,
                                    )
                                } else {
                                    token
                                };
                                nodes.push(node);
                            }
                        }
                    }
                }
                let child_path = if single {
                    content_path.clone()
                } else {
                    pointer(&content_path, &index.to_string())
                };
                nodes.push(decode_value(child, &child_path, depth + 1, budget)?);
            }
            if let Some(close) = close {
                nodes.push(close);
            }
            Ok(Formula::Sequence(nodes))
        }
        "Math::Function::None" => {
            closed(fields, &["parameter_one"], &fields_path)?;
            Ok(Formula::Sequence(Vec::new()))
        }
        "Math::Function::Hat"
        | "Math::Function::Bar"
        | "Math::Function::Tilde"
        | "Math::Function::Ddot"
        | "Math::Function::Dot"
        | "Math::Function::Vec"
        | "Math::Function::Ubrace"
        | "Math::Function::Obrace"
        | "Math::Function::Ul" => {
            closed(fields, &["parameter_one", "attributes"], &fields_path)?;
            let mut attribute_accent = None;
            match fields.get("attributes") {
                None | Some(Value::Null) => {}
                Some(Value::Object(map))
                    if map.is_empty()
                        || map.iter().all(|(key, value)| {
                            matches!(key.as_str(), "accent" | "accentunder") && value.is_boolean()
                        }) =>
                {
                    for key in ["accent", "accentunder"] {
                        if let Some(Value::Bool(flag)) = map.get(key) {
                            attribute_accent = Some(*flag);
                        }
                    }
                }
                Some(_) => {
                    return Err(refusal(
                        WireErrorCode::UnsupportedField,
                        &pointer(&fields_path, "attributes"),
                    ))
                }
            }
            let content = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            // Plurimath renders these as mover/munder over the accent its
            // name fixes: \vec is the arrow, \dot the dot, \hat the caret,
            // \bar the macron, \overline the overbrace, \underline the under
            // bar, \underbrace the under brace.
            let accent = match class {
                "Math::Function::Vec" => "\u{2192}",
                "Math::Function::Dot" => "\u{02d9}",
                "Math::Function::Ddot" => "\u{00a8}",
                "Math::Function::Tilde" => "~",
                "Math::Function::Hat" => "^",
                "Math::Function::Bar" => "\u{00af}",
                "Math::Function::Ul" => "_",
                "Math::Function::Obrace" => "\u{23de}",
                _ => "\u{23df}",
            };
            let accent = Formula::Operator(accent.to_owned());
            let construct = if matches!(class, "Math::Function::Ubrace" | "Math::Function::Ul") {
                Formula::Under(Box::new(content), Box::new(accent))
            } else {
                Formula::Over(Box::new(content), Box::new(accent))
            };
            Ok(match attribute_accent {
                Some(accent) => Formula::Styled {
                    style: PresentationStyle {
                        accent: Some(accent),
                        ..PresentationStyle::default()
                    },
                    content: Box::new(construct),
                },
                None => construct,
            })
        }
        "Math::Function::Sum"
        | "Math::Function::Int"
        | "Math::Function::Prod"
        | "Math::Function::Oint" => {
            closed(
                fields,
                &["parameter_one", "parameter_two", "parameter_three"],
                &fields_path,
            )?;
            // A big operator: the sign with its limits and the integrand
            // following; either limit may be absent. Plurimath's Sum and
            // Prod are under-over operators (its MathML writer spells them
            // munderover); Int and Oint are script-form operators
            // (msubsup), so their limits ride as scripts (rs#295).
            let sign = Formula::Operator(
                match class {
                    "Math::Function::Sum" => "\u{2211}",
                    "Math::Function::Int" => "\u{222b}",
                    "Math::Function::Prod" => "\u{220f}",
                    _ => "\u{222e}",
                }
                .to_owned(),
            );
            let lower = optional_node(fields, "parameter_one", &fields_path, depth, budget)?;
            let upper = optional_node(fields, "parameter_two", &fields_path, depth, budget)?;
            let body = optional_node(fields, "parameter_three", &fields_path, depth, budget)?;
            let mut nodes = Vec::new();
            let limits = matches!(class, "Math::Function::Sum" | "Math::Function::Prod");
            match (lower, upper) {
                (None, None) => nodes.push(sign),
                (Some(lower), Some(upper)) => nodes.push(if limits {
                    Formula::UnderOver(Box::new(sign), Box::new(lower), Box::new(upper))
                } else {
                    Formula::SubSup(Box::new(sign), Box::new(lower), Box::new(upper))
                }),
                (Some(lower), None) => nodes.push(if limits {
                    Formula::Under(Box::new(sign), Box::new(lower))
                } else {
                    Formula::Subscript(Box::new(sign), Box::new(lower))
                }),
                (None, Some(upper)) => nodes.push(if limits {
                    Formula::Over(Box::new(sign), Box::new(upper))
                } else {
                    Formula::Superscript(Box::new(sign), Box::new(upper))
                }),
            }
            if let Some(body) = body {
                nodes.push(body);
            }
            Ok(Formula::Sequence(nodes))
        }
        "Math::Function::Nary" => {
            closed(
                fields,
                &[
                    "parameter_one",
                    "parameter_two",
                    "parameter_three",
                    "parameter_four",
                    "options",
                ],
                &fields_path,
            )?;
            // A generic n-ary operator: the sign node, then the lower,
            // upper and body slots; `options.type` names whether the limits
            // sit under/over the sign (`undOvr`) or as scripts (`subSup`).
            let sign = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let lower = optional_node(fields, "parameter_two", &fields_path, depth, budget)?;
            let upper = optional_node(fields, "parameter_three", &fields_path, depth, budget)?;
            let body = optional_node(fields, "parameter_four", &fields_path, depth, budget)?;
            let mut placement_under = true;
            if let Some(options) = fields.get("options").filter(|value| !value.is_null()) {
                let options_path = pointer(&fields_path, "options");
                let map = options
                    .as_object()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?;
                closed(map, &["type"], &options_path)?;
                if let Some(value) = map.get("type") {
                    let value_path = pointer(&options_path, "type");
                    placement_under = match value.as_str() {
                        Some("undOvr") => true,
                        Some("subSup") => false,
                        _ => return Err(refusal(WireErrorCode::InvalidValue, &value_path)),
                    };
                }
            }
            let mut nodes = Vec::new();
            match (lower, upper) {
                (None, None) => nodes.push(sign),
                (Some(lower), Some(upper)) => nodes.push(if placement_under {
                    Formula::UnderOver(Box::new(sign), Box::new(lower), Box::new(upper))
                } else {
                    Formula::SubSup(Box::new(sign), Box::new(lower), Box::new(upper))
                }),
                (Some(lower), None) => nodes.push(if placement_under {
                    Formula::Under(Box::new(sign), Box::new(lower))
                } else {
                    Formula::Subscript(Box::new(sign), Box::new(lower))
                }),
                (None, Some(upper)) => nodes.push(if placement_under {
                    Formula::Over(Box::new(sign), Box::new(upper))
                } else {
                    Formula::Superscript(Box::new(sign), Box::new(upper))
                }),
            }
            if let Some(body) = body {
                nodes.push(body);
            }
            Ok(Formula::Sequence(nodes))
        }
        "Math::Function::Lim" | "Math::Function::Inf" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // Plurimath's named limit: the word below/above its limits.
            let name = if class == "Math::Function::Lim" {
                "lim"
            } else {
                "inf"
            };
            let lower = optional_node(fields, "parameter_one", &fields_path, depth, budget)?;
            let upper = optional_node(fields, "parameter_two", &fields_path, depth, budget)?;
            let base = Formula::Symbol(name.to_owned());
            Ok(match (lower, upper) {
                (None, None) => base,
                (Some(lower), Some(upper)) => {
                    Formula::UnderOver(Box::new(base), Box::new(lower), Box::new(upper))
                }
                (Some(lower), None) => Formula::Under(Box::new(base), Box::new(lower)),
                (None, Some(upper)) => Formula::Over(Box::new(base), Box::new(upper)),
            })
        }
        "Math::Function::Mod" => {
            // The operator word carries no arguments in the MathML token
            // conversion (plurimath writes the two parameters null); the
            // engine's own wire spelling carries value null.
            if fields.contains_key("value") {
                closed(fields, &["value"], &fields_path)?;
                if !required(fields, "value", &fields_path)?.is_null() {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "value"),
                    ));
                }
                return Ok(Formula::Operator("mod".to_owned()));
            }
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // The source's word order: plurimath's own MathML writer emits
            // `parameter_one`, `<mi>mod</mi>`, `parameter_two`
            // (`mod_xml`), so the left operand precedes the operator word.
            let mut nodes = Vec::new();
            if let Some(node) = optional_node(fields, "parameter_one", &fields_path, depth, budget)?
            {
                nodes.push(node);
            }
            nodes.push(Formula::Operator("mod".to_owned()));
            if let Some(node) = optional_node(fields, "parameter_two", &fields_path, depth, budget)?
            {
                nodes.push(node);
            }
            Ok(Formula::Sequence(nodes))
        }
        "Math::Function::Log" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // Plurimath's Log carries the logarithm's base in parameter_one
            // and its argument in parameter_two, and its MathML writer emits
            // `<m:sSubSup><m:e>log</m:e><m:sub>base</m:sub><m:sup>arg</m:sup>`
            // (`mod_log::log_xml`). A MathML `<msub>`/`<msup>`/`<msubsup>`
            // around `<mi>log</mi>` converts here, so the parameters place
            // as the name's subscript and superscript.
            let base = optional_node(fields, "parameter_one", &fields_path, depth, budget)?;
            let argument = optional_node(fields, "parameter_two", &fields_path, depth, budget)?;
            let name = Formula::Symbol("log".to_owned());
            Ok(match (base, argument) {
                (None, None) => Formula::Sequence(vec![name]),
                (Some(base), None) => Formula::Subscript(Box::new(name), Box::new(base)),
                (None, Some(argument)) => Formula::Superscript(Box::new(name), Box::new(argument)),
                (Some(base), Some(argument)) => {
                    Formula::SubSup(Box::new(name), Box::new(base), Box::new(argument))
                }
            })
        }
        "Math::Function::Arccos"
        | "Math::Function::Arcsin"
        | "Math::Function::Arctan"
        | "Math::Function::Cos"
        | "Math::Function::Cosh"
        | "Math::Function::Cot"
        | "Math::Function::Coth"
        | "Math::Function::Csc"
        | "Math::Function::Csch"
        | "Math::Function::Sec"
        | "Math::Function::Sech"
        | "Math::Function::Sin"
        | "Math::Function::Sinh"
        | "Math::Function::Tan"
        | "Math::Function::Tanh"
        | "Math::Function::Ln"
        | "Math::Function::Det"
        | "Math::Function::Gcd"
        | "Math::Function::Max"
        | "Math::Function::Hom"
        | "Math::Function::Exp"
        | "Math::Function::Lcm"
        | "Math::Function::Min"
        | "Math::Function::Dim"
        | "Math::Function::Glb"
        | "Math::Function::Lub"
        | "Math::Function::Lg"
        | "Math::Function::Ker"
        | "Math::Function::Deg"
        | "Math::Function::Liminf"
        | "Math::Function::Limsup" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // The function name is the class; its arguments ride in the
            // parameters, and plurimath renders name and arguments as a row.
            let name = class.rsplit("::").next().unwrap().to_ascii_lowercase();
            let mut nodes = vec![Formula::Symbol(name)];
            for parameter in ["parameter_one", "parameter_two"] {
                if let Some(node) = optional_node(fields, parameter, &fields_path, depth, budget)? {
                    nodes.push(node);
                }
            }
            Ok(Formula::Sequence(nodes))
        }
        "Math::Function::Rule" => {
            closed(
                fields,
                &["parameter_one", "parameter_two", "parameter_three"],
                &fields_path,
            )?;
            // Plurimath renders its Rule as an empty token: the size formulas
            // its fields carry are dropped by its own writer, so decode
            // matches that with an empty line.
            Ok(Formula::Sequence(Vec::new()))
        }
        "Math::Function::Table::Array"
        | "Math::Function::Table::Matrix"
        | "Math::Function::Table::Pmatrix"
        | "Math::Function::Table::Vmatrix"
        | "Math::Function::Table::Bmatrix"
        | "Math::Function::Table::Cases"
        | "Math::Function::Table::Split"
        | "Math::Function::Table::Align" => {
            closed(
                fields,
                &["open_paren", "close_paren", "options", "value"],
                &fields_path,
            )?;
            // Plurimath's environment names: Array and Matrix are the plain
            // table, the matrix classes carry the fences their fields name.
            let mut fences = Vec::new();
            for name in ["open_paren", "close_paren"] {
                if let Some(fence) = optional_node(fields, name, &fields_path, depth, budget)? {
                    // Plurimath's cases carry its pseudo-delimiters :} and {:
                    // which its MathML writer drops; the engine leaves them
                    // off the fence row too.
                    if let Formula::Symbol(text) | Formula::Operator(text) = &fence {
                        if text.as_str() == ":}" || text.as_str() == "{:" {
                            continue;
                        }
                    }
                    match fence_delimiter(fence) {
                        Some(fence) => fences.push(fence),
                        None => {
                            return Err(refusal(
                                WireErrorCode::UnsupportedField,
                                &pointer(&fields_path, name),
                            ))
                        }
                    }
                }
            }
            let mut style = TableStyle::default();
            if let Some(options) = fields.get("options") {
                let map = options.as_object().ok_or_else(|| {
                    refusal(
                        WireErrorCode::UnsupportedField,
                        &pointer(&fields_path, "options"),
                    )
                })?;
                for (key, value) in map {
                    let key_path = pointer(&pointer(&fields_path, "options"), key);
                    match (key.as_str(), value.as_str()) {
                        ("columnlines", Some(list)) => {
                            style.column_lines = line_list(list).ok_or_else(|| {
                                refusal(WireErrorCode::UnsupportedField, &key_path)
                            })?;
                        }
                        ("frame", Some("none")) => style.frame = TableLines::None,
                        ("frame", Some("solid")) => style.frame = TableLines::Solid,
                        ("frame", Some("dashed")) => style.frame = TableLines::Dashed,
                        // The star of an unnumbered environment renders like
                        // the plain one.
                        ("asterisk", _) if value.is_boolean() => {}
                        _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
                    }
                }
            }
            let value_path = pointer(&fields_path, "value");
            let rows = required(fields, "value", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            let mut table = Vec::with_capacity(rows.len());
            let mut aligns = Vec::with_capacity(rows.len());
            for (row_index, row) in rows.iter().enumerate() {
                let row_path = pointer(&value_path, &row_index.to_string());
                let (cells, row_aligns, _labeled) = decode_tr(row, &row_path, depth + 1, budget)?;
                table.push(cells);
                aligns.push(row_aligns);
            }
            // Each cell's columnalign builds the per-column alignment; a
            // column nobody names keeps MathML's default.
            let width = aligns.iter().map(Vec::len).max().unwrap_or(0);
            let mut column_align = Vec::with_capacity(width);
            for column in 0..width {
                let named = aligns
                    .iter()
                    .find_map(|row| row.get(column).copied().flatten());
                column_align.push(named.unwrap_or(ColumnAlign::Center));
            }
            if !column_align.is_empty() {
                style.column_align = column_align;
            }
            let table = Formula::Table(table, style);
            Ok(fence_row(fences, table))
        }
        "Math::Symbols::Symbol" => {
            closed(fields, &["value", "options"], &fields_path)?;
            let value = required(fields, "value", &fields_path)?;
            let empty = value.is_null();
            let text = match value {
                Value::Null => String::new(),
                Value::String(text) => crate::text_wire::resolve(text),
                _ => {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "value"),
                    ))
                }
            };
            // Additional information refuses even when null; a Symbol with
            // no options at all stays plurimath's plain symbol. The options
            // map carries the operator marker (rs#155c) and the authored
            // lspace/rspace hints, which cross as presentation style. An
            // empty token with no options paints nothing: an empty row; an
            // empty one with options keeps its hints (rs#359), so MathJax's
            // explicit zero spacing still breaks the row's class chain.
            let options = match fields.get("options") {
                None if empty => return Ok(Formula::Sequence(Vec::new())),
                None => return Ok(symbol_token(text)),
                Some(Value::Null) => {
                    return Err(refusal(
                        WireErrorCode::UnsupportedField,
                        &pointer(&fields_path, "options"),
                    ))
                }
                Some(options) => options,
            };
            let options_path = pointer(&fields_path, "options");
            let map = options
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::UnsupportedField, &options_path))?;
            if map.is_empty() {
                return Err(refusal(WireErrorCode::UnsupportedField, &options_path));
            }
            let operator = match map.get("operator") {
                None => false,
                Some(Value::Bool(true)) => true,
                Some(_) => return Err(refusal(WireErrorCode::UnsupportedField, &options_path)),
            };
            // An explicit symbol marker: the token stays the plain symbol
            // even when its spelling names a large operator
            // (`<mi>&#x222b;</mi>`, whose element identity MathJax keeps as
            // an identifier, rs#359).
            let explicit_symbol = match map.get("symbol") {
                None => false,
                Some(Value::Bool(true)) if !operator => true,
                Some(_) => return Err(refusal(WireErrorCode::UnsupportedField, &options_path)),
            };
            let mut style = PresentationStyle::default();
            let mut styled = false;
            for (key, value) in map {
                match key.as_str() {
                    "operator" if value.as_bool() == Some(true) => {}
                    "symbol" if value.as_bool() == Some(true) => {}
                    "maxsize" | "minsize" => {
                        let length = value
                            .as_str()
                            .and_then(crate::Length::parse)
                            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?;
                        if key == "maxsize" {
                            style.max_size = Some(length);
                        } else {
                            style.min_size = Some(length);
                        }
                        styled = true;
                    }
                    "lspace" | "rspace" => {
                        let space = match value.as_str().and_then(crate::MathSpace::parse) {
                            Some(space) => Some(space),
                            None => {
                                // A zero pixel space is no space; the em
                                // spelling carries it (the MathSpace model
                                // has no pixel unit). An unreadable spacing
                                // attribute is ignored, as MathML ignores
                                // invalid attribute values.
                                value
                                    .as_str()
                                    .and_then(parse_css_length)
                                    .filter(|length| length.value == 0.0)
                                    .map(|_| crate::MathSpace::Em(0.0))
                            }
                        };
                        if let Some(space) = space {
                            if key == "lspace" {
                                style.left_space = Some(space);
                            } else {
                                style.right_space = Some(space);
                            }
                            styled = true;
                        }
                    }
                    _ => return Err(refusal(WireErrorCode::UnsupportedField, &options_path)),
                }
            }
            let token = if operator {
                // The engine's carrier for an operator the table lacks: the
                // token keeps its operator spacing (rs#155c), with Core's
                // token whitespace processing applied before the gate.
                Formula::Operator(crate::collapse_token_text(&text))
            } else if explicit_symbol {
                Formula::Symbol(text)
            } else {
                symbol_token(text)
            };
            if styled {
                Ok(Formula::Styled {
                    style,
                    content: Box::new(token),
                })
            } else {
                Ok(token)
            }
        }
        "Math::Function::Linebreak" => {
            closed(fields, &["parameter_one", "attributes"], &fields_path)?;
            let content = match fields.get("parameter_one") {
                None | Some(Value::Null) => None,
                Some(value) => Some(Box::new(decode_value(
                    value,
                    &pointer(&fields_path, "parameter_one"),
                    depth + 1,
                    budget,
                )?)),
            };
            let mut style = LineBreakStyle::Before;
            if let Some(attributes) = fields.get("attributes") {
                let map = match attributes.as_object() {
                    Some(map) => map,
                    None => {
                        return Err(refusal(
                            WireErrorCode::UnsupportedField,
                            &pointer(&fields_path, "attributes"),
                        ))
                    }
                };
                for (key, value) in map {
                    let key_path = pointer(&pointer(&fields_path, "attributes"), key);
                    match key.as_str() {
                        "linebreakstyle" => {
                            style = match value.as_str() {
                                Some("before") => LineBreakStyle::Before,
                                Some("after") => LineBreakStyle::After,
                                _ => {
                                    return Err(refusal(WireErrorCode::InvalidValue, &key_path));
                                }
                            };
                        }
                        // Plurimath carries the MathML `linebreak` attribute
                        // (`newline`, `auto`, ...) on a mspace as this
                        // class's attributes; the token is a break.
                        "linebreak" => {
                            if !value.is_string() {
                                return Err(refusal(WireErrorCode::InvalidValue, &key_path));
                            }
                        }
                        _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
                    }
                }
            }
            Ok(Formula::LineBreak { content, style })
        }
        "Math::Function::Over" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // The bare a \over b shape: a fraction, as plurimath's writer
            // treats it.
            let dividend = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let divisor = decode_slot(
                required(fields, "parameter_two", &fields_path)?,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            Ok(Formula::Fraction(Box::new(dividend), Box::new(divisor)))
        }
        "Math::Function::Frac" | "Math::Function::Power" | "Math::Function::Base" => {
            // Frac's options map carries `bevelled` and `linethickness`:
            // bevelled is the MathML boolean spelling, linethickness a
            // length whose zero selects the ruleless fraction (any other
            // value draws the fraction rule).
            let mut bevelled = false;
            let mut ruleless = false;
            if class == "Math::Function::Frac" {
                if let Some(options) = fields.get("options") {
                    // A non-map options field names information the tree
                    // cannot carry, exactly like the unknown keys do.
                    let map = match options.as_object() {
                        Some(map) => map,
                        None => {
                            return Err(refusal(
                                WireErrorCode::UnsupportedField,
                                &pointer(&fields_path, "options"),
                            ))
                        }
                    };
                    if map.is_empty() {
                        return Err(refusal(
                            WireErrorCode::UnsupportedField,
                            &pointer(&fields_path, "options"),
                        ));
                    }
                    {
                        let options_path = pointer(&fields_path, "options");
                        closed(map, &["bevelled", "linethickness"], &options_path)?;
                        if let Some(value) = map.get("bevelled") {
                            bevelled = match value {
                                Value::String(text) => match text.as_str() {
                                    "true" => true,
                                    "false" => false,
                                    _ => {
                                        return Err(refusal(
                                            WireErrorCode::InvalidValue,
                                            &pointer(&options_path, "bevelled"),
                                        ))
                                    }
                                },
                                _ => {
                                    return Err(refusal(
                                        WireErrorCode::InvalidValue,
                                        &pointer(&options_path, "bevelled"),
                                    ))
                                }
                            };
                        }
                        if let Some(value) = map.get("linethickness") {
                            let value_path = pointer(&options_path, "linethickness");
                            let text = value
                                .as_str()
                                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
                            // An unreadable linethickness spelling is ignored,
                            // as MathML ignores invalid attribute values.
                            ruleless = zero_linethickness(text).unwrap_or(false);
                        }
                    }
                }
                closed(
                    fields,
                    &["parameter_one", "parameter_two", "options"],
                    &fields_path,
                )?;
            } else {
                closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            }
            let first = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let second = decode_slot(
                required(fields, "parameter_two", &fields_path)?,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            let pair = (Box::new(first), Box::new(second));
            Ok(match class {
                "Math::Function::Frac" if bevelled => Formula::Bevelled(pair.0, pair.1),
                "Math::Function::Frac" if ruleless => Formula::FractionNoBar(pair.0, pair.1),
                "Math::Function::Frac" => Formula::Fraction(pair.0, pair.1),
                "Math::Function::Power" => Formula::Superscript(pair.0, pair.1),
                _ => Formula::Subscript(pair.0, pair.1),
            })
        }
        "Math::Function::Sqrt" => {
            closed(fields, &["parameter_one"], &fields_path)?;
            let radicand = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            Ok(Formula::Sqrt(Box::new(radicand)))
        }
        "Math::Function::Root" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // Plurimath's Root carries the index in parameter_one and the
            // radicand in parameter_two (its writer emits parameter_two
            // first inside mroot).
            let index = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let radicand = decode_slot(
                required(fields, "parameter_two", &fields_path)?,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            Ok(Formula::Root(Box::new(radicand), Box::new(index)))
        }
        "Math::Formula::Styled" => {
            closed(fields, &["hints", "value"], &fields_path)?;
            let hints = required(fields, "hints", &fields_path)?;
            let hints_path = pointer(&fields_path, "hints");
            let value_path = pointer(&fields_path, "value");
            let children = required(fields, "value", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            styled_from_hints(hints, &hints_path, children, &value_path, depth, budget)
        }
        "Math::Formula::Mstyle" => {
            closed(
                fields,
                &["value", "left_right_wrapper", "displaystyle"],
                &fields_path,
            )?;
            let value_path = pointer(&fields_path, "value");
            let children = required(fields, "value", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            let nodes = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    decode_value(
                        child,
                        &pointer(&value_path, &index.to_string()),
                        depth + 1,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            // An authored `mstyle displaystyle`: the hint overlays the
            // content the way a `Math::Formula` row's does (one Styled, a
            // nested one flattened); absent or null leaves the plain group.
            match fields.get("displaystyle") {
                None | Some(Value::Null) => Ok(Formula::Style(nodes)),
                Some(style) => {
                    let displaystyle = style.as_bool().ok_or_else(|| {
                        refusal(
                            WireErrorCode::InvalidValue,
                            &pointer(&fields_path, "displaystyle"),
                        )
                    })?;
                    let content = group_content(nodes);
                    match content {
                        Formula::Styled {
                            style: inner,
                            content: inner_content,
                        } => Ok(Formula::Styled {
                            style: PresentationStyle {
                                displaystyle: Some(displaystyle),
                                ..inner
                            },
                            content: inner_content,
                        }),
                        content => Ok(Formula::Styled {
                            style: PresentationStyle {
                                displaystyle: Some(displaystyle),
                                ..PresentationStyle::default()
                            },
                            content: Box::new(content),
                        }),
                    }
                }
            }
        }
        "Math::Function::Merror" | "Math::Function::Phantom" => {
            closed(fields, &["parameter_one"], &fields_path)?;
            let value_path = pointer(&fields_path, "parameter_one");
            let (children, single) = children_or_single(
                required(fields, "parameter_one", &fields_path)?,
                &value_path,
            )?;
            let nodes = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    let child_path = if single {
                        value_path.clone()
                    } else {
                        pointer(&value_path, &index.to_string())
                    };
                    decode_value(child, &child_path, depth + 1, budget)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(match class {
                "Math::Function::Merror" => Formula::ErrorGroup(nodes),
                _ => Formula::Phantom(nodes),
            })
        }
        "Math::Function::Mpadded" => {
            closed(fields, &["parameter_one", "options"], &fields_path)?;
            let value_path = pointer(&fields_path, "parameter_one");
            let (children, single) = children_or_single(
                required(fields, "parameter_one", &fields_path)?,
                &value_path,
            )?;
            let nodes = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    let child_path = if single {
                        value_path.clone()
                    } else {
                        pointer(&value_path, &index.to_string())
                    };
                    decode_value(child, &child_path, depth + 1, budget)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut extents = [None; 6];
            if let Some(options) = fields.get("options") {
                let map = options.as_object().ok_or_else(|| {
                    refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "options"),
                    )
                })?;
                for (key, value) in map {
                    let key_path = pointer(&pointer(&fields_path, "options"), key);
                    let slot = match key.as_str() {
                        "width" => 0,
                        "height" => 1,
                        "depth" => 2,
                        "lspace" => 3,
                        "rspace" => 4,
                        "voffset" => 5,
                        _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
                    };
                    let text = value
                        .as_str()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
                    extents[slot] = Some(
                        crate::PaddedExtent::parse(text)
                            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                    );
                }
            }
            let [width, height, depth, left_space, right_space, vertical_offset] = extents;
            Ok(if extents.iter().all(Option::is_none) {
                Formula::Padded(nodes)
            } else {
                Formula::PaddedBox {
                    content: nodes,
                    width,
                    height,
                    depth,
                    left_space,
                    right_space,
                    vertical_offset,
                }
            })
        }
        "Math::Function::Underset" | "Math::Function::Overset" => {
            closed(
                fields,
                &["parameter_one", "parameter_two", "options"],
                &fields_path,
            )?;
            let first = decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let second = decode_slot(
                required(fields, "parameter_two", &fields_path)?,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            // Plurimath's Underset and Overset carry the script in
            // parameter_one and the base in parameter_two (its MathML writer
            // emits munder/mover with parameter_two as the base).
            let (script, base) = (Box::new(first), Box::new(second));
            let construct = match class {
                "Math::Function::Underset" => Formula::Under(base, script),
                _ => Formula::Over(base, script),
            };
            with_accent(fields, construct)
        }
        "Math::Function::Underover" | "Math::Function::PowerBase" | "Math::Function::Limits" => {
            closed(
                fields,
                &[
                    "parameter_one",
                    "parameter_two",
                    "parameter_three",
                    "options",
                ],
                &fields_path,
            )?;
            let mut parameters = [None, None, None];
            for (index, name) in ["parameter_one", "parameter_two", "parameter_three"]
                .into_iter()
                .enumerate()
            {
                parameters[index] = Some(decode_slot(
                    required(fields, name, &fields_path)?,
                    &pointer(&fields_path, name),
                    depth + 1,
                    budget,
                )?);
            }
            let [first, second, third] = parameters.map(|p| Box::new(p.expect("all decoded")));
            let construct = match class {
                "Math::Function::PowerBase" => Formula::SubSup(first, second, third),
                _ => Formula::UnderOver(first, second, third),
            };
            with_accent(fields, construct)
        }
        "Math::Function::Box" | "Math::Function::Cancel" => {
            // \boxed encloses a box; \cancel, \bcancel and \xcancel all cross
            // the content with plurimath's updiagonalstrike menclose.
            closed(fields, &["parameter_one"], &fields_path)?;
            let content = decode_value(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let notation = if class == "Math::Function::Box" {
                "box"
            } else {
                "updiagonalstrike"
            };
            Ok(Formula::Menclose {
                notation: notation.to_owned().into_boxed_str(),
                content: Box::new(content),
            })
        }
        "Math::Function::Menclose" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            let blank = required(fields, "parameter_one", &fields_path);
            let notation = match blank? {
                // An absent notation is MathML's default enclosure, the
                // long division symbol (MathJax's `longdiv` default).
                Value::Null => "longdiv",
                Value::String(text) => text.as_str(),
                _ => {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "parameter_one"),
                    ))
                }
            };
            let content = decode_value(
                required(fields, "parameter_two", &fields_path)?,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            Ok(Formula::Menclose {
                notation: notation.to_owned().into_boxed_str(),
                content: Box::new(content),
            })
        }
        "Math::Function::Mspace" => {
            closed(fields, &["width", "height", "depth"], &fields_path)?;
            // A logifos extension (rs#161): plurimath drops mspace, and the
            // token is the engine's measured width/height/depth trio. Each
            // length is optional and carries as its CSS spelling.
            let length = |name: &str| -> Result<Option<crate::Length>, WireError> {
                match fields.get(name) {
                    None | Some(Value::Null) => Ok(None),
                    Some(Value::String(spelling)) => {
                        // MathJax's length2em gives a non-length spelling (a
                        // unitless number, an empty or whitespace-only value)
                        // the zero extent: the document still renders (rs#369).
                        Ok(Some(crate::Length::parse(spelling).unwrap_or(
                            crate::Length {
                                value: 0.0,
                                unit: crate::LengthUnit::Px,
                            },
                        )))
                    }
                    Some(_) => Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, name),
                    )),
                }
            };
            let width = length("width")?;
            let height = length("height")?;
            let depth = length("depth")?;
            Ok(Formula::Space(width, height, depth))
        }
        "Math::Function::Semantics" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            let value_path = pointer(&fields_path, "parameter_one");
            decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &value_path,
                depth + 1,
                budget,
            )
        }
        "Math::Function::Ms" => {
            closed(fields, &["parameter_one", "options"], &fields_path)?;
            let text = match required(fields, "parameter_one", &fields_path)? {
                Value::Null => "",
                Value::String(text) => text.as_str(),
                _ => {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "parameter_one"),
                    ))
                }
            };
            // plurimath 0.1.9 keeps the ms lquote/rquote attributes in the
            // node's options map (rs#326).
            let (mut left_quote, mut right_quote) = (None, None);
            if let Some(options) = fields.get("options") {
                let options_path = pointer(&fields_path, "options");
                let map = options
                    .as_object()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?;
                for (key, value) in map {
                    let key_path = pointer(&options_path, key);
                    let slot = match key.as_str() {
                        "lquote" => &mut left_quote,
                        "rquote" => &mut right_quote,
                        _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
                    };
                    *slot = Some(
                        value
                            .as_str()
                            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?
                            .to_owned(),
                    );
                }
            }
            Ok(Formula::StringLiteral {
                text: text.to_owned(),
                left_quote,
                right_quote,
            })
        }
        "Math::Function::Intent" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            // The intent annotation (parameter_two) is descriptive metadata;
            // the content rides parameter_one.
            if let Some(intent) = fields.get("parameter_two") {
                if !(intent.is_null() || intent.is_object()) {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "parameter_two"),
                    ));
                }
            }
            decode_slot(
                required(fields, "parameter_one", &fields_path)?,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )
        }
        "Math::Function::Msgroup" => {
            closed(fields, &["parameter_one", "options"], &fields_path)?;
            accept_row_geometry(fields, &fields_path, &["position", "shift"])?;
            let children_path = pointer(&fields_path, "parameter_one");
            let children = required(fields, "parameter_one", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &children_path))?;
            let mut nodes = Vec::with_capacity(children.len());
            for (index, child) in children.iter().enumerate() {
                nodes.push(decode_value(
                    child,
                    &pointer(&children_path, &index.to_string()),
                    depth + 1,
                    budget,
                )?);
            }
            Ok(Formula::Sequence(nodes))
        }
        "Math::Function::Msline" => {
            closed(fields, &["parameter_one", "options"], &fields_path)?;
            accept_row_geometry(fields, &fields_path, &["position", "length"])?;
            if !required(fields, "parameter_one", &fields_path)?.is_null() {
                return Err(refusal(
                    WireErrorCode::UnsupportedField,
                    &pointer(&fields_path, "parameter_one"),
                ));
            }
            // Outside a stack a bare rule paints nothing.
            Ok(Formula::Sequence(Vec::new()))
        }
        "Math::Function::Td" => {
            closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
            let content_path = pointer(&fields_path, "parameter_one");
            let (children, single) = children_or_single(
                fields.get("parameter_one").unwrap_or(&Value::Null),
                &content_path,
            )?;
            let mut line = Vec::with_capacity(children.len());
            for (index, child) in children.iter().enumerate() {
                let child_path = if single {
                    content_path.clone()
                } else {
                    pointer(&content_path, &index.to_string())
                };
                line.push(decode_value(child, &child_path, depth + 1, budget)?);
            }
            Ok(Formula::Sequence(line))
        }
        "Math::Function::Substack" => {
            // Plurimath's \substack rows are a bare table (its MathML is an
            // mtable).
            closed(fields, &["parameter_one"], &fields_path)?;
            let rows_path = pointer(&fields_path, "parameter_one");
            let rows = required(fields, "parameter_one", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &rows_path))?;
            let mut table = Vec::with_capacity(rows.len());
            for (index, row) in rows.iter().enumerate() {
                let (cells, _, _) = decode_tr(
                    row,
                    &pointer(&rows_path, &index.to_string()),
                    depth + 1,
                    budget,
                )?;
                table.push(cells);
            }
            Ok(Formula::Table(table, TableStyle::default()))
        }
        "Math::Function::Tr" => {
            closed(fields, &["parameter_one"], &fields_path)?;
            let cells_path = pointer(&fields_path, "parameter_one");
            let cells = required(fields, "parameter_one", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &cells_path))?;
            let mut line = Vec::with_capacity(cells.len());
            for (index, cell) in cells.iter().enumerate() {
                line.push(decode_value(
                    cell,
                    &pointer(&cells_path, &index.to_string()),
                    depth + 1,
                    budget,
                )?);
            }
            Ok(Formula::Sequence(line))
        }
        "Math::Function::Mglyph" => {
            closed(fields, &["parameter_one"], &fields_path)?;
            // An image glyph paints nothing in an SVG text render.
            Ok(Formula::Sequence(Vec::new()))
        }
        "Math::Function::Multiscript" => {
            closed(
                fields,
                &["parameter_one", "parameter_two", "parameter_three"],
                &fields_path,
            )?;
            let base_node = required(fields, "parameter_one", &fields_path)?;
            if base_node.is_null() {
                // An empty multiscripts element paints nothing.
                return Ok(Formula::Sequence(Vec::new()));
            }
            let base_object = base_node.as_object().ok_or_else(|| {
                refusal(
                    WireErrorCode::InvalidValue,
                    &pointer(&fields_path, "parameter_one"),
                )
            })?;
            let (base, postscripts) = if base_object.get("class").and_then(Value::as_str)
                == Some("Math::Function::PowerBase")
            {
                let nested = base_object
                    .get("fields")
                    .and_then(Value::as_object)
                    .ok_or_else(|| {
                        refusal(
                            WireErrorCode::InvalidValue,
                            &pointer(&fields_path, "parameter_one"),
                        )
                    })?;
                let base = decode_value(
                    required(
                        nested,
                        "parameter_one",
                        &pointer(&fields_path, "parameter_one"),
                    )?,
                    &pointer(&fields_path, "parameter_one/parameter_one"),
                    depth + 1,
                    budget,
                )?;
                let pairs_path = pointer(&fields_path, "parameter_one");
                let pairs = script_pairs(
                    required(
                        nested,
                        "parameter_two",
                        &pointer(&pairs_path, "parameter_two"),
                    )?
                    .clone(),
                    required(
                        nested,
                        "parameter_three",
                        &pointer(&pairs_path, "parameter_three"),
                    )?
                    .clone(),
                    &pairs_path,
                    depth + 1,
                    budget,
                )?;
                (base, pairs)
            } else {
                let base = decode_value(
                    base_node,
                    &pointer(&fields_path, "parameter_one"),
                    depth + 1,
                    budget,
                )?;
                (base, Vec::new())
            };
            let prescripts = match fields.get("parameter_two") {
                None | Some(Value::Null) => None,
                Some(subs) => {
                    let sups = required(fields, "parameter_three", &fields_path)?;
                    let pairs_path = pointer(&fields_path, "parameter_two");
                    let pairs =
                        script_pairs(subs.clone(), sups.clone(), &pairs_path, depth + 1, budget)?;
                    Some(pairs)
                }
            };
            Ok(Formula::MultiScripts {
                base: Box::new(base),
                postscripts,
                prescripts,
            })
        }
        "Math::Function::Table" => {
            // The LaTeX \binom shape: parameter_one carries the rows, the
            // fences ride parameter_two and parameter_three.
            if fields.contains_key("parameter_one") {
                closed(
                    fields,
                    &["parameter_one", "parameter_two", "parameter_three"],
                    &fields_path,
                )?;
                let rows_path = pointer(&fields_path, "parameter_one");
                let rows = required(fields, "parameter_one", &fields_path)?
                    .as_array()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &rows_path))?;
                let mut fences = Vec::new();
                for name in ["parameter_two", "parameter_three"] {
                    if let Some(fence) = optional_node(fields, name, &fields_path, depth, budget)? {
                        match fence_delimiter(fence) {
                            Some(fence) => fences.push(fence),
                            None => {
                                return Err(refusal(
                                    WireErrorCode::UnsupportedField,
                                    &pointer(&fields_path, name),
                                ))
                            }
                        }
                    }
                }
                let mut table = Vec::with_capacity(rows.len());
                for (index, row) in rows.iter().enumerate() {
                    let (cells, _, _) = decode_tr(
                        row,
                        &pointer(&rows_path, &index.to_string()),
                        depth + 1,
                        budget,
                    )?;
                    table.push(cells);
                }
                return Ok(fence_row(
                    fences,
                    Formula::Table(table, TableStyle::default()),
                ));
            }
            closed(
                fields,
                &["value", "open_paren", "close_paren", "options"],
                &fields_path,
            )?;
            // Fence fields carry the authored delimiters when present.
            let mut fences = Vec::new();
            for name in ["open_paren", "close_paren"] {
                if let Some(fence) = optional_node(fields, name, &fields_path, depth, budget)? {
                    match fence_delimiter(fence) {
                        Some(fence) => fences.push(fence),
                        None => {
                            return Err(refusal(
                                WireErrorCode::UnsupportedField,
                                &pointer(&fields_path, name),
                            ))
                        }
                    }
                }
            }
            let mut style = TableStyle::default();
            if let Some(options) = fields.get("options") {
                let map = match options.as_object() {
                    Some(map) => map,
                    None => {
                        return Err(refusal(
                            WireErrorCode::UnsupportedField,
                            &pointer(&fields_path, "options"),
                        ))
                    }
                };
                for (key, value) in map {
                    let key_path = pointer(&pointer(&fields_path, "options"), key);
                    match (key.as_str(), value.as_str()) {
                        ("columnlines", Some(list)) => {
                            style.column_lines = line_list(list).ok_or_else(|| {
                                refusal(WireErrorCode::UnsupportedField, &key_path)
                            })?;
                        }
                        ("frame", Some("none")) => style.frame = TableLines::None,
                        ("frame", Some("solid")) => style.frame = TableLines::Solid,
                        ("frame", Some("dashed")) => style.frame = TableLines::Dashed,
                        // The alignment lists are space-separated spellings
                        // (rs#161); a column nobody names keeps the default.
                        ("columnalign", Some(list)) => {
                            for word in list.split_whitespace() {
                                style.column_align.push(
                                    crate::ColumnAlign::parse(word).ok_or_else(|| {
                                        refusal(WireErrorCode::UnsupportedField, &key_path)
                                    })?,
                                );
                            }
                        }
                        ("rowalign", Some(list)) => {
                            for word in list.split_whitespace() {
                                style
                                    .row_align
                                    .push(crate::RowAlign::parse(word).ok_or_else(|| {
                                        refusal(WireErrorCode::UnsupportedField, &key_path)
                                    })?);
                            }
                        }
                        ("rowlines", Some(list)) => {
                            style.row_lines = line_list(list).ok_or_else(|| {
                                refusal(WireErrorCode::UnsupportedField, &key_path)
                            })?;
                        }
                        ("rowspacing", Some(list)) => {
                            for word in list.split_whitespace() {
                                style
                                    .row_spacing
                                    .push(crate::Length::parse(word).ok_or_else(|| {
                                        refusal(WireErrorCode::InvalidValue, &key_path)
                                    })?);
                            }
                        }
                        ("columnspacing", Some(list)) => {
                            for word in list.split_whitespace() {
                                style
                                    .column_spacing
                                    .push(crate::Length::parse(word).ok_or_else(|| {
                                        refusal(WireErrorCode::InvalidValue, &key_path)
                                    })?);
                            }
                        }
                        ("width", Some(width)) => {
                            style.width =
                                Some(crate::Length::parse(width).ok_or_else(|| {
                                    refusal(WireErrorCode::InvalidValue, &key_path)
                                })?);
                        }
                        ("side", Some("left")) => style.side = Some(crate::LabelSide::Left),
                        ("side", Some("right")) => style.side = Some(crate::LabelSide::Right),
                        // MathJax's remaining mtable vocabulary (rs#358): the
                        // source-side hint pass writes these from the MathML
                        // attributes the conversion leaves out.
                        ("displaystyle", Some("true")) => style.displaystyle = Some(true),
                        ("displaystyle", Some("false")) => style.displaystyle = Some(false),
                        ("columnwidth", Some(list)) => {
                            for word in list.split_whitespace() {
                                style.column_width.push(ColumnWidth::parse(word).ok_or_else(
                                    || refusal(WireErrorCode::InvalidValue, &key_path),
                                )?);
                            }
                        }
                        ("equalrows", Some("true")) => style.equal_rows = Some(true),
                        ("equalrows", Some("false")) => style.equal_rows = Some(false),
                        ("equalcolumns", Some("true")) => style.equal_columns = Some(true),
                        ("equalcolumns", Some("false")) => style.equal_columns = Some(false),
                        ("align", Some(value)) => {
                            style.align =
                                Some(TableAlign::parse(value).ok_or_else(|| {
                                    refusal(WireErrorCode::InvalidValue, &key_path)
                                })?);
                        }
                        ("framespacing", Some(list)) => {
                            for word in list.split_whitespace() {
                                style
                                    .frame_spacing
                                    .push(crate::Length::parse(word).ok_or_else(|| {
                                        refusal(WireErrorCode::InvalidValue, &key_path)
                                    })?);
                            }
                        }
                        ("minlabelspacing", Some(value)) => {
                            style.min_label_spacing =
                                Some(crate::Length::parse(value).ok_or_else(|| {
                                    refusal(WireErrorCode::InvalidValue, &key_path)
                                })?);
                        }
                        ("indentalign", Some(value)) => {
                            style.indent_align =
                                Some(crate::IndentAlign::parse(value).ok_or_else(|| {
                                    refusal(WireErrorCode::UnsupportedField, &key_path)
                                })?);
                        }
                        ("indentshift", Some(value)) => {
                            style.indent_shift =
                                Some(crate::Length::parse(value).ok_or_else(|| {
                                    refusal(WireErrorCode::InvalidValue, &key_path)
                                })?);
                        }
                        _ => {
                            return Err(refusal(WireErrorCode::UnsupportedField, &key_path));
                        }
                    }
                }
            }
            let value_path = pointer(&fields_path, "value");
            let rows = required(fields, "value", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            let mut table = Vec::with_capacity(rows.len());
            let mut aligns = Vec::with_capacity(rows.len());
            let mut labels = Vec::with_capacity(rows.len());
            for (row_index, row) in rows.iter().enumerate() {
                let row_path = pointer(&value_path, &row_index.to_string());
                let (mut row_cells, mut row_aligns, labeled) =
                    decode_tr(row, &row_path, depth + 1, budget)?;
                // A labelled row's first cell is its label, outside the
                // grid (rs#358).
                let label = if labeled && !row_cells.is_empty() {
                    row_aligns.remove(0);
                    Some(row_cells.remove(0))
                } else {
                    None
                };
                table.push(row_cells);
                aligns.push(row_aligns);
                labels.push(label);
            }
            if labels.iter().any(Option::is_some) {
                style.labels = labels;
            }
            // A cell's own columnalign (rs#358): where it differs from the
            // column alignment the table carries, MathJax aligns that cell
            // alone, so the alignment rides a Styled wrapper on the cell
            // (the layout reads it beside the node) rather than lifting
            // into the whole column.
            for (row, row_aligns) in table.iter_mut().zip(aligns.iter()) {
                for (column, (cell, align)) in row.iter_mut().zip(row_aligns.iter()).enumerate() {
                    let Some(align) = *align else { continue };
                    let inherited = style
                        .column_align
                        .get(column)
                        .or_else(|| style.column_align.last())
                        .copied()
                        .unwrap_or(ColumnAlign::Center);
                    if align == inherited {
                        continue;
                    }
                    let content = std::mem::replace(cell, Formula::Sequence(Vec::new()));
                    *cell = match content {
                        Formula::Styled {
                            style: existing,
                            content,
                        } if existing
                            == PresentationStyle {
                                row_align: existing.row_align,
                                ..PresentationStyle::default()
                            } =>
                        {
                            Formula::Styled {
                                style: PresentationStyle {
                                    column_align: Some(align),
                                    ..existing
                                },
                                content,
                            }
                        }
                        other => Formula::Styled {
                            style: PresentationStyle {
                                column_align: Some(align),
                                ..PresentationStyle::default()
                            },
                            content: Box::new(other),
                        },
                    };
                }
            }
            Ok(fence_row(fences, Formula::Table(table, style)))
        }
        "Math::Function::Stackrel" => {
            closed(
                fields,
                &["parameter_one", "parameter_two", "options"],
                &fields_path,
            )?;
            // Two shapes share the class. The engine's stack vocabulary nests
            // Stackrel chains with geometry options (the mstack rows above);
            // plurimath's \stackrel{top}{base} carries plain content in both
            // parameters and no options, and its own MathML is a mover over
            // the two - so decode is that over (rs#94).
            let chain = fields.get("parameter_one").is_none_or(|value| {
                value.is_null()
                    || value
                        .get("class")
                        .and_then(Value::as_str)
                        .is_some_and(|class| class == "Math::Function::Stackrel")
            });
            if chain {
                let (rows, align) = decode_stack_chain(fields, &fields_path, depth + 1, budget)?;
                Ok(Formula::Stack(align, rows))
            } else if fields.get("parameter_two").is_some_and(Value::is_null) {
                // plurimath's mstack conversion: parameter_one carries the
                // stack rows (a Formula value array or a lone row node) and
                // parameter_two is null.
                decode_mstack(fields, &fields_path, depth + 1, budget)
            } else {
                if fields.get("options").is_some_and(|value| !value.is_null()) {
                    return Err(refusal(
                        WireErrorCode::UnsupportedField,
                        &pointer(&fields_path, "options"),
                    ));
                }
                let top = decode_value(
                    required(fields, "parameter_one", &fields_path)?,
                    &pointer(&fields_path, "parameter_one"),
                    depth + 1,
                    budget,
                )?;
                let base = decode_value(
                    required(fields, "parameter_two", &fields_path)?,
                    &pointer(&fields_path, "parameter_two"),
                    depth + 1,
                    budget,
                )?;
                Ok(Formula::Over(
                    Box::new(Formula::Sequence(vec![base])),
                    Box::new(Formula::Sequence(vec![top])),
                ))
            }
        }
        "Math::Function::Longdiv" => {
            closed(fields, &["parameter_one", "options"], &fields_path)?;
            let children_path = pointer(&fields_path, "parameter_one");
            let children = required(fields, "parameter_one", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &children_path))?;
            let nodes = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    decode_value(
                        child,
                        &pointer(&children_path, &index.to_string()),
                        depth + 1,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut style = LongDivStyle::Lefttop;
            if let Some(options) = fields.get("options") {
                let options_path = pointer(&fields_path, "options");
                let map = options
                    .as_object()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?;
                closed(map, &["longdivstyle"], &options_path)?;
                if let Some(value) = map.get("longdivstyle") {
                    let value_path = pointer(&options_path, "longdivstyle");
                    style = match value.as_str() {
                        Some("lefttop") => LongDivStyle::Lefttop,
                        Some("stackedleftlinetop") => LongDivStyle::Stackedleftlinetop,
                        Some(_) => {
                            return Err(refusal(WireErrorCode::InvalidValue, &value_path));
                        }
                        None => return Err(refusal(WireErrorCode::InvalidValue, &value_path)),
                    };
                }
            }
            Ok(Formula::LongDivision(Box::new(LongDivision {
                style,
                children: nodes,
            })))
        }
        _ => {
            let text = operator_text(class)
                .ok_or_else(|| refusal(WireErrorCode::UnsupportedClass, &pointer(path, "class")))?;
            closed(fields, &["value"], &fields_path)?;
            if !required(fields, "value", &fields_path)?.is_null() {
                return Err(refusal(
                    WireErrorCode::InvalidValue,
                    &pointer(&fields_path, "value"),
                ));
            }
            Ok(Formula::Operator(text.to_owned()))
        }
    }
}

/// One decoded table row: its cells, its per-cell column alignments, and
/// whether the row is labelled (`mlabeledtr`, whose first cell is the
/// label).
type DecodedRow = (Vec<Formula>, Vec<Option<ColumnAlign>>, bool);

/// Decodes one `Math::Function::Tr` row of cells into its cell formulas,
/// their per-cell column alignments, and whether the row is labelled
/// (`mlabeledtr`, whose first cell is the label).
fn decode_tr(
    value: &Value,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<DecodedRow, WireError> {
    let row = value
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, path))?;
    let class = required(row, "class", path)?
        .as_str()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(path, "class")))?;
    if class != "Math::Function::Tr" && class != "Math::Function::Mlabeledtr" {
        // A malformed table row position holding a bare node is one cell.
        let cell = decode_value(value, path, depth + 1, budget)?;
        return Ok((vec![cell], vec![None], false));
    }
    let labeled = class == "Math::Function::Mlabeledtr";
    let fields_path = pointer(path, "fields");
    let fields = required(row, "fields", path)?
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
    if labeled {
        closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
        // A labelled row's parameter_two carries its id text when present.
        match fields.get("parameter_two") {
            None | Some(Value::Null) => {}
            Some(Value::Object(object))
                if matches!(
                    object.get("class").and_then(Value::as_str),
                    Some("Math::Function::Text" | "Math::Symbols::Symbol")
                ) => {}
            Some(_) => {
                return Err(refusal(
                    WireErrorCode::UnsupportedField,
                    &pointer(&fields_path, "parameter_two"),
                ))
            }
        }
    } else {
        closed(fields, &["parameter_one"], &fields_path)?;
    }
    let cells_path = pointer(&fields_path, "parameter_one");
    let cells = required(fields, "parameter_one", &fields_path)?
        .as_array()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &cells_path))?;
    let mut out = Vec::with_capacity(cells.len());
    let mut aligns = Vec::with_capacity(cells.len());
    for (index, cell) in cells.iter().enumerate() {
        let cell_path = pointer(&cells_path, &index.to_string());
        let cell = cell
            .as_object()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &cell_path))?;
        let class = required(cell, "class", &cell_path)?
            .as_str()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(&cell_path, "class")))?;
        if class != "Math::Function::Td" {
            // A cell position holding a bare node is a plain cell.
            let content = decode_value(&cells[index], &cell_path, depth + 1, budget)?;
            out.push(Formula::Sequence(vec![content]));
            aligns.push(None);
            continue;
        }
        let fields_path = pointer(&cell_path, "fields");
        let fields = required(cell, "fields", &cell_path)?
            .as_object()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
        closed(fields, &["parameter_one", "parameter_two"], &fields_path)?;
        // The cell's alignment map builds the table's per-column alignment
        // (MathML's columnalign); a column nobody names keeps the default.
        let mut align = None;
        let mut row_align = None;
        if let Some(options) = fields.get("parameter_two").filter(|value| !value.is_null()) {
            let map = options.as_object().ok_or_else(|| {
                refusal(
                    WireErrorCode::InvalidValue,
                    &pointer(&fields_path, "parameter_two"),
                )
            })?;
            for (key, value) in map {
                let key_path = pointer(&pointer(&fields_path, "parameter_two"), key);
                match (key.as_str(), value.as_str()) {
                    ("columnalign", Some("left")) => align = Some(ColumnAlign::Left),
                    ("columnalign", Some("center")) => align = Some(ColumnAlign::Center),
                    ("columnalign", Some("right")) => align = Some(ColumnAlign::Right),
                    ("rowalign", Some("top")) => row_align = Some(crate::RowAlign::Top),
                    ("rowalign", Some("center")) => row_align = Some(crate::RowAlign::Center),
                    ("rowalign", Some("bottom")) => row_align = Some(crate::RowAlign::Bottom),
                    ("rowalign", Some("baseline")) => row_align = Some(crate::RowAlign::Baseline),
                    _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
                }
            }
        }
        let content_path = pointer(&fields_path, "parameter_one");
        let children = required(fields, "parameter_one", &fields_path)?
            .as_array()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &content_path))?;
        let mut line = Vec::with_capacity(children.len());
        for (index, child) in children.iter().enumerate() {
            line.push(decode_value(
                child,
                &pointer(&content_path, &index.to_string()),
                depth + 1,
                budget,
            )?);
        }
        // A cell's rowalign override keeps a direct Styled wrapper (the
        // layout reads it beside the node); columnalign lifted into the
        // table's per-column list above.
        let cell = if let Some(spelling) = row_align.take() {
            Formula::Styled {
                style: crate::PresentationStyle {
                    row_align: Some(spelling),
                    ..crate::PresentationStyle::default()
                },
                content: Box::new(Formula::Sequence(line)),
            }
        } else {
            Formula::Sequence(line)
        };
        out.push(cell);
        aligns.push(align);
    }
    Ok((out, aligns, labeled))
}

/// Plurimath's mstack conversion: `parameter_one` carries the stack rows
/// (a Math::Formula value array, or a lone row node) and `parameter_two` is
/// null; the options map, when present, carries the stack alignment and the
/// row geometry.
fn decode_mstack(
    fields: &Map<String, Value>,
    fields_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Formula, WireError> {
    let options_path = pointer(fields_path, "options");
    let options = match fields.get("options") {
        None | Some(Value::Null) => None,
        Some(options) => Some(
            options
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?,
        ),
    };
    let align = match options.and_then(|map| map.get("stackalign")) {
        None => StackAlign::DecimalPoint,
        Some(value) => match value.as_str() {
            Some("left") => StackAlign::Left,
            Some("center") => StackAlign::Center,
            Some("right") => StackAlign::Right,
            Some("decimalpoint") => StackAlign::DecimalPoint,
            _ => {
                return Err(refusal(
                    WireErrorCode::InvalidValue,
                    &pointer(&options_path, "stackalign"),
                ))
            }
        },
    };
    let rows_path = pointer(fields_path, "parameter_one");
    let value = required(fields, "parameter_one", fields_path)?;
    let entries: Vec<Value> = match value {
        Value::Object(object)
            if object.get("class").and_then(Value::as_str) == Some("Math::Formula")
                && object
                    .get("fields")
                    .and_then(Value::as_object)
                    .is_some_and(|fields| fields.get("value").is_some_and(Value::is_array)) =>
        {
            object["fields"]["value"]
                .as_array()
                .expect("checked above")
                .iter()
                .map(mstack_row)
                .collect()
        }
        Value::Object(_) => vec![mstack_row(value)],
        _ => return Err(refusal(WireErrorCode::InvalidValue, &rows_path)),
    };
    let geometry = RowGeometry {
        map: options,
        path: options_path,
        chain: false,
    };
    let mut rows = Vec::with_capacity(entries.len());
    for entry in &entries {
        rows.push(decode_stack_row(
            entry, &geometry, &rows_path, depth, budget,
        )?);
    }
    Ok(Formula::Stack(align, rows))
}

/// One mstack row entry: its Msline/Msgroup/Scarries/Formula rows decode as
/// written; a bare cell node is a one-cell Formula row. A group's children
/// are normalized the same way.
fn mstack_row(value: &Value) -> Value {
    let class = value
        .get("class")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match class {
        "Math::Formula" | "Math::Function::Msline" | "Math::Function::Scarries" => value.clone(),
        "Math::Function::Msgroup" => {
            let mut group = value.clone();
            if let Some(children) = group
                .get_mut("fields")
                .and_then(|fields| fields.get_mut("parameter_one"))
                .and_then(Value::as_array_mut)
            {
                for child in children.iter_mut() {
                    *child = mstack_row(child);
                }
            }
            group
        }
        _ => json!({"class": "Math::Formula", "fields": {"value": [value]}}),
    }
}

/// A token styled only by the authored `rspace` crosses as the symbol
/// node's options map — plurimath's own shape for `mo@rspace` — with a
/// displaystyle over it nested in the Math::Formula row; the decode
/// flattens that stack back into one Styled.
fn spaced_token_node(
    style: &crate::PresentationStyle,
    displaystyle: Option<bool>,
    content: &Formula,
) -> Option<Value> {
    let spacing = crate::PresentationStyle {
        displaystyle: style.displaystyle,
        right_space: style.right_space,
        ..crate::PresentationStyle::default()
    };
    if *style != spacing || displaystyle != style.displaystyle {
        return None;
    }
    let space = style.right_space?;
    let (text, operator) = match content {
        Formula::Symbol(text) if !is_large_operator_spelling(&crate::collapse_token_text(text)) => {
            (text, false)
        }
        Formula::Operator(text) if crate::collapse_token_text(text) == *text => (text, true),
        _ => return None,
    };
    let mut options = serde_json::Map::new();
    if operator {
        options.insert("operator".into(), json!(true));
    }
    options.insert("rspace".into(), json!(space.to_css()));
    let node = json!({
        "class": "Math::Symbols::Symbol",
        "fields": {"value": text, "options": Value::Object(options)},
    });
    Some(match displaystyle {
        Some(displaystyle) => json!({
            "class": "Math::Formula",
            "fields": {"value": [node], "displaystyle": displaystyle},
        }),
        None => node,
    })
}

/// One table cell's `Td` fields and the cell-scoped alignments its wrapper
/// carried: a cell scoped to only its column alignment lifts into the
/// table's per-column list; a rowalign override rides the Td's options map
/// (rs#161).
type EncodedCell = (
    Map<String, Value>,
    Option<ColumnAlign>,
    Option<crate::RowAlign>,
);

fn encode_table_cell(
    cell: &Formula,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<EncodedCell, WireError> {
    let content_path = pointer(path, "fields/parameter_one");
    // Core 3.5: a cell's own alignments override its column's and row's.
    let (cell, cell_align, cell_row_align) = match cell {
        Formula::Styled {
            style:
                style @ crate::PresentationStyle {
                    column_align,
                    row_align: row_align @ Some(_),
                    ..
                },
            content,
        } if *style
            == crate::PresentationStyle {
                column_align: style.column_align,
                row_align: style.row_align,
                ..crate::PresentationStyle::default()
            } =>
        {
            // A rowalign-carrying wrapper rides the Td's options; its
            // columnalign still lifts into the table's per-column list.
            (content.as_ref(), *column_align, *row_align)
        }
        Formula::Styled {
            style:
                style @ crate::PresentationStyle {
                    column_align: Some(align),
                    row_align: None,
                    ..
                },
            content,
        } if *style
            == crate::PresentationStyle {
                column_align: style.column_align,
                row_align: None,
                ..crate::PresentationStyle::default()
            } =>
        {
            (content.as_ref(), Some(*align), None)
        }
        other => (other, None, None),
    };
    // A cell's content is the mtd's child list: a Sequence crosses as its
    // members, any other node as a one-member list (a bare token under an
    // aligned mtd included).
    let members: Vec<&Formula> = match cell.sequence() {
        Some(items) => items.iter().collect(),
        None => vec![cell],
    };
    let mut children = Vec::with_capacity(members.len());
    for (child_index, child) in members.iter().enumerate() {
        children.push(encode_node(
            child,
            &pointer(&content_path, &child_index.to_string()),
            depth + 1,
            budget,
        )?);
    }
    let mut cell_fields = Map::new();
    cell_fields.insert("parameter_one".into(), json!(children));
    Ok((cell_fields, cell_align, cell_row_align))
}

fn row_align_spelling(row_align: crate::RowAlign) -> &'static str {
    match row_align {
        crate::RowAlign::Top => "top",
        crate::RowAlign::Center => "center",
        crate::RowAlign::Bottom => "bottom",
        crate::RowAlign::Baseline => "baseline",
    }
}

fn encode_node(
    node: &Formula,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Value, WireError> {
    budget.enter(depth, path)?;
    let fields_path = pointer(path, "fields");
    let (class, fields) = match node {
        Formula::Sequence(children) => {
            let value_path = pointer(&fields_path, "value");
            let values = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    encode_node(
                        child,
                        &pointer(&value_path, &index.to_string()),
                        depth + 1,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            ("Math::Formula", json!({"value": values}))
        }
        // These syntax-side constructs have no mapping in the pinned subset.
        // Refuse rather than inventing a class or losing their placement.
        Formula::Space(width, height, depth) => {
            // The engine's measured mspace trio, as its CSS spellings
            // (rs#161): plurimath drops the token, and the space is the
            // engine's to keep.
            let mut fields = json!({});
            let mut spell = |name: &str, length: &Option<crate::Length>| {
                if let Some(length) = length {
                    fields[name] = json!(length.to_css());
                }
            };
            spell("width", width);
            spell("height", height);
            spell("depth", depth);
            ("Math::Function::Mspace", fields)
        }
        Formula::Menclose { notation, content } => {
            let content = encode_node(
                content,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            (
                "Math::Function::Menclose",
                json!({"parameter_one": notation, "parameter_two": content}),
            )
        }
        Formula::MultiScripts {
            base,
            postscripts,
            prescripts,
        } => {
            // Plurimath nests the postscripts into the base (a PowerBase
            // over the parallel sub/sup lists, a lone real node unwrapped to
            // the bare node) and carries the prescripts as arrays on the
            // ternary's parallel parameters. An empty slot crosses as its
            // Math::Function::None marker — the conversion's <none/> spelling,
            // the only one plurimath's writer accepts inside a list; a whole
            // absent side stays null.
            let none_slot = || json!({"class": "Math::Function::None", "fields": {"parameter_one": Value::Null}});
            let mut flatten = |pairs: &[crate::ScriptPair],
                               path: &str|
             -> Result<(Vec<Value>, Vec<Value>), WireError> {
                let mut subs = Vec::with_capacity(pairs.len());
                let mut sups = Vec::with_capacity(pairs.len());
                for (index, pair) in pairs.iter().enumerate() {
                    let mut encode_slot =
                        |slot: &Option<Box<Formula>>, side: &str| -> Result<Value, WireError> {
                            match slot {
                                Some(node) => encode_node(
                                    node,
                                    &pointer(path, &format!("{index}/{side}")),
                                    depth + 1,
                                    budget,
                                ),
                                None => Ok(none_slot()),
                            }
                        };
                    subs.push(encode_slot(&pair.subscript, "subscript")?);
                    sups.push(encode_slot(&pair.superscript, "superscript")?);
                }
                Ok((subs, sups))
            };
            let unwrap_single = |mut items: Vec<Value>| -> Value {
                // A lone node unwraps to the bare node as plurimath's wrap
                // does; an empty list is the null of an absent side.
                match items.len() {
                    0 => Value::Null,
                    1 => items.pop().expect("one item"),
                    _ => Value::Array(items),
                }
            };
            let posts = if postscripts.is_empty() {
                None
            } else {
                Some(flatten(
                    postscripts,
                    &pointer(&fields_path, "parameter_one/postscripts"),
                )?)
            };
            let pres = match prescripts {
                None => None,
                Some(pairs) => Some(flatten(pairs, &pointer(&fields_path, "parameter_two"))?),
            };
            let (subs, sups) = match posts {
                Some((subs, sups)) => (unwrap_single(subs), unwrap_single(sups)),
                None => (Value::Null, Value::Null),
            };
            // The base always rides a PowerBase: plurimath's writer accepts
            // no other base class inside a Multiscript.
            let parameter_one = json!({
                "class": "Math::Function::PowerBase",
                "fields": {
                    "parameter_one": encode_node(
                        base,
                        &pointer(&fields_path, "parameter_one/base"),
                        depth + 1,
                        budget,
                    )?,
                    "parameter_two": subs,
                    "parameter_three": sups,
                }
            });
            let (parameter_two, parameter_three) = match pres {
                None => (Value::Null, Value::Null),
                Some((subs, sups)) => (Value::Array(subs), Value::Array(sups)),
            };
            (
                "Math::Function::Multiscript",
                json!({
                    "parameter_one": parameter_one,
                    "parameter_two": parameter_two,
                    "parameter_three": parameter_three,
                }),
            )
        }
        Formula::Styled { style, content } => {
            // The hint mapping mirrors plurimath's own wrapping order: color
            // wraps the content innermost (a Color over a Text carrying the
            // name), a font variant wraps that (its FontStyle class), and the
            // display hint crosses as the displaystyle row — the carriers
            // nest and the decode flattens the stack back into one Styled.
            // A token's authored rspace rides the symbol options map. Accent
            // belongs to the under/over construct and rides the construct's
            // options hash. A hint this mapping cannot carry rides the
            // generic hint carrier.
            let derived = match style.display {
                Some(MathDisplay::Block) => Some(true),
                Some(MathDisplay::Inline) => Some(false),
                None => None,
            };
            let displaystyle = match (style.displaystyle, derived) {
                (Some(explicit), Some(from_display)) if explicit != from_display => {
                    return Err(refusal(WireErrorCode::UnsupportedClass, path));
                }
                (Some(explicit), _) => Some(explicit),
                (None, redundant) => redundant,
            };
            if let Some(encoded) = spaced_token_node(style, displaystyle, content.as_ref()) {
                return Ok(encoded);
            }
            let carries = style.script_level.is_some()
                || style.right_space.is_some()
                || style.left_space.is_some()
                || style.stretchy.is_some()
                || style.movable_limits.is_some()
                || style.symmetric.is_some()
                || style.math_size.is_some()
                || style.visibility.is_some()
                || style.script_size_multiplier.is_some()
                || style.script_min_size.is_some()
                || style.max_size.is_some()
                || style.min_size.is_some()
                || style.numerator_align.is_some()
                || style.denominator_align.is_some()
                || style.indent_align.is_some()
                || style.column_align.is_some()
                || style.row_align.is_some();
            if carries {
                // A hint the dedicated carriers below cannot express rides
                // the generic hint carrier (rs#161): every hint crosses as a
                // MathML-spelled key, nothing drops.
                let content =
                    encode_node(content, &pointer(&fields_path, "value"), depth + 1, budget)?;
                let hints = hints_map(style, displaystyle);
                return Ok(json!({
                    "class": "Math::Formula::Styled",
                    "fields": {"hints": hints, "value": [content]},
                }));
            }
            let mut content =
                encode_node(content, &pointer(&fields_path, "value"), depth + 1, budget)?;
            // Accent belongs to the under/over construct and rides the
            // construct's options hash; the wrappers below nest around it,
            // and the decode flattens the stack back into one Styled.
            if let Some(accent) = style.accent {
                let class = content
                    .get("class")
                    .and_then(Value::as_str)
                    .ok_or_else(|| refusal(WireErrorCode::UnsupportedClass, path))?;
                if !matches!(
                    class,
                    "Math::Function::Underset"
                        | "Math::Function::Overset"
                        | "Math::Function::Underover"
                ) {
                    return Err(refusal(WireErrorCode::UnsupportedClass, path));
                }
                content["fields"]["options"] = json!({"accent": accent});
            }
            if let Some(color) = style.math_color {
                content = json!({
                    "class": "Math::Function::Color",
                    "fields": {
                        "parameter_one": {
                            "class": "Math::Function::Text",
                            "fields": {"parameter_one": color.spelling()},
                        },
                        "parameter_two": content,
                    }
                });
            }
            // The background panel wraps the color: plurimath's own spelling
            // of mstyle mathbackground, a Color marked backgroundcolor
            // (rs#326).
            if let Some(color) = style.math_background {
                content = json!({
                    "class": "Math::Function::Color",
                    "fields": {
                        "parameter_one": {
                            "class": "Math::Function::Text",
                            "fields": {"parameter_one": color.spelling()},
                        },
                        "parameter_two": content,
                        "options": {"backgroundcolor": true},
                    }
                });
            }
            if let Some(displaystyle) = displaystyle {
                content = json!({
                    "class": "Math::Formula",
                    "fields": {"value": [content], "displaystyle": displaystyle},
                });
            }
            if let Some(variant) = style.math_variant {
                // The dedicated carriers nest: the font style wraps the
                // displaystyle row, which wraps the color, which wraps the
                // content. The decode flattens that stack back into one
                // Styled (the inner wrapper wins), so a combination stays
                // a plurimath-writable shape.
                return Ok(json!({
                    "class": font_style_class(variant),
                    "fields": {"parameter_one": content, "parameter_two": variant.spelling()},
                }));
            }
            // The bare carriers are themselves nodes: a lone color, the
            // accent-bearing construct or a displaystyle row crosses directly.
            if style.math_color.is_some()
                || style.math_background.is_some()
                || style.accent.is_some()
                || displaystyle.is_some()
            {
                return Ok(content);
            }
            return Err(refusal(WireErrorCode::UnsupportedClass, path));
        }
        Formula::Style(children) => {
            let value_path = pointer(&fields_path, "value");
            let mut encoded = Vec::with_capacity(children.len());
            for (index, child) in children.iter().enumerate() {
                encoded.push(encode_node(
                    child,
                    &pointer(&value_path, &index.to_string()),
                    depth + 1,
                    budget,
                )?);
            }
            ("Math::Formula::Mstyle", json!({"value": encoded}))
        }
        Formula::ErrorGroup(children) | Formula::Padded(children) | Formula::Phantom(children) => {
            let class = match node {
                Formula::ErrorGroup(_) => "Math::Function::Merror",
                Formula::Padded(_) => "Math::Function::Mpadded",
                _ => "Math::Function::Phantom",
            };
            let value_path = pointer(&fields_path, "parameter_one");
            let mut encoded = Vec::with_capacity(children.len());
            for (index, child) in children.iter().enumerate() {
                encoded.push(encode_node(
                    child,
                    &pointer(&value_path, &index.to_string()),
                    depth + 1,
                    budget,
                )?);
            }
            (class, json!({"parameter_one": encoded}))
        }
        Formula::PaddedBox {
            content,
            width,
            height,
            depth: box_depth,
            left_space,
            right_space,
            vertical_offset,
        } => {
            let value_path = pointer(&fields_path, "parameter_one");
            let mut encoded = Vec::with_capacity(content.len());
            for (index, child) in content.iter().enumerate() {
                encoded.push(encode_node(
                    child,
                    &pointer(&value_path, &index.to_string()),
                    depth + 1,
                    budget,
                )?);
            }
            let mut options = serde_json::Map::new();
            let mut extent = |name: &str, extent: &Option<crate::PaddedExtent>| {
                if let Some(extent) = extent {
                    options.insert(name.to_owned(), json!(extent.to_css()));
                }
            };
            extent("width", width);
            extent("height", height);
            extent("depth", box_depth);
            extent("lspace", left_space);
            extent("rspace", right_space);
            extent("voffset", vertical_offset);
            (
                "Math::Function::Mpadded",
                json!({"parameter_one": encoded, "options": options}),
            )
        }
        Formula::Under(base, script) | Formula::Over(base, script) => {
            let class = match node {
                Formula::Under(..) => "Math::Function::Underset",
                _ => "Math::Function::Overset",
            };
            let script = encode_node(
                script,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let base = encode_node(
                base,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            (
                class,
                json!({"parameter_one": script, "parameter_two": base}),
            )
        }
        Formula::UnderOver(first, second, third) | Formula::SubSup(first, second, third) => {
            let class = match node {
                Formula::UnderOver(..) => "Math::Function::Underover",
                _ => "Math::Function::PowerBase",
            };
            let first = encode_node(
                first,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let second = encode_node(
                second,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            let third = encode_node(
                third,
                &pointer(&fields_path, "parameter_three"),
                depth + 1,
                budget,
            )?;
            (
                class,
                json!({"parameter_one": first, "parameter_two": second, "parameter_three": third}),
            )
        }
        Formula::StringLiteral {
            text,
            left_quote,
            right_quote,
        } => {
            // plurimath 0.1.9 carries the authored quotes in the options
            // map (rs#326).
            let mut fields = Map::new();
            fields.insert("parameter_one".into(), json!(text));
            let mut options = Map::new();
            if let Some(quote) = left_quote {
                options.insert("lquote".into(), json!(quote));
            }
            if let Some(quote) = right_quote {
                options.insert("rquote".into(), json!(quote));
            }
            if !options.is_empty() {
                fields.insert("options".into(), Value::Object(options));
            }
            ("Math::Function::Ms", Value::Object(fields))
        }
        Formula::Symbol(text) => {
            if is_large_operator_spelling(&crate::collapse_token_text(text)) {
                (
                    "Math::Symbols::Symbol",
                    json!({"value": text, "options": {"symbol": true}}),
                )
            } else {
                ("Math::Symbols::Symbol", json!({"value": text}))
            }
        }
        Formula::Text(text) => ("Math::Function::Text", json!({"parameter_one": text})),
        Formula::Operator(text) => {
            // A spelling with no Symbols class rides plurimath's generic
            // Symbols::Symbol carrying the text, with an operator marker: the
            // token's operator spacing is the engine's to keep, and the
            // decode hands it back as an operator (rs#155c).
            match operator_class(text) {
                Some(class) => (class, json!({"value": null})),
                None => (
                    "Math::Symbols::Symbol",
                    json!({"value": text, "options": {"operator": true}}),
                ),
            }
        }
        Formula::Fraction(first, second)
        | Formula::Superscript(first, second)
        | Formula::Subscript(first, second)
        | Formula::Bevelled(first, second) => {
            let class = match node {
                Formula::Fraction(..) | Formula::Bevelled(..) => "Math::Function::Frac",
                Formula::Superscript(..) => "Math::Function::Power",
                _ => "Math::Function::Base",
            };
            let first = encode_node(
                first,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let second = encode_node(
                second,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            let mut fields = json!({"parameter_one": first, "parameter_two": second});
            if matches!(node, Formula::Bevelled(..)) {
                fields["options"] = json!({"bevelled": "true"});
            }
            (class, fields)
        }
        Formula::FractionNoBar(first, second) => {
            // The ruleless fraction spells plurimath's Frac with the zero
            // linethickness option.
            let first = encode_node(
                first,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let second = encode_node(
                second,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            (
                "Math::Function::Frac",
                json!({"parameter_one": first, "parameter_two": second,
                       "options": {"linethickness": "0"}}),
            )
        }
        Formula::Root(radicand, index) => {
            // Plurimath's Root carries the index in parameter_one and the
            // radicand in parameter_two.
            let index = encode_node(
                index,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            let radicand = encode_node(
                radicand,
                &pointer(&fields_path, "parameter_two"),
                depth + 1,
                budget,
            )?;
            (
                "Math::Function::Root",
                json!({"parameter_one": index, "parameter_two": radicand}),
            )
        }
        Formula::LineBreak { content, style } => {
            let content = match content {
                None => Value::Null,
                Some(content) if matches!(content.as_ref(), Formula::Sequence(nodes) if nodes.is_empty()) =>
                {
                    // An empty payload is the conversion's empty Symbol token;
                    // a bare Math::Formula row leaves plurimath's writer no
                    // single element to read.
                    json!({"class": "Math::Symbols::Symbol", "fields": {"value": Value::Null}})
                }
                Some(content) => encode_node(
                    content,
                    &pointer(&fields_path, "parameter_one"),
                    depth + 1,
                    budget,
                )?,
            };
            // The attributes map always crosses as an object: plurimath's
            // writer reads the field's empty? on it.
            let mut fields = json!({"parameter_one": content, "attributes": {}});
            if *style == LineBreakStyle::After {
                fields["attributes"] = json!({"linebreakstyle": "after"});
            }
            ("Math::Function::Linebreak", fields)
        }
        Formula::Sqrt(radicand) => {
            let first = encode_node(
                radicand,
                &pointer(&fields_path, "parameter_one"),
                depth + 1,
                budget,
            )?;
            ("Math::Function::Sqrt", json!({"parameter_one": first}))
        }
        Formula::Table(rows, style) => {
            let value_path = pointer(&fields_path, "value");
            let mut encoded = Vec::with_capacity(rows.len());
            let mut row_align_maps = Vec::with_capacity(rows.len());
            for (index, row) in rows.iter().enumerate() {
                let row_path = pointer(&value_path, &index.to_string());
                let cells_path = pointer(&row_path, "fields/parameter_one");
                let mut cells = Vec::with_capacity(row.len() + 1);
                let mut row_aligns = Vec::with_capacity(row.len());
                // A labelled row's label is its first cell on the wire
                // (`Math::Function::Mlabeledtr`, rs#358).
                if let Some(Some(label)) = style.labels.get(index) {
                    let label_path = pointer(&row_path, "label");
                    let (mut label_fields, _column, row_align) =
                        encode_table_cell(label, &label_path, depth, budget)?;
                    if let Some(row_align) = row_align {
                        label_fields.insert(
                            "parameter_two".into(),
                            json!({"rowalign": row_align_spelling(row_align)}),
                        );
                    }
                    cells.push(json!({
                        "class": "Math::Function::Td",
                        "fields": label_fields,
                    }));
                }
                for (cell_index, cell) in row.iter().enumerate() {
                    let cell_path = pointer(&cells_path, &cell_index.to_string());
                    let (mut cell_fields, cell_align, cell_row_align) =
                        encode_table_cell(cell, &cell_path, depth, budget)?;
                    row_aligns.push(cell_align);
                    if let Some(row_align) = cell_row_align {
                        // The rowalign override keeps its wrapper through the
                        // Td's options map (rs#161).
                        cell_fields.insert(
                            "parameter_two".into(),
                            json!({"rowalign": row_align_spelling(row_align)}),
                        );
                    }
                    cells.push(json!({
                        "class": "Math::Function::Td",
                        "fields": cell_fields,
                    }));
                }
                let class = if matches!(style.labels.get(index), Some(Some(_))) {
                    "Math::Function::Mlabeledtr"
                } else {
                    "Math::Function::Tr"
                };
                encoded.push(json!({
                    "class": class,
                    "fields": {"parameter_one": cells},
                }));
                row_align_maps.push(row_aligns);
            }
            // The options map appears only when the tree carries rules or
            // alignments; the defaults decode from its absence. The
            // alignment lists are the MathML space-separated spellings
            // (rs#161).
            let mut fields = json!({"value": encoded});
            let mut options = json!({});
            let lines_spelling = |lines: &[TableLines]| {
                lines
                    .iter()
                    .map(|lines| match lines {
                        TableLines::None => "none",
                        TableLines::Solid => "solid",
                        TableLines::Dashed => "dashed",
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            if style
                .column_lines
                .iter()
                .any(|lines| *lines != TableLines::None)
            {
                options["columnlines"] = json!(lines_spelling(&style.column_lines));
            }
            if style
                .row_lines
                .iter()
                .any(|lines| *lines != TableLines::None)
            {
                options["rowlines"] = json!(lines_spelling(&style.row_lines));
            }
            match style.frame {
                TableLines::None => {}
                TableLines::Solid => options["frame"] = json!("solid"),
                TableLines::Dashed => options["frame"] = json!("dashed"),
            }
            // The spacing lists and the width are the CSS spellings the
            // decode parses back (rs#161, mirroring plurimath's table
            // attributes).
            let css_list = |lengths: &[crate::Length]| {
                json!(lengths
                    .iter()
                    .map(|length| length.to_css())
                    .collect::<Vec<_>>()
                    .join(" "))
            };
            if !style.row_spacing.is_empty() {
                options["rowspacing"] = css_list(&style.row_spacing);
            }
            if !style.column_spacing.is_empty() {
                options["columnspacing"] = css_list(&style.column_spacing);
            }
            if let Some(width) = style.width {
                options["width"] = json!(width.to_css());
            }
            if let Some(side) = style.side {
                options["side"] = json!(match side {
                    crate::LabelSide::Left => "left",
                    crate::LabelSide::Right => "right",
                });
            }
            // MathJax's remaining mtable vocabulary (rs#358): the MathML
            // attribute spellings the decode parses back.
            if let Some(displaystyle) = style.displaystyle {
                options["displaystyle"] = json!(if displaystyle { "true" } else { "false" });
            }
            if !style.column_width.is_empty() {
                options["columnwidth"] = json!(style
                    .column_width
                    .iter()
                    .map(|width| width.to_css())
                    .collect::<Vec<_>>()
                    .join(" "));
            }
            if let Some(equal) = style.equal_rows {
                options["equalrows"] = json!(if equal { "true" } else { "false" });
            }
            if let Some(equal) = style.equal_columns {
                options["equalcolumns"] = json!(if equal { "true" } else { "false" });
            }
            if let Some(align) = style.align {
                options["align"] = json!(align.to_css());
            }
            if !style.frame_spacing.is_empty() {
                options["framespacing"] = css_list(&style.frame_spacing);
            }
            if let Some(space) = style.min_label_spacing {
                options["minlabelspacing"] = json!(space.to_css());
            }
            if let Some(align) = style.indent_align {
                options["indentalign"] = json!(align.as_str());
            }
            if let Some(shift) = style.indent_shift {
                options["indentshift"] = json!(shift.to_css());
            }
            let align_spelling = |align: &crate::ColumnAlign| match align {
                crate::ColumnAlign::Left => "left",
                crate::ColumnAlign::Center => "center",
                crate::ColumnAlign::Right => "right",
            };
            let row_spelling = |align: &crate::RowAlign| match align {
                crate::RowAlign::Top => "top",
                crate::RowAlign::Center => "center",
                crate::RowAlign::Bottom => "bottom",
                crate::RowAlign::Baseline => "baseline",
            };
            // A cell's own alignment overrides its column's (Core 3.5): the
            // lifted cell alignments win for the columns they name.
            let mut column_align = style.column_align.clone();
            for row_aligns in &row_align_maps {
                for (column, align) in row_aligns.iter().enumerate() {
                    if let Some(align) = align {
                        if column >= column_align.len() {
                            column_align.resize(column + 1, crate::ColumnAlign::Center);
                        }
                        column_align[column] = *align;
                    }
                }
            }
            if !column_align.is_empty() {
                options["columnalign"] = json!(column_align
                    .iter()
                    .map(align_spelling)
                    .collect::<Vec<_>>()
                    .join(" "));
            }
            if !style.row_align.is_empty() {
                options["rowalign"] = json!(style
                    .row_align
                    .iter()
                    .map(row_spelling)
                    .collect::<Vec<_>>()
                    .join(" "));
            }
            if !options.as_object().unwrap().is_empty() {
                fields["options"] = options;
            }
            ("Math::Function::Table", fields)
        }
        Formula::Stack(align, rows) => {
            // plurimath's mstack is a Stackrel whose `parameter_two` rides
            // over `parameter_one`, so an N-row stack encodes as the nested
            // Stackrel chain that rendering implies. The stack geometry
            // (alignment, row positions, rule positions and lengths, group
            // shifts) rides an extension map on each Stackrel.
            (
                "Math::Function::Stackrel",
                encode_stack_chain(rows, *align, &fields_path, depth, budget)?,
            )
        }
        Formula::LongDivision(division) => {
            // plurimath's mlongdiv: the head children ride `parameter_one`
            // in source order; the style rides an options map the way the
            // table's rules do, and the default style emits none.
            let children_path = pointer(&fields_path, "parameter_one");
            let children = division
                .children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    encode_node(
                        child,
                        &pointer(&children_path, &index.to_string()),
                        depth + 1,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut fields = json!({"parameter_one": children});
            if division.style != LongDivStyle::Lefttop {
                fields["options"] = json!({"longdivstyle": "stackedleftlinetop"});
            }
            ("Math::Function::Longdiv", fields)
        }
        Formula::MathChoice { .. } => {
            // No plurimath class carries a style-conditional: the wire
            // refuses it typed rather than dropping a branch.
            return Err(refusal(WireErrorCode::UnsupportedClass, path));
        }
    };
    Ok(json!({"class": class, "fields": fields}))
}

/// The nested Stackrel chain for an elementary stack: each row rides
/// `parameter_two`, the rows under it ride `parameter_one`, and the empty
/// stack is a bare Stackrel.
fn encode_stack_chain(
    rows: &[StackRow],
    align: StackAlign,
    fields_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Value, WireError> {
    // The upstream envelope has no slot for the stack geometry, so the
    // geometry rides an extension map on each Stackrel the way the Table
    // options map carries its rule spellings. A row's options describe its
    // own `parameter_two`; the stack alignment belongs to the outermost
    // level.
    let mut fields = json!({"parameter_two": Value::Null, "parameter_one": Value::Null});
    for (index, row) in rows.iter().enumerate().rev() {
        let row_path = pointer(fields_path, &format!("rows/{index}"));
        let (value, options) = encode_stack_row(row, &row_path, depth, budget)?;
        let mut wrapped = json!({
            "parameter_two": value,
            "parameter_one": json!({
                "class": "Math::Function::Stackrel",
                "fields": fields,
            }),
        });
        if !options.is_empty() {
            wrapped["options"] = Value::Object(options);
        }
        fields = wrapped;
    }
    if align != StackAlign::DecimalPoint {
        let mut options = fields
            .get("options")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        options.insert(
            "stackalign".into(),
            json!(match align {
                StackAlign::Left => "left",
                StackAlign::Center => "center",
                StackAlign::Right => "right",
                StackAlign::DecimalPoint => unreachable!(),
            }),
        );
        fields["options"] = Value::Object(options);
    }
    Ok(fields)
}

/// One stack row on the wire: a plain formula sequence, an Msline, an
/// Msgroup of rows, or a Scarries row. The returned map carries the row's
/// geometry for the enclosing Stackrel.
fn encode_stack_row(
    row: &StackRow,
    row_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<(Value, Map<String, Value>), WireError> {
    let row_fields = pointer(row_path, "fields");
    match row {
        StackRow::Carries {
            position,
            location,
            cells,
        } => {
            // plurimath's mscarries is a Scarries whose `parameter_one`
            // wraps its carries: a lone carry is the bare node, several ride
            // a formula sequence. A carry with a strike or a placement is
            // plurimath's Scarry carrying an options map; a placeholder is a
            // Scarry with a null content.
            let cells_path = pointer(&row_fields, "parameter_one");
            let mut encoded = Vec::with_capacity(cells.len());
            for (cell_index, cell) in cells.iter().enumerate() {
                encoded.push(encode_carry_cell(
                    cell,
                    &pointer(&cells_path, &cell_index.to_string()),
                    depth,
                    budget,
                )?);
            }
            let value = match encoded.len() {
                0 => Value::Null,
                1 => encoded.swap_remove(0),
                _ => json!({"class": "Math::Formula", "fields": {"value": encoded}}),
            };
            let mut options = Map::new();
            if let Some(position) = position {
                options.insert("position".into(), json!(position));
            }
            if let Some(location) = location {
                options.insert("location".into(), json!(carry_location_spelling(*location)));
            }
            Ok((
                json!({"class": "Math::Function::Scarries", "fields": {"parameter_one": value}}),
                options,
            ))
        }
        StackRow::Cells { position, cells } => {
            let value_path = pointer(&row_fields, "value");
            let children = cells
                .iter()
                .enumerate()
                .map(|(cell_index, cell)| {
                    encode_node(
                        cell,
                        &pointer(&value_path, &cell_index.to_string()),
                        depth + 1,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut options = Map::new();
            if let Some(position) = position {
                options.insert("position".into(), json!(position));
            }
            Ok((
                json!({
                    "class": "Math::Formula",
                    "fields": {"value": children},
                }),
                options,
            ))
        }
        StackRow::Line { position, length } => {
            let mut options = Map::new();
            if let Some(position) = position {
                options.insert("position".into(), json!(position));
            }
            if let Some(length) = length {
                options.insert("length".into(), json!(length));
            }
            Ok((
                json!({
                    "class": "Math::Function::Msline",
                    "fields": {"parameter_one": Value::Null},
                }),
                options,
            ))
        }
        StackRow::Group {
            position,
            shift,
            rows: group,
        } => {
            let mut children = Vec::with_capacity(group.len());
            for (index, row) in group.iter().enumerate() {
                let child_path = pointer(&row_fields, &index.to_string());
                let (mut value, options) = encode_stack_row(row, &child_path, depth, budget)?;
                // A group's rows have no Stackrel level of their own, so a
                // row's geometry rides an options map inside the row node.
                if !options.is_empty() {
                    value["fields"]["options"] = Value::Object(options);
                }
                children.push(value);
            }
            let mut options = Map::new();
            if let Some(position) = position {
                options.insert("position".into(), json!(position));
            }
            if let Some(shift) = shift {
                options.insert("shift".into(), json!(shift));
            }
            Ok((
                json!({
                    "class": "Math::Function::Msgroup",
                    "fields": {"parameter_one": children},
                }),
                options,
            ))
        }
    }
}

/// One carry on the wire. A carry with nothing to strike and no placement is
/// plurimath's bare carry, the content itself; anything else is plurimath's
/// Scarry, with the strike and the placement in an options map.
fn encode_carry_cell(
    cell: &CarryCell,
    cell_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Value, WireError> {
    let content_path = pointer(&pointer(cell_path, "fields"), "parameter_one");
    let content = match &cell.content {
        Some(content) => Some(encode_node(content, &content_path, depth + 1, budget)?),
        None => None,
    };
    let mut options = Map::new();
    if let Some(crossout) = cell.crossout {
        options.insert("crossout".into(), json!(crossout_spelling(crossout)));
    }
    if let Some(location) = cell.location {
        options.insert("location".into(), json!(carry_location_spelling(location)));
    }
    if options.is_empty() {
        if let Some(content) = content {
            return Ok(content);
        }
    }
    let mut fields = json!({"parameter_one": content.unwrap_or(Value::Null)});
    if !options.is_empty() {
        fields["options"] = Value::Object(options);
    }
    Ok(json!({"class": "Math::Function::Scarry", "fields": fields}))
}

/// One carry off the wire: plurimath's bare carry is the content itself; a
/// Scarry carries its content (null for a placeholder) and its strike and
/// placement in an options map.
fn decode_carry_cell(
    value: &Value,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<CarryCell, WireError> {
    let object = value
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, path))?;
    if object.get("class").and_then(Value::as_str) != Some("Math::Function::Scarry") {
        return Ok(CarryCell {
            content: Some(decode_value(value, path, depth, budget)?),
            crossout: None,
            location: None,
        });
    }
    let fields_path = pointer(path, "fields");
    let fields = required(object, "fields", path)?
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
    closed(fields, &["parameter_one", "options"], &fields_path)?;
    let content_path = pointer(&fields_path, "parameter_one");
    let content = match required(fields, "parameter_one", &fields_path)? {
        Value::Null => None,
        node => Some(decode_value(node, &content_path, depth, budget)?),
    };
    let mut crossout = None;
    let mut location = None;
    if let Some(options) = fields.get("options") {
        let options_path = pointer(&fields_path, "options");
        let map = options
            .as_object()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?;
        for (key, value) in map {
            let key_path = pointer(&options_path, key);
            let spelling = value
                .as_str()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?;
            match key.as_str() {
                "crossout" => {
                    crossout = Some(
                        crossout_from_spelling(spelling)
                            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                    )
                }
                "location" => {
                    location = Some(
                        carry_location_from_spelling(spelling)
                            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &key_path))?,
                    )
                }
                _ => return Err(refusal(WireErrorCode::UnsupportedField, &key_path)),
            }
        }
    }
    Ok(CarryCell {
        content,
        crossout,
        location,
    })
}

/// The MathML `crossout` spellings.
fn crossout_spelling(crossout: Crossout) -> &'static str {
    match crossout {
        Crossout::Updiagonal => "updiagonalstrike",
        Crossout::Downdiagonal => "downdiagonalstrike",
        Crossout::Vertical => "verticalstrike",
        Crossout::Horizontal => "horizontalstrike",
    }
}

fn crossout_from_spelling(spelling: &str) -> Option<Crossout> {
    Some(match spelling {
        "updiagonalstrike" => Crossout::Updiagonal,
        "downdiagonalstrike" => Crossout::Downdiagonal,
        "verticalstrike" => Crossout::Vertical,
        "horizontalstrike" => Crossout::Horizontal,
        _ => return None,
    })
}

/// The MathML `location` spellings.
fn carry_location_spelling(location: CarryLocation) -> &'static str {
    match location {
        CarryLocation::N => "n",
        CarryLocation::Nw => "nw",
        CarryLocation::Ne => "ne",
        CarryLocation::W => "w",
        CarryLocation::E => "e",
        CarryLocation::S => "s",
        CarryLocation::Sw => "sw",
        CarryLocation::Se => "se",
    }
}

fn carry_location_from_spelling(spelling: &str) -> Option<CarryLocation> {
    Some(match spelling {
        "n" => CarryLocation::N,
        "nw" => CarryLocation::Nw,
        "ne" => CarryLocation::Ne,
        "w" => CarryLocation::W,
        "e" => CarryLocation::E,
        "s" => CarryLocation::S,
        "sw" => CarryLocation::Sw,
        "se" => CarryLocation::Se,
        _ => return None,
    })
}

/// Unwinds the nested Stackrel chain into stack rows: `parameter_two`
/// carries the row, `parameter_one` the rest of the stack, and each level's
/// `options` map carries that row's geometry (the outermost also carries
/// the stack alignment).
fn decode_stack_chain(
    fields: &Map<String, Value>,
    fields_path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<(Vec<StackRow>, StackAlign), WireError> {
    let options = fields.get("options").and_then(Value::as_object);
    let align = match options.and_then(|options| options.get("stackalign")) {
        None => StackAlign::DecimalPoint,
        Some(value) => {
            let value_path = pointer(&pointer(fields_path, "options"), "stackalign");
            match value.as_str() {
                Some("left") => StackAlign::Left,
                Some("center") => StackAlign::Center,
                Some("right") => StackAlign::Right,
                Some("decimalpoint") => StackAlign::DecimalPoint,
                _ => return Err(refusal(WireErrorCode::InvalidValue, &value_path)),
            }
        }
    };
    let under_path = pointer(fields_path, "parameter_one");
    let over = required(fields, "parameter_two", fields_path)?;
    let mut rows = Vec::new();
    if !over.is_null() {
        let geometry = RowGeometry {
            map: options,
            path: pointer(fields_path, "options"),
            chain: true,
        };
        rows.push(decode_stack_row(
            over,
            &geometry,
            &pointer(fields_path, "parameter_two"),
            depth,
            budget,
        )?);
    }
    match required(fields, "parameter_one", fields_path)? {
        Value::Null => Ok((rows, align)),
        under @ Value::Object(_) => {
            let under_path = under_path.clone();
            let under_fields = required(
                under.as_object().expect("object checked above"),
                "fields",
                &under_path,
            )?
            .as_object()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(&under_path, "fields")))?
            .clone();
            let under_class = required(
                under.as_object().expect("object checked above"),
                "class",
                &under_path,
            )?
            .as_str()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(&under_path, "class")))?
            .to_owned();
            if under_class != "Math::Function::Stackrel" {
                return Err(refusal(
                    WireErrorCode::UnsupportedClass,
                    &pointer(&under_path, "class"),
                ));
            }
            let (mut under_rows, _) = decode_stack_chain(
                &under_fields,
                &pointer(&under_path, "fields"),
                depth,
                budget,
            )?;
            rows.append(&mut under_rows);
            Ok((rows, align))
        }
        _ => Err(refusal(WireErrorCode::InvalidValue, &under_path)),
    }
}

/// A stack row's geometry map and where it sits. A row of the chain reads
/// the enclosing Stackrel's options, which also carry the stack alignment; a
/// row inside a group reads an options map inside its own node.
struct RowGeometry<'a> {
    map: Option<&'a Map<String, Value>>,
    /// The options map's own JSON Pointer.
    path: String,
    /// True for a row of the chain, whose map may carry `stackalign`.
    chain: bool,
}

impl<'a> RowGeometry<'a> {
    /// The geometry a row node at `path` carries in its own `fields.options`.
    fn own(object: &'a Map<String, Value>, path: &str) -> Result<Self, WireError> {
        let fields_path = pointer(path, "fields");
        let fields = required(object, "fields", path)?
            .as_object()
            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
        let options_path = pointer(&fields_path, "options");
        let map = match fields.get("options") {
            None => None,
            Some(options) => Some(
                options
                    .as_object()
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &options_path))?,
            ),
        };
        Ok(Self {
            map,
            path: options_path,
            chain: false,
        })
    }

    /// The keys this row's own fields may carry: an inner row also carries
    /// the options map itself.
    fn field_names<'key>(&self, own: &[&'key str]) -> Vec<&'key str> {
        if self.chain {
            own.to_vec()
        } else {
            let mut names = own.to_vec();
            names.push("options");
            names
        }
    }
    /// A geometry map may carry only the keys its row type reads; the stack
    /// alignment belongs to the chain.
    fn reject(&self, allowed: &[&str]) -> Result<(), WireError> {
        if let Some(map) = self.map {
            for key in map.keys() {
                if !allowed.contains(&key.as_str()) && !(self.chain && key == "stackalign") {
                    return Err(refusal(
                        WireErrorCode::UnsupportedField,
                        &pointer(&self.path, key),
                    ));
                }
            }
        }
        Ok(())
    }

    /// An integer geometry value, when the map carries the key.
    fn integer(&self, key: &str) -> Result<Option<i32>, WireError> {
        self.map
            .and_then(|map| map.get(key))
            .map(|value| {
                let number = value.as_i64().ok_or_else(|| {
                    refusal(WireErrorCode::InvalidValue, &pointer(&self.path, key))
                })?;
                i32::try_from(number)
                    .map_err(|_| refusal(WireErrorCode::InvalidValue, &pointer(&self.path, key)))
            })
            .transpose()
    }

    /// A spelled geometry value, when the map carries the key.
    fn spelling<T>(&self, key: &str, read: fn(&str) -> Option<T>) -> Result<Option<T>, WireError> {
        self.map
            .and_then(|map| map.get(key))
            .map(|value| {
                let spelling = value.as_str().ok_or_else(|| {
                    refusal(WireErrorCode::InvalidValue, &pointer(&self.path, key))
                })?;
                read(spelling)
                    .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(&self.path, key)))
            })
            .transpose()
    }
}

/// One stack row off the wire: a plain formula sequence, an Msline, an
/// Msgroup of rows, or a Scarries row, with its geometry.
fn decode_stack_row(
    value: &Value,
    geometry: &RowGeometry<'_>,
    path: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<StackRow, WireError> {
    let object = value
        .as_object()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, path))?;
    let class = required(object, "class", path)?
        .as_str()
        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &pointer(path, "class")))?;
    let fields_path = pointer(path, "fields");
    match class {
        "Math::Formula" => {
            geometry.reject(&["position"])?;
            let fields = required(object, "fields", path)?
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
            closed(
                fields,
                &geometry.field_names(&[
                    "value",
                    "displaystyle",
                    "input_string",
                    "left_right_wrapper",
                ]),
                &fields_path,
            )?;
            accept_descriptive(fields, &fields_path)?;
            match fields.get("displaystyle") {
                None => {}
                Some(value) if value.is_boolean() => {}
                Some(_) => {
                    return Err(refusal(
                        WireErrorCode::InvalidValue,
                        &pointer(&fields_path, "displaystyle"),
                    ))
                }
            }
            let value_path = pointer(&fields_path, "value");
            let children = required(fields, "value", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            let cells = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    let child_path = pointer(&value_path, &index.to_string());
                    decode_node(
                        child
                            .as_object()
                            .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &child_path))?,
                        &child_path,
                        depth,
                        budget,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(StackRow::Cells {
                position: geometry.integer("position")?,
                cells,
            })
        }
        "Math::Function::Msline" => {
            geometry.reject(&["position", "length"])?;
            let fields = required(object, "fields", path)?
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
            closed(
                fields,
                &geometry.field_names(&["parameter_one"]),
                &fields_path,
            )?;
            if !required(fields, "parameter_one", &fields_path)?.is_null() {
                return Err(refusal(
                    WireErrorCode::UnsupportedField,
                    &pointer(&fields_path, "parameter_one"),
                ));
            }
            Ok(StackRow::Line {
                position: geometry.integer("position")?,
                length: geometry.integer("length")?,
            })
        }
        "Math::Function::Msgroup" => {
            geometry.reject(&["position", "shift"])?;
            let fields = required(object, "fields", path)?
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
            closed(
                fields,
                &geometry.field_names(&["parameter_one"]),
                &fields_path,
            )?;
            let value_path = pointer(&fields_path, "parameter_one");
            let children = required(fields, "parameter_one", &fields_path)?
                .as_array()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &value_path))?;
            let rows = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    let child_path = pointer(&value_path, &index.to_string());
                    let object = child
                        .as_object()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &child_path))?;
                    let own = RowGeometry::own(object, &child_path)?;
                    decode_stack_row(child, &own, &child_path, depth, budget)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(StackRow::Group {
                position: geometry.integer("position")?,
                shift: geometry.integer("shift")?,
                rows,
            })
        }
        "Math::Function::Scarries" => {
            geometry.reject(&["position", "location"])?;
            let fields = required(object, "fields", path)?
                .as_object()
                .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &fields_path))?;
            closed(
                fields,
                &geometry.field_names(&["parameter_one"]),
                &fields_path,
            )?;
            let carries_path = pointer(&fields_path, "parameter_one");
            let carries = required(fields, "parameter_one", &fields_path)?;
            // plurimath wraps several carries in a formula sequence and
            // leaves a lone carry bare; null is a row without carries.
            let (cells, cells_path): (Vec<&Value>, String) = match carries {
                Value::Null => (Vec::new(), carries_path),
                Value::Object(_) if carries["class"] == "Math::Formula" => {
                    let items_path = pointer(&pointer(&carries_path, "fields"), "value");
                    let items = carries["fields"]["value"]
                        .as_array()
                        .ok_or_else(|| refusal(WireErrorCode::InvalidValue, &items_path))?;
                    (items.iter().collect(), items_path)
                }
                Value::Object(_) => (vec![carries], carries_path),
                _ => return Err(refusal(WireErrorCode::InvalidValue, &carries_path)),
            };
            let cells = cells
                .iter()
                .enumerate()
                .map(|(index, cell)| {
                    let cell_path = if cells.len() == 1 {
                        cells_path.clone()
                    } else {
                        pointer(&cells_path, &index.to_string())
                    };
                    decode_carry_cell(cell, &cell_path, depth, budget)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(StackRow::Carries {
                position: geometry.integer("position")?,
                location: geometry.spelling("location", carry_location_from_spelling)?,
                cells,
            })
        }
        _ => Err(refusal(
            WireErrorCode::UnsupportedClass,
            &pointer(path, "class"),
        )),
    }
}
