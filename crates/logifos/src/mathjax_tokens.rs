//! MathJax's MathML token identity and attributes for the `mathjax` profile
//! (rs#359).
//!
//! Plurimath's MathML conversion flattens the token element kinds into
//! model classes chosen by the glyph spelling: `<mo>a</mo>`, `<mo>1</mo>`,
//! `<mo>there exists</mo>` and a `<mo>` ascii arrow arrive as
//! `Math::Symbols::Symbol` without the operator marker, `<mi>α</mi>` and
//! `<mi>⇀</mi>` arrive as symbol classes that decode to operator tokens,
//! `<mi>∫</mi>` and `<mo>∫</mo>` both arrive as the bare
//! `Math::Function::Int`, and the `<mo>` `lspace` attribute is dropped
//! (only `rspace` survives, and only on a plain Symbol). MathJax keeps the
//! element's identity: an `<mo>` is an operator atom spaced by the operator
//! dictionary, an `<mi>` is an ordinary identifier (its single-character
//! italic default), an `<mn>` is an upright `<mn>` with the hyphen-to-minus
//! remap, and an authored `lspace`/`rspace` applies as written.
//!
//! This pass walks the MathML source and the model in document order and,
//! per token spelling, pairs the source token elements with the model's
//! token nodes when their counts agree: an `<mo>`-derived node becomes a
//! plain operator-marked Symbol carrying its authored spacing; an
//! `<mi>`-derived symbol class becomes a plain Symbol carrying the source
//! spelling; a `<mn>` gets MathJax's hyphen remap and, when the single
//! character would take the identifier italic default, the normal-variant
//! hint. A spelling whose source and model occurrences disagree (the
//! conversion collapsed it into a function or dropped it) is left
//! untouched.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::mathjax_source::{scan, Token};

