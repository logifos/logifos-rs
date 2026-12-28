use logifos_layout::{
    font::FontProvider,
    layout::{layout, LayoutError, LayoutOptions},
};
use logifos_model::{Formula, WireError, WireErrorCode, FORMULA_CONTRACT};
use logifos_svg::{emit, SvgOptions};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Pass,
    Refusal,
    Failure,
}
impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Refusal => "refusal",
            Self::Failure => "failure",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Observation {
    pub stage: &'static str,
    pub outcome: Outcome,
    pub category: String,
    /// Where a typed refusal points inside the case, when the refusing
    /// stage names a position: the wire's JSON pointer and its class, the
    /// converter's message.
    pub detail: Option<String>,
}

impl Observation {
    pub fn new(stage: &'static str, outcome: Outcome, category: impl Into<String>) -> Self {
        Self {
            stage,
            outcome,
            category: category.into(),
            detail: None,
        }
    }
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn value(&self) -> Value {
        match &self.detail {
            None => {
                json!({"stage":self.stage,"outcome":self.outcome.as_str(),"category":self.category})
            }
            Some(detail) => {
                json!({"stage":self.stage,"outcome":self.outcome.as_str(),"category":self.category,"detail":detail})
            }
        }
    }
}

fn passed(stage: &'static str, observations: &mut Vec<Observation>) {
    observations.push(Observation::new(stage, Outcome::Pass, "complete"));
}

use crate::Capture;

/// Runs the pipeline and captures the emitted artifacts of a fully passing
/// case, for the canon comparison and the desired-render emission.
pub(crate) fn run_capturing(
    kind: &str,
    source: &[u8],
    fonts: Option<&mut FontProvider>,
    captured: &mut Option<Capture>,
    settings: crate::ProfileSettings,
) -> Vec<Observation> {
    let mut observations = Vec::new();
    let result = execute(kind, source, fonts, &mut observations, captured, settings);
    if let Err(observation) = result {
        observations.push(observation);
    }
    observations
}

fn execute(
    kind: &str,
    source: &[u8],
    fonts: Option<&mut FontProvider>,
    observations: &mut Vec<Observation>,
    captured: &mut Option<Capture>,
    settings: crate::ProfileSettings,
) -> Result<(), Observation> {
    let refusal = |stage, category| Observation::new(stage, Outcome::Refusal, category);
    if kind == "bootstrap-request" {
        let reply = logifos::request_json(source);
        if reply["ok"] == false {
            return match reply["error"]["code"].as_str() {
                Some(code) => Err(refusal("facade", code.to_owned())),
                None => Err(Observation::new(
                    "facade",
                    Outcome::Failure,
                    "missing_error_code",
                )),
            };
        }
        if reply["ok"] != true {
            return Err(Observation::new(
                "facade",
                Outcome::Failure,
                "invalid_response",
            ));
        }
        passed("facade", observations);
        return Ok(());
    }
    if kind == "conversion_refused" {
        // The converter refused this source (#94): the document carries its
        // typed error, and the refusal is recorded as that side's.
        let (category, detail) = conversion_refusal(source);
        let observation = refusal("conversion", category);
        return Err(if detail.is_empty() {
            observation
        } else {
            observation.with_detail(detail)
        });
    }
    if kind == "formula_wire" {
        // A pre-converted model (#94): plurimath's conversion already produced
        // the Formula wire JSON, so the case enters at the wire and skips the
        // syntax stages. Fidelity of the conversion stays on that side.
        let formula = decode_wire_document(source).map_err(|(category, detail)| {
            detail.map_or(refusal("wire", category.to_owned()), |detail| {
                refusal("wire", category.to_owned()).with_detail(detail)
            })
        })?;
        passed("wire", observations);
        return render(formula, fonts, observations, captured, false, false);
    }
    if kind != "latex" && kind != "mathml" {
        return Err(Observation::new(
            "input",
            Outcome::Failure,
            "unsupported_input_kind",
        ));
    }
    // The conversion is plurimath's (rs#211): the notation source parses
    // through its facade into the Formula model this engine consumes. Its
    // writer and round-trip law stay on plurimath's side, not this pipeline.
    let text =
        std::str::from_utf8(source).map_err(|_| refusal("parse", "invalid_utf8".to_owned()))?;
    let mut model = convert_plurimath(text, kind).map_err(|failure| refused("parse", failure))?;
    let display = settings.mathjax && kind == "mathml" && mathjax_display(text);
    if settings.mathjax && kind == "mathml" {
        set_root_displaystyle(&mut model, display);
    }
    passed("parse", observations);
    let formula = formula_of(&model).map_err(|failure| refused("transform", failure))?;
    passed("transform", observations);
    render(
        formula,
        fonts,
        observations,
        captured,
        display,
        settings.mathjax,
    )
}