/// The wire model's symbol-class prefix.
const CLASS_SPACE_PREFIX: &str = "Math::Symbols::";
/// The function classes the conversion gives a bare token spelling (the
/// word operator `mod`, the large operators, and the accent-like operators
/// MathJax reads as plain operators).
const BARE_FUNCTION_TOKENS: [&str; 13] = [
    "Math::Function::Mod",
    "Math::Function::Int",
    "Math::Function::Oint",
    "Math::Function::Sum",
    "Math::Function::Prod",
    "Math::Function::Hat",
    "Math::Function::Ul",
    "Math::Function::Tilde",
    "Math::Function::Ddot",
    "Math::Function::Bar",
    "Math::Function::Vec",
    "Math::Function::Obrace",
    "Math::Function::Ubrace",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tag {
    Mi,
    Mo,
    Mn,
}

struct SourceToken {
    tag: Tag,
    /// The token's display text: entity-decoded, whitespace folded.
    text: String,
    lspace: Option<String>,
    rspace: Option<String>,
    /// The effective `maxsize` / `minsize` of an `<mo>`: its own attribute
    /// or the nearest enclosing `<mstyle>`/`<math>` one.
    maxsize: Option<String>,
    minsize: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelKind {
    Symbol,
    Number,
    Class,
}

struct ModelToken {
    kind: ModelKind,
    /// The display text of a Symbol or Number value.
    text: String,
    /// The model class name of a Class token node.
    class: String,
    /// Whether an ancestor sets a mathvariant (a FontStyle wrapper).
    in_variant: bool,
}

/// What to do with one model token node, by its index in the collection
/// order.
#[derive(Default)]
struct Plan {
    decisions: BTreeMap<usize, Decision>,
}

enum Decision {
    /// Rewrite the node as a `Math::Symbols::Symbol` token: an operator
    /// with the authored spacing, or a plain identifier (`<mi>`).
    Symbol {
        value: String,
        operator: bool,
        lspace: Option<String>,
        rspace: Option<String>,
        max_size: Option<String>,
        min_size: Option<String>,
    },
    /// Rewrite an `<mn>`'s leading hyphen to the minus sign, and optionally
    /// wrap it in the normal-variant hint.
    Number { hyphen: bool, upright: bool },
}

/// Applies the source's token identities and attributes to the model.
pub(crate) fn apply(source: &str, model: &mut Value) {
    let source_tokens = scan_tokens(source);
    if source_tokens.is_empty() {
        return;
    }
    let mut model_tokens = Vec::new();
    collect_model_tokens(model, false, &mut model_tokens);
    let plan = plan(&source_tokens, &model_tokens);
    if plan.decisions.is_empty() {
        return;
    }
    let mut index = 0usize;
    apply_plan(model, &plan, &mut index);
}

enum FrameKind {
    Token {
        tag: Tag,
        text: String,
        lspace: Option<String>,
        rspace: Option<String>,
    },
    Annotation,
    Other,
}

struct Frame {
    name: String,
    kind: FrameKind,
    /// The effective `maxsize` / `minsize` inside this element (`<mstyle>`
    /// and `<math>` add their explicit values to the inherited attributes,
    /// MathJax's `addInheritedAttributes`).
    maxsize: Option<String>,
    minsize: Option<String>,
}

/// The source's token elements with direct text, in document order. Token
/// elements inside an annotation are skipped, and an empty `<mi>` is
/// skipped too (the conversion drops it).
fn scan_tokens(source: &str) -> Vec<SourceToken> {
    let mut out = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    for token in scan(source) {
        match token {
            Token::Start(tag) => {
                let in_annotation = stack
                    .iter()
                    .any(|frame| matches!(frame.kind, FrameKind::Annotation));
                let parent_max = stack.iter().rev().find_map(|frame| frame.maxsize.clone());
                let parent_min = stack.iter().rev().find_map(|frame| frame.minsize.clone());
                let inherited_max = if matches!(tag.name.as_str(), "mstyle" | "math") {
                    tag.attrs.get("maxsize").cloned().or(parent_max)
                } else {
                    parent_max
                };
                let inherited_min = if matches!(tag.name.as_str(), "mstyle" | "math") {
                    tag.attrs.get("minsize").cloned().or(parent_min)
                } else {
                    parent_min
                };
                if matches!(tag.name.as_str(), "annotation" | "annotation-xml") {
                    if !tag.self_closing {
                        stack.push(Frame {
                            name: tag.name,
                            kind: FrameKind::Annotation,
                            maxsize: inherited_max,
                            minsize: inherited_min,
                        });
                    }
                    continue;
                }
                if tag.self_closing {
                    if !in_annotation {
                        if let Some(kind) = token_tag(&tag.name) {
                            let maxsize = tag.attrs.get("maxsize").cloned().or(inherited_max);
                            let minsize = tag.attrs.get("minsize").cloned().or(inherited_min);
                            push_token(&mut out, kind, String::new(), &tag.attrs, maxsize, minsize);
                        }
                    }
                    continue;
                }
                let kind = if in_annotation {
                    FrameKind::Other
                } else if let Some(kind) = token_tag(&tag.name) {
                    let lspace = tag.attrs.get("lspace").map(|v| mathjax_space(v.as_str()));
                    let rspace = tag.attrs.get("rspace").map(|v| mathjax_space(v.as_str()));
                    FrameKind::Token {
                        tag: kind,
                        text: String::new(),
                        lspace,
                        rspace,
                    }
                } else {
                    FrameKind::Other
                };
                let token_frame = matches!(kind, FrameKind::Token { .. });
                let (maxsize, minsize) = if token_frame {
                    (
                        tag.attrs.get("maxsize").cloned().or(inherited_max),
                        tag.attrs.get("minsize").cloned().or(inherited_min),
                    )
                } else {
                    (inherited_max, inherited_min)
                };
                stack.push(Frame {
                    name: tag.name,
                    kind,
                    maxsize,
                    minsize,
                });
            }
            Token::End { name, .. } => {
                let Some(position) = stack.iter().rposition(|frame| frame.name == name) else {
                    continue;
                };
                if position + 1 != stack.len() {
                    // Misnested markup: drop the deeper frames unpaired.
                    stack.truncate(position);
                    continue;
                }
                if let Some(Frame {
                    kind:
                        FrameKind::Token {
                            tag,
                            text,
                            lspace,
                            rspace,
                        },
                    maxsize,
                    minsize,
                    ..
                }) = stack.pop()
                {
                    if tag == Tag::Mi && text.is_empty() {
                        continue;
                    }
                    out.push(SourceToken {
                        tag,
                        text: logifos_model::collapse_token_text(&text),
                        lspace,
                        rspace,
                        maxsize,
                        minsize,
                    });
                }
            }
            Token::Text(text) => {
                if let Some(Frame {
                    kind: FrameKind::Token { text: buffer, .. },
                    ..
                }) = stack.last_mut()
                {
                    buffer.push_str(&text);
                }
            }
        }
    }
    out
}

fn token_tag(name: &str) -> Option<Tag> {
    Some(match name {
        "mi" => Tag::Mi,
        "mo" => Tag::Mo,
        "mn" => Tag::Mn,
        _ => return None,
    })
}

fn push_token(
    out: &mut Vec<SourceToken>,
    tag: Tag,
    text: String,
    attrs: &BTreeMap<String, String>,
    maxsize: Option<String>,
    minsize: Option<String>,
) {
    if tag == Tag::Mi && text.is_empty() {
        return;
    }
    out.push(SourceToken {
        tag,
        text: logifos_model::collapse_token_text(&text),
        lspace: attrs.get("lspace").map(|v| mathjax_space(v.as_str())),
        rspace: attrs.get("rspace").map(|v| mathjax_space(v.as_str())),
        maxsize,
        minsize,
    });
}

/// MathJax's `length2em` for the `lspace`/`rspace` attribute values, as an
/// `em` spelling the wire's `MathSpace` parses: the named math spaces, the
/// other named lengths, and the em/ex/pt/pc/mu/px/in/mm/cm/% grammar; an
/// unreadable value takes MathJax's default 1 em.
fn mathjax_space(value: &str) -> String {
    if value.is_empty() {
        return "1em".to_owned();
    }
    if let Some(em) = named_mathspace(value) {
        return format_em(em);
    }
    let trimmed = value.trim_start();
    let (number, rest) = parse_number(trimmed);
    let unit = ["pt", "em", "ex", "mu", "px", "pc", "in", "mm", "cm", "%"]
        .into_iter()
        .find(|unit| rest.starts_with(unit));
    let Some(unit) = unit else {
        // A number with no unit is a multiple of the default em.
        return match number {
            Some(n) => format_em(n),
            None => "1em".to_owned(),
        };
    };
    let n = number.unwrap_or(1.0);
    let em = match unit {
        "em" => n,
        "ex" => n * 0.431,
        "pt" => n * 0.1,
        "pc" => n * 1.2,
        "mu" => n / 18.0,
        "px" => n / 16.0,
        "in" => n * 6.0,
        "mm" => n * (96.0 / 25.4) / 16.0,
        "cm" => n * (96.0 / 2.54) / 16.0,
        "%" => n / 100.0,
        _ => 1.0,
    };
    format_em(em)
}

fn named_mathspace(value: &str) -> Option<f64> {
    let em = match value {
        "veryverythinmathspace" => 1.0 / 18.0,
        "verythinmathspace" => 2.0 / 18.0,
        "thinmathspace" => 3.0 / 18.0,
        "mediummathspace" => 4.0 / 18.0,
        "thickmathspace" => 5.0 / 18.0,
        "verythickmathspace" => 6.0 / 18.0,
        "veryverythickmathspace" => 7.0 / 18.0,
        "negativeveryverythinmathspace" => -1.0 / 18.0,
        "negativeverythinmathspace" => -2.0 / 18.0,
        "negativethinmathspace" => -3.0 / 18.0,
        "negativemediummathspace" => -4.0 / 18.0,
        "negativethickmathspace" => -5.0 / 18.0,
        "negativeverythickmathspace" => -6.0 / 18.0,
        "negativeveryverythickmathspace" => -7.0 / 18.0,
        "thin" => 0.04,
        "medium" => 0.06,
        "thick" => 0.1,
        "normal" => 1.0,
        "big" => 2.0,
        "small" => std::f64::consts::FRAC_1_SQRT_2,
        _ => return None,
    };
    Some(em)
}

/// MathJax's number prefix of a length: an optional sign and a decimal.
fn parse_number(text: &str) -> (Option<f64>, &str) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let digits_start = i;
    let mut seen_point = false;
    while i < bytes.len() {
        match bytes[i] {
            b'0'..=b'9' => i += 1,
            b'.' if !seen_point => {
                seen_point = true;
                i += 1;
            }
            _ => break,
        }
    }
    let end = i;
    let has_digit = bytes[digits_start..end]
        .iter()
        .any(|byte| byte.is_ascii_digit());
    if !has_digit {
        return (None, text);
    }
    (text[..end].parse::<f64>().ok(), &text[end..])
}

fn format_em(em: f64) -> String {
    if em == 0.0 {
        "0em".to_owned()
    } else {
        format!("{em}em")
    }
}

/// The model's token nodes in document order: plain Symbols, Numbers, the
/// symbol classes the conversion gives token glyphs, and the bare function
/// tokens (`mod`, `∫`, `∮`, `∑`, `∏`).
fn collect_model_tokens(value: &Value, in_variant: bool, out: &mut Vec<ModelToken>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_model_tokens(item, in_variant, out);
            }
        }
        Value::Object(map) => {
            if let Some(token) = token_node(map, in_variant) {
                out.push(token);
                return;
            }
            let variant = in_variant || is_variant_wrapper(map);
            // A folded fence's delimiters are synthetic operator nodes: the
            // wire decode reads them as bare spellings and refuses a styled
            // delimiter (and the source's own `<mo>` elements are the row's
            // tokens), so the walk descends only into the fenced content.
            if is_fenced(map) {
                if let Some(content) = fenced_content(map) {
                    collect_model_tokens(content, variant, out);
                }
                return;
            }
            for key in ordered_keys(map) {
                if let Some(child) = map.get(&key) {
                    collect_model_tokens(child, variant, out);
                }
            }
        }
        _ => {}
    }
}

fn is_variant_wrapper(map: &Map<String, Value>) -> bool {
    map.get("class")
        .and_then(Value::as_str)
        .is_some_and(|class| class.starts_with("Math::Function::FontStyle"))
}

/// The token a model node carries, when it is one of the pass's token
/// nodes; a node that is not returns `None` and its children are walked.
fn token_node(map: &Map<String, Value>, in_variant: bool) -> Option<ModelToken> {
    let class = map.get("class")?.as_str()?;
    let fields = map.get("fields").and_then(Value::as_object);
    let field = |name: &str| fields.and_then(|fields| fields.get(name));
    let text = |field_name: &str| match field(field_name) {
        Some(Value::String(raw)) => logifos_model::token_display_text(raw),
        _ => String::new(),
    };
    match class {
        "Math::Symbols::Symbol" => Some(ModelToken {
            kind: ModelKind::Symbol,
            text: text("value"),
            class: class.to_owned(),
            in_variant,
        }),
        "Math::Number" => Some(ModelToken {
            kind: ModelKind::Number,
            text: text("value"),
            class: class.to_owned(),
            in_variant,
        }),
        _ if class.starts_with(CLASS_SPACE_PREFIX) => Some(ModelToken {
            kind: ModelKind::Class,
            text: String::new(),
            class: class.to_owned(),
            in_variant,
        }),
        _ if BARE_FUNCTION_TOKENS.contains(&class) && bare_function_token(fields) => {
            Some(ModelToken {
                kind: ModelKind::Class,
                text: String::new(),
                class: class.to_owned(),
                in_variant,
            })
        }
        _ => None,
    }
}