/// MathJax's display style for a MathML document: display style when the
/// root `math` asks for it (`display="block"` or `displaystyle="true"`) or
/// wraps its content in a top-level `mstyle displaystyle="true"`, inline
/// otherwise — MathJax renders a plain `<math>` inline, unlike MathML
/// Core's `displaystyle: true` default (rs#284).
fn mathjax_display(source: &str) -> bool {
    let Some(start) = source.find("<math") else {
        return false;
    };
    let rest = &source[start..];
    let Some(end) = rest.find('>') else {
        return false;
    };
    let tag = &rest[..end];
    if let Some(value) = attribute(tag, "displaystyle") {
        return value == "true";
    }
    if let Some(value) = attribute(tag, "display") {
        if value == "block" {
            return true;
        }
        if value == "inline" {
            return false;
        }
    }
    let content = rest[end + 1..].trim_start();
    if content
        .get(..7)
        .is_some_and(|head| head.eq_ignore_ascii_case("<mstyle"))
    {
        let mstyle = &content[..content.find('>').unwrap_or(content.len())];
        if attribute(mstyle, "displaystyle").is_some_and(|value| value == "true") {
            return true;
        }
    }
    false
}

/// The value of an XML attribute in a start tag, lower-cased.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut from = 0;
    while let Some(at) = tag[from..].find(name) {
        let start = from + at;
        from = start + name.len();
        let preceded = start > 0 && bytes[start - 1].is_ascii_whitespace();
        let mut i = from;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if !preceded || i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            return None;
        }
        let quote = bytes[i];
        let value_start = i + 1;
        let value_end = tag[value_start..].find(quote as char)? + value_start;
        return Some(tag[value_start..value_end].to_ascii_lowercase());
    }
    None
}

/// Plurimath's conversion carries `displaystyle: true` for every `<math>`
/// (MathML Core's root default), which would override a layout option;
/// the mathjax-profile canon writes the document's own display style into
/// the root field instead.
fn set_root_displaystyle(model: &mut Value, display: bool) {
    if let Some(fields) = model
        .as_object_mut()
        .and_then(|object| object.get_mut("fields"))
        .and_then(Value::as_object_mut)
    {
        if fields.contains_key("displaystyle") {
            fields.insert("displaystyle".into(), Value::Bool(display));
        }
    }
}

/// A plurimath conversion refusal as one observation: its stable error code
/// is the category, its message the detail.
fn refused(stage: &'static str, (category, detail): (String, Option<String>)) -> Observation {
    let observation = Observation::new(stage, Outcome::Refusal, category);
    match detail {
        Some(detail) => observation.with_detail(detail),
        None => observation,
    }
}

/// A refusal detail is bounded to 1024 UTF-16 units, the wire's own bound
/// (`crates/logifos/src/wire.rs`): plurimath's LaTeX refusals list every
/// expected token and can run to tens of kilobytes.
fn bounded_detail(detail: &str) -> String {
    if detail.encode_utf16().count() <= 1024 {
        return detail.to_owned();
    }
    let mut bounded = String::new();
    let mut units = 0;
    for character in detail.chars() {
        let width = character.len_utf16();
        if units + width > 1024 {
            break;
        }
        bounded.push(character);
        units += width;
    }
    bounded
}

/// The plurimath conversion boundary (rs#211): the notation source parses on
/// plurimath's side into the Formula model this engine consumes.
fn convert_plurimath(text: &str, notation: &str) -> Result<Value, (String, Option<String>)> {
    plurimath_facade::parse(text, notation).map_err(|error| {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .filter(|message| !message.is_empty())
            .map(bounded_detail);
        let stable = |code: &str| {
            !code.is_empty()
                && code.len() <= 64
                && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        };
        let category = match error.get("code").and_then(Value::as_str) {
            Some(code) if stable(code) => code.to_owned(),
            _ => "conversion_error".to_owned(),
        };
        (category, message)
    })
}