fn bare_function_token(fields: Option<&Map<String, Value>>) -> bool {
    let Some(fields) = fields else {
        return true;
    };
    ["parameter_one", "parameter_two", "parameter_three"]
        .into_iter()
        .all(|key| fields.get(key).is_none_or(Value::is_null))
}

/// The container keys of a model node in document order: the parameter
/// slots, then the value/rows, then anything else by name. Plurimath's
/// `Underset`, `Overset` and `Root` carry the base (radicand) in
/// `parameter_two` and the script (index) in `parameter_one`.
fn ordered_keys(map: &Map<String, Value>) -> Vec<String> {
    let class = map.get("class").and_then(Value::as_str).unwrap_or("");
    let swapped = matches!(
        class,
        "Math::Function::Underset" | "Math::Function::Overset" | "Math::Function::Root"
    );
    let rank = |key: &str| -> u8 {
        match (swapped, key) {
            (true, "parameter_two") => 0,
            (true, "parameter_one") => 1,
            (_, "parameter_one") => 0,
            (_, "parameter_two") => 1,
            (_, "parameter_three") => 2,
            (_, "parameter_four") => 3,
            (_, "value") => 4,
            _ => 5,
        }
    };
    let mut keys: Vec<&String> = map
        .iter()
        .filter(|(_, child)| child.is_object() || child.is_array())
        .map(|(key, _)| key)
        .collect();
    keys.sort_by(|left, right| rank(left).cmp(&rank(right)).then_with(|| left.cmp(right)));
    keys.into_iter().cloned().collect()
}