/// The converted model as the engine's Formula: the wire decode is lossless
/// or names where it refused.
fn formula_of(model: &Value) -> Result<Formula, (String, Option<String>)> {
    let object = model
        .as_object()
        .ok_or(("invalid_model".to_owned(), None))?;
    Formula::from_wire(object).map_err(|error| {
        let category = match error.code {
            WireErrorCode::MissingField => "missing_field",
            WireErrorCode::InvalidValue => "invalid_value",
            WireErrorCode::UnsupportedField => "unsupported_field",
            WireErrorCode::UnsupportedClass => "unsupported_class",
            WireErrorCode::UnsupportedOperator => "unsupported_operator",
            WireErrorCode::ResourceLimit => "resource_limit",
        };
        (category.to_owned(), wire_gap(model, &error))
    })
}

/// The `formula_wire` document: the Formula wire model under `formula` and
/// the contract identity it was converted against under `formula_contract`,
/// which is the facade's render request without its envelope. The identity
/// must be the pinned contract; the model must decode without loss. A model
/// refusal also names where it points inside the model.
fn decode_wire_document(source: &[u8]) -> Result<Formula, (&'static str, Option<String>)> {
    let document = logifos_json::decode(source).map_err(|_| ("invalid_document", None))?;
    let object = document.as_object().ok_or(("invalid_document", None))?;
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["formula", "formula_contract"] {
        return Err(("invalid_document", None));
    }
    let contract = FORMULA_CONTRACT;
    let pinned = json!({
        "origin": contract.origin,
        "revision": contract.revision,
        "schema_path": contract.definition_path,
        "sha256": contract.sha256,
    });
    let identity = &object["formula_contract"];
    if identity
        .as_object()
        .is_none_or(|value| value.len() != 4 || value.values().any(|field| !field.is_string()))
    {
        return Err(("invalid_contract", None));
    }
    if identity != &pinned {
        return Err(("unsupported_contract", None));
    }
    let model = object["formula"]
        .as_object()
        .ok_or(("invalid_document", None))?;
    Formula::from_wire(model).map_err(|error| {
        let category = match error.code {
            WireErrorCode::MissingField => "missing_field",
            WireErrorCode::InvalidValue => "invalid_value",
            WireErrorCode::UnsupportedField => "unsupported_field",
            WireErrorCode::UnsupportedClass => "unsupported_class",
            WireErrorCode::UnsupportedOperator => "unsupported_operator",
            WireErrorCode::ResourceLimit => "resource_limit",
        };
        (category, wire_gap(&object["formula"], &error))
    })
}

/// The `conversion_refused` document, `{"refused": <the converter's error>}`:
/// its `code` is the category when it is a stable spelling, its `message`
/// the detail.
fn conversion_refusal(source: &[u8]) -> (String, String) {
    let invalid = || ("invalid_document".to_owned(), String::new());
    let Ok(document) = logifos_json::decode(source) else {
        return invalid();
    };
    let Some(object) = document.as_object() else {
        return invalid();
    };
    if object.len() != 1 || !object.contains_key("refused") {
        return invalid();
    }
    let Some(error) = document["refused"].as_object() else {
        return invalid();
    };
    let message = bounded_detail(
        error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    let stable = |code: &str| {
        !code.is_empty()
            && code.len() <= 64
            && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    let category = match error.get("code").and_then(Value::as_str) {
        Some(code) if stable(code) => code.to_owned(),
        _ => "conversion_error".to_owned(),
    };
    (category, message)
}

/// Where a wire refusal points: the class nearest around its JSON pointer.
/// A gap in the wire is named by a class and a position inside it.
fn wire_gap(model: &Value, error: &WireError) -> Option<String> {
    let mut node = model;
    let mut class = node["class"].as_str();
    for segment in error.path.split('/').skip(1) {
        let key = segment.replace("~1", "/").replace("~0", "~");
        node = match (key.parse::<usize>(), node.as_array()) {
            (Ok(index), Some(items)) => items.get(index).unwrap_or(&Value::Null),
            _ => node.get(key.as_str()).unwrap_or(&Value::Null),
        };
        if let Some(name) = node["class"].as_str() {
            class = Some(name);
        }
    }
    class.map(|class| format!("{class} {}", error.path))
}

/// What a layout refusal names beyond its code: the character a stack-wide
/// glyph search exhausted on, the operator without a layout, the construct
/// not laid out yet.
fn layout_detail(error: &LayoutError) -> Option<String> {
    match error {
        LayoutError::Font(font) => font
            .missing_char
            .map(|c| format!("U+{:04X} {c:?}", c as u32)),
        LayoutError::UnsupportedOperator(operator) => {
            Some(format!("unsupported_operator:{operator}"))
        }
        LayoutError::NotLaidOutYet => Some("not_laid_out_yet".to_owned()),
        _ => None,
    }
}

/// Lays the formula out with the grading font and emits it deterministically;
/// the tail every input kind shares once a Formula exists.
fn render(
    formula: Formula,
    fonts: Option<&mut FontProvider>,
    observations: &mut Vec<Observation>,
    captured: &mut Option<Capture>,
    display: bool,
    reuse_glyphs_flag: bool,
) -> Result<(), Observation> {
    let refusal = |category: String| Observation::new("layout", Outcome::Refusal, category);
    let fonts = fonts.ok_or_else(|| refusal("font_not_configured".to_owned()))?;
    let boxes = layout(
        &formula,
        fonts,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display,
        },
    )
    .map_err(|error| {
        let observation = refusal(error.code().to_owned());
        match layout_detail(&error) {
            Some(detail) => observation.with_detail(detail),
            None => observation,
        }
    })?;
    passed("layout", observations);
    let options = SvgOptions {
        reuse_glyphs: reuse_glyphs_flag,
        ..SvgOptions::default()
    };
    let svg = emit(&boxes.tree, &boxes.glyphs, &options).map_err(|e| {
        Observation::new(
            "emit",
            Outcome::Failure,
            match e {
                logifos_svg::SvgError::InvalidColor => "invalid_color",
                logifos_svg::SvgError::InvalidXmlCharacter => "invalid_xml_character",
                logifos_svg::SvgError::InvalidPadding => "invalid_padding",
                logifos_svg::SvgError::Geometry(_) => "invalid_geometry",
                logifos_svg::SvgError::Outline(_) => "invalid_outline",
            },
        )
    })?;
    let repeated = emit(&boxes.tree, &boxes.glyphs, &options)
        .map_err(|_| Observation::new("emit", Outcome::Failure, "repeat_refused"))?;
    if svg != repeated {
        return Err(Observation::new(
            "emit",
            Outcome::Failure,
            "nondeterministic_output",
        ));
    }
    let metrics = svg.metrics();
    *captured = Some(Capture {
        svg: svg.as_str().to_owned(),
        metrics: (metrics.width(), metrics.height(), metrics.depth()),
    });
    passed("emit", observations);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{attribute, bounded_detail, mathjax_display};

    #[test]
    fn mathjax_display_follows_the_sources_display_convention() {
        assert!(!mathjax_display(
            "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"
        ));
        assert!(mathjax_display("<math display=\"block\"><mfrac/></math>"));
        assert!(mathjax_display("<math displaystyle='true'><mfrac/></math>"));
        assert!(mathjax_display(
            "<math><mstyle displaystyle=\"true\"><mfrac/></mstyle></math>"
        ));
        assert!(!mathjax_display(
            "<math><mstyle displaystyle=\"false\"><mfrac/></mstyle></math>"
        ));
        assert!(!mathjax_display("<math display=\"inline\"><mfrac/></math>"));
        assert_eq!(attribute("<math displaystyle=\"true\">", "display"), None);
    }

    #[test]
    fn details_are_bounded_to_the_wires_1024_utf16_units() {
        assert_eq!(bounded_detail("short"), "short");
        let long = format!("{}tail", "x".repeat(2000));
        assert_eq!(bounded_detail(&long).len(), 1024);
        let wide = "😀".repeat(600);
        assert_eq!(bounded_detail(&wide).encode_utf16().count(), 1024);
    }
}