/// Whether a model node is a folded fence (`Math::Function::Fenced`).
fn is_fenced(map: &Map<String, Value>) -> bool {
    map.get("class").and_then(Value::as_str) == Some("Math::Function::Fenced")
}

/// A folded fence's content (`fields.parameter_two`), the only part of the
/// node whose tokens the source's own elements correspond to.
fn fenced_content(map: &Map<String, Value>) -> Option<&Value> {
    let content = map
        .get("fields")
        .and_then(Value::as_object)
        .and_then(|fields| fields.get("parameter_two"))?;
    (content.is_object() || content.is_array()).then_some(content)
}

/// The model classes a source spelling resolves to: the operator table's
/// class, with the bare function token classes the conversion gives the
/// word `mod` and the large operators `∫`, `∮`, `∑`, `∏`.
fn model_token_classes(text: &str) -> Vec<&'static str> {
    match text {
        "mod" => vec!["Math::Function::Mod"],
        "\u{222b}" => vec!["Math::Function::Int", "Math::Symbols::Int"],
        "\u{222e}" => vec!["Math::Function::Oint", "Math::Symbols::Oint"],
        "\u{2211}" => vec!["Math::Function::Sum", "Math::Symbols::Sum"],
        "\u{220f}" => vec!["Math::Function::Prod", "Math::Symbols::Prod"],
        "^" => vec!["Math::Function::Hat", "Math::Symbols::Hat"],
        "_" => vec!["Math::Function::Ul", "Math::Symbols::Ul"],
        "~" => vec!["Math::Function::Tilde", "Math::Symbols::Sptilde"],
        ".." => vec!["Math::Function::Ddot", "Math::Symbols::Ddot"],
        "\u{00af}" => vec!["Math::Function::Bar", "Math::Symbols::Bar"],
        "\u{2192}" => vec!["Math::Function::Vec", "Math::Symbols::Rightarrow"],
        "\u{23de}" => vec!["Math::Function::Obrace", "Math::Symbols::Obrace"],
        "\u{23df}" => vec!["Math::Function::Ubrace", "Math::Symbols::Ubrace"],
        "{" => vec![
            "Math::Symbols::Paren::Lbrace",
            "Math::Symbols::Paren::Lcurly",
        ],
        "}" => vec![
            "Math::Symbols::Paren::Rbrace",
            "Math::Symbols::Paren::Rcurly",
        ],
        "[" => vec![
            "Math::Symbols::Paren::Lsquare",
            "Math::Symbols::Paren::Lbrack",
        ],
        "]" => vec![
            "Math::Symbols::Paren::Rsquare",
            "Math::Symbols::Paren::Rbrack",
        ],
        _ => logifos_model::operator_class_name(text)
            .into_iter()
            .collect(),
    }
}

/// Whether the layout's operator gate accepts this spelling: no control
/// character, and a spelling longer than 16 bytes is symbol text only when
/// it carries ASCII whitespace (`operator::validate`, rs#408). A long
/// `<mo>` spelling the gate refuses (an undecoded named entity, a multi-word
/// operator name) keeps the conversion's plain Symbol and renders as symbol
/// text, as it did before the token pass.
fn operator_gate_accepts(text: &str) -> bool {
    !text.chars().any(char::is_control)
        && (text.len() <= 16 || text.chars().any(|c| c.is_ascii_whitespace()))
}

/// The token's `maxsize`/`minsize` when they spell lengths the wire's
/// `Length` grammar reads (MathJax's `length2em` set): a value it cannot
/// read is left to the natural stretch. Whitespace is trimmed, as MathJax's
/// length parser does.
fn stretch_limits(token: &SourceToken) -> (Option<String>, Option<String>) {
    let read = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty() && logifos_model::Length::parse(text).is_some())
            .map(str::to_owned)
    };
    (read(&token.maxsize), read(&token.minsize))
}

fn plan(source: &[SourceToken], model: &[ModelToken]) -> Plan {
    let mut plan = Plan::default();
    let mut texts: Vec<&str> = Vec::new();
    for token in source {
        if !texts.contains(&token.text.as_str()) {
            texts.push(token.text.as_str());
        }
    }
    for text in texts {
        let occurrences: Vec<usize> = source
            .iter()
            .enumerate()
            .filter(|(_, token)| token.text.as_str() == text)
            .map(|(index, _)| index)
            .collect();
        // Plain tokens first: Symbol and Number nodes carrying the text.
        let plain: Vec<usize> = model
            .iter()
            .enumerate()
            .filter(|(_, token)| {
                matches!(token.kind, ModelKind::Symbol | ModelKind::Number)
                    && token.text.as_str() == text
            })
            .map(|(index, _)| index)
            .collect();
        if plain.len() == occurrences.len()
            && occurrences
                .iter()
                .zip(&plain)
                .all(|(&s, &m)| compatibility(source[s].tag, model[m].kind))
        {
            for (&source_index, &model_index) in occurrences.iter().zip(&plain) {
                let token = &source[source_index];
                match (token.tag, model[model_index].kind) {
                    (Tag::Mo, ModelKind::Symbol) => {
                        if operator_gate_accepts(text) {
                            let (max_size, min_size) = stretch_limits(token);
                            plan.decisions.insert(
                                model_index,
                                Decision::Symbol {
                                    value: logifos_model::encode_token_text(text),
                                    operator: true,
                                    lspace: token.lspace.clone(),
                                    rspace: token.rspace.clone(),
                                    max_size,
                                    min_size,
                                },
                            );
                        }
                    }
                    (Tag::Mn, ModelKind::Number) => {
                        let hyphen = token.text.starts_with('-');
                        let upright = !model[model_index].in_variant
                            && token.text.chars().count() == 1
                            && takes_identifier_italic(token.text.chars().next().unwrap_or(' '));
                        if hyphen || upright {
                            plan.decisions
                                .insert(model_index, Decision::Number { hyphen, upright });
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        // Classed tokens: the conversion gave the spelling a symbol class
        // (or a bare function token class).
        let classes = model_token_classes(text);
        if classes.is_empty() {
            continue;
        }
        let classed: Vec<usize> = model
            .iter()
            .enumerate()
            .filter(|(_, token)| {
                token.kind == ModelKind::Class && classes.contains(&token.class.as_str())
            })
            .map(|(index, _)| index)
            .collect();
        if classed.len() != occurrences.len()
            || occurrences
                .iter()
                .any(|&index| source[index].tag == Tag::Mn)
        {
            continue;
        }
        for (&source_index, &model_index) in occurrences.iter().zip(&classed) {
            let token = &source[source_index];
            match token.tag {
                Tag::Mo => {
                    // A symbol class already decodes to its operator token;
                    // only an authored spacing or stretch limit changes it
                    // (the cell's spelling is then carried on a plain Symbol
                    // so the hints have a token to ride).
                    let (max_size, min_size) = stretch_limits(token);
                    if !operator_gate_accepts(text)
                        || (model[model_index].class.starts_with(CLASS_SPACE_PREFIX)
                            && token.lspace.is_none()
                            && token.rspace.is_none()
                            && max_size.is_none()
                            && min_size.is_none())
                    {
                        continue;
                    }
                    plan.decisions.insert(
                        model_index,
                        Decision::Symbol {
                            value: logifos_model::encode_token_text(text),
                            operator: true,
                            lspace: token.lspace.clone(),
                            rspace: token.rspace.clone(),
                            max_size,
                            min_size,
                        },
                    );
                }
                Tag::Mi => {
                    plan.decisions.insert(
                        model_index,
                        Decision::Symbol {
                            value: logifos_model::encode_token_text(text),
                            operator: false,
                            lspace: None,
                            rspace: None,
                            max_size: None,
                            min_size: None,
                        },
                    );
                }
                Tag::Mn => {}
            }
        }
    }
    plan
}

fn compatibility(tag: Tag, kind: ModelKind) -> bool {
    match tag {
        Tag::Mn => kind == ModelKind::Number,
        Tag::Mi | Tag::Mo => kind == ModelKind::Symbol,
    }
}

/// Whether the default identifier italic would change this single
/// character: the Latin letters, the Greek letters and the Greek symbol
/// characters MathJax's italic table carries.
fn takes_identifier_italic(character: char) -> bool {
    character.is_ascii_alphabetic()
        || matches!(
            character,
            '\u{391}'..='\u{3a9}'
                | '\u{3b1}'..='\u{3c9}'
                | '\u{3f4}'
                | '\u{2202}'
                | '\u{2207}'
                | '\u{3f5}'
                | '\u{3d1}'
                | '\u{3f0}'
                | '\u{3d5}'
                | '\u{3f1}'
                | '\u{3d6}'
        )
}

fn apply_plan(value: &mut Value, plan: &Plan, index: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                apply_plan(item, plan, index);
            }
        }
        Value::Object(map) => {
            if token_node(map, false).is_some() {
                let at = *index;
                *index += 1;
                if let Some(decision) = plan.decisions.get(&at) {
                    apply_decision(value, decision);
                }
                return;
            }
            if is_fenced(map) {
                if let Some(content) = map
                    .get_mut("fields")
                    .and_then(Value::as_object_mut)
                    .and_then(|fields| fields.get_mut("parameter_two"))
                {
                    if content.is_object() || content.is_array() {
                        apply_plan(content, plan, index);
                    }
                }
                return;
            }
            let keys = ordered_keys(map);
            for key in keys {
                if let Some(child) = map.get_mut(&key) {
                    apply_plan(child, plan, index);
                }
            }
        }
        _ => {}
    }
}

fn apply_decision(value: &mut Value, decision: &Decision) {
    match decision {
        Decision::Symbol {
            value: text,
            operator,
            lspace,
            rspace,
            max_size,
            min_size,
        } => {
            let mut fields = Map::new();
            fields.insert("value".to_owned(), json!(text));
            let mut options = Map::new();
            if *operator {
                options.insert("operator".to_owned(), json!(true));
            } else if logifos_model::is_large_operator_text(&logifos_model::token_display_text(
                text,
            )) {
                // A non-operator token whose spelling names a large operator
                // (`<mi>&#x222b;</mi>`): an explicit marker keeps the wire
                // decode from promoting it to an operator token.
                options.insert("symbol".to_owned(), json!(true));
            }
            if let Some(lspace) = lspace {
                options.insert("lspace".to_owned(), json!(lspace));
            }
            if let Some(rspace) = rspace {
                options.insert("rspace".to_owned(), json!(rspace));
            }
            if let Some(max_size) = max_size {
                options.insert("maxsize".to_owned(), json!(max_size));
            }
            if let Some(min_size) = min_size {
                options.insert("minsize".to_owned(), json!(min_size));
            }
            if !options.is_empty() {
                fields.insert("options".to_owned(), Value::Object(options));
            }
            *value = json!({
                "class": "Math::Symbols::Symbol",
                "fields": Value::Object(fields),
            });
        }
        Decision::Number { hyphen, upright } => {
            if *hyphen {
                if let Some(raw) = value
                    .get("fields")
                    .and_then(Value::as_object)
                    .and_then(|fields| fields.get("value"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                {
                    if let Some(position) = raw.find('-') {
                        let mut replaced = String::with_capacity(raw.len() + 10);
                        replaced.push_str(&raw[..position]);
                        replaced.push_str("&#x2212;");
                        replaced.push_str(&raw[position + 1..]);
                        if let Some(fields) = value.get_mut("fields").and_then(Value::as_object_mut)
                        {
                            fields.insert("value".to_owned(), json!(replaced));
                        }
                    }
                }
            }
            if *upright {
                let original = value.take();
                *value = json!({
                    "class": "Math::Formula::Styled",
                    "fields": {
                        "hints": {"mathvariant": "normal"},
                        "value": [original],
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_space_grammar_follows_mathjax_length2em() {
        assert_eq!(mathjax_space("0em"), "0em");
        assert_eq!(mathjax_space("0"), "0em");
        assert_eq!(mathjax_space("2"), "2em");
        assert_eq!(mathjax_space("1em"), "1em");
        assert_eq!(mathjax_space("0.2em"), "0.2em");
        assert_eq!(mathjax_space("thinmathspace"), format_em(3.0 / 18.0));
        assert_eq!(mathjax_space("thickmathspace"), format_em(5.0 / 18.0));
        assert_eq!(
            mathjax_space("negativethinmathspace"),
            format_em(-3.0 / 18.0)
        );
        assert_eq!(mathjax_space("2.5ex"), format_em(2.5 * 0.431));
        assert_eq!(mathjax_space("10px"), "0.625em");
        assert_eq!(mathjax_space("0%"), "0em");
        assert_eq!(mathjax_space("INVALID"), "1em");
        assert_eq!(mathjax_space(""), "1em");
    }

    #[test]
    fn an_mstyle_stretch_limit_reaches_its_mo_delimiters() {
        let source = "<math><mstyle maxsize=\"100%\"><mrow><mo minsize=\"2em\">(</mo>\
                      <mi>x</mi><mo>)</mo></mrow></mstyle></math>";
        let tokens = scan_tokens(source);
        let maxs: Vec<Option<&str>> = tokens.iter().map(|t| t.maxsize.as_deref()).collect();
        let mins: Vec<Option<&str>> = tokens.iter().map(|t| t.minsize.as_deref()).collect();
        assert_eq!(maxs, vec![Some("100%"), Some("100%"), Some("100%")]);
        assert_eq!(mins, vec![Some("2em"), None, None]);
    }

    #[test]
    fn an_mi_large_operator_keeps_the_explicit_symbol_marker() {
        let source = "<math><mrow><mi>&#x222b;</mi><mi>x</mi></mrow></math>";
        let mut model = json!({
            "class": "Math::Formula",
            "fields": {"value": [
                {"class": "Math::Function::Int", "fields": {
                    "parameter_one": null, "parameter_two": null, "parameter_three": null
                }},
                {"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}
            ]}
        });
        apply(source, &mut model);
        let node = &model["fields"]["value"][0]["fields"];
        assert_eq!(node["options"]["symbol"], json!(true));
    }

    #[test]
    fn the_scan_pairs_token_text_and_attributes_in_document_order() {
        let source =
            "<math><mrow><mo lspace=\"0.2em\" rspace=\"thinmathspace\"> there exists </mo>\
                      <mi>x</mi><mn>-1</mn><mo></mo>\
                      <semantics><mi>y</mi><annotation-xml><mi>z</mi></annotation-xml></semantics>\
                      </mrow></math>";
        let tokens = scan_tokens(source);
        let shape: Vec<(Tag, &str, Option<&str>, Option<&str>)> = tokens
            .iter()
            .map(|token| {
                (
                    token.tag,
                    token.text.as_str(),
                    token.lspace.as_deref(),
                    token.rspace.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            shape,
            vec![
                (
                    Tag::Mo,
                    "there exists",
                    Some("0.2em"),
                    Some("0.16666666666666666em")
                ),
                (Tag::Mi, "x", None, None),
                (Tag::Mn, "-1", None, None),
                (Tag::Mo, "", None, None),
                (Tag::Mi, "y", None, None),
            ]
        );
    }

    #[test]
    fn fenced_rows_rewrite_their_content_tokens() {
        let mut model = json!({
            "class": "Math::Formula",
            "fields": {"value": [{
                "class": "Math::Function::Fenced",
                "fields": {
                    "parameter_one": {
                        "class": "Math::Symbols::Paren::Lround",
                        "fields": {"value": null}
                    },
                    "parameter_two": [{
                        "class": "Math::Number",
                        "fields": {"value": "-1"}
                    }],
                    "parameter_three": {
                        "class": "Math::Symbols::Paren::Rround",
                        "fields": {"value": null}
                    }
                }
            }]}
        });
        let source = "<math><mrow><mo>(</mo><mn>-1</mn><mo>)</mo></mrow></math>";
        apply(source, &mut model);
        let content = &model["fields"]["value"][0]["fields"]["parameter_two"][0];
        assert_eq!(content["fields"]["value"], json!("&#x2212;1"));
    }

    #[test]
    fn only_identifier_italic_characters_take_the_mn_normal_hint() {
        assert!(takes_identifier_italic('b'));
        assert!(takes_identifier_italic('\u{3b1}'));
        assert!(takes_identifier_italic('\u{2202}'));
        assert!(!takes_identifier_italic('1'));
        assert!(!takes_identifier_italic(','));
    }

    #[test]
    fn the_operator_gate_keeps_long_spellings_as_plain_symbols() {
        assert!(operator_gate_accepts("+"));
        assert!(operator_gate_accepts("RenderMathMLOper"));
        assert!(operator_gate_accepts("there exists"));
        assert!(!operator_gate_accepts("RenderMathMLOperator"));
        assert!(!operator_gate_accepts("&DoubleVerticalBar;"));
        assert!(!operator_gate_accepts("a\u{1}b"));
    }
}
