use logifos_layout::{
    font::FontProvider,
    layout::{layout, LayoutOptions},
};
use logifos_model::{Formula, WireError, WireErrorCode, FORMULA_CONTRACT};
use logifos_svg::{emit, SvgOptions};
use logifos_syntax_mathml::{
    parse, transform, write, ParseErrorKind, TransformErrorKind, WriteErrorKind,
};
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
) -> Vec<Observation> {
    let mut observations = Vec::new();
    let result = execute(kind, source, fonts, &mut observations, captured);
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
) -> Result<(), Observation> {
    let refusal = |stage, category| Observation::new(stage, Outcome::Refusal, category);
    if kind == "bootstrap-request" {
        let reply = logifos_facade::request_json(source);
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
    if kind == "latex" {
        // The LaTeX syntax crate (gate 4): the same stages as the MathML
        // path, through the LaTeX parser, transformer and canonical writer.
        let text =
            std::str::from_utf8(source).map_err(|_| refusal("parse", "invalid_utf8".to_owned()))?;
        let tokens = logifos_syntax_latex::parse(text).map_err(|e| {
            refusal(
                "parse",
                match e.kind {
                    logifos_syntax_latex::ParseErrorKind::InvalidUtf8 => "invalid_utf8",
                    logifos_syntax_latex::ParseErrorKind::MalformedLatex => "malformed_latex",
                    logifos_syntax_latex::ParseErrorKind::UnsupportedSyntax => "unsupported_syntax",
                    logifos_syntax_latex::ParseErrorKind::ResourceLimit => "resource_limit",
                }
                .into(),
            )
        })?;
        passed("parse", observations);
        let formula = logifos_syntax_latex::transform(&tokens).map_err(|e| {
            refusal(
                "transform",
                match e.kind {
                    logifos_syntax_latex::ParseErrorKind::MalformedLatex => "malformed_latex",
                    logifos_syntax_latex::ParseErrorKind::UnsupportedSyntax => "unsupported_syntax",
                    logifos_syntax_latex::ParseErrorKind::InvalidUtf8 => "invalid_utf8",
                    logifos_syntax_latex::ParseErrorKind::ResourceLimit => "resource_limit",
                }
                .into(),
            )
        })?;
        passed("transform", observations);
        let output = logifos_syntax_latex::write(&formula).map_err(|e| {
            refusal(
                "writer",
                match e.kind {
                    logifos_syntax_latex::WriteErrorKind::UnsupportedConstruct => {
                        "unsupported_construct"
                    }
                    logifos_syntax_latex::WriteErrorKind::ResourceLimit => "resource_limit",
                }
                .into(),
            )
        })?;
        passed("writer", observations);
        let reparsed = logifos_syntax_latex::parse(&output).map_err(|_| {
            Observation::new("roundtrip", Outcome::Failure, "invalid_writer_output")
        })?;
        let restored = logifos_syntax_latex::transform(&reparsed).map_err(|_| {
            Observation::new(
                "roundtrip",
                Outcome::Failure,
                "untransformable_writer_output",
            )
        })?;
        if restored != formula {
            return Err(Observation::new(
                "roundtrip",
                Outcome::Failure,
                "formula_mismatch",
            ));
        }
        passed("roundtrip", observations);
        return render(formula, fonts, observations, captured);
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
        return render(formula, fonts, observations, captured);
    }
    if kind != "mathml" {
        return Err(Observation::new(
            "input",
            Outcome::Failure,
            "unsupported_input_kind",
        ));
    }
    let document = parse(source).map_err(|e| {
        refusal(
            "parse",
            match e.kind {
                ParseErrorKind::InvalidUtf8 => "invalid_utf8",
                ParseErrorKind::MalformedXml => "malformed_xml",
                ParseErrorKind::UnsafeXml => "unsafe_xml",
                ParseErrorKind::UnsupportedSyntax => "unsupported_syntax",
                ParseErrorKind::ResourceLimit => "resource_limit",
                ParseErrorKind::InvalidLimits => "invalid_limits",
            }
            .into(),
        )
    })?;
    passed("parse", observations);
    let formula = transform(&document).map_err(|e| {
        refusal(
            "transform",
            match e.kind {
                TransformErrorKind::UnsupportedElement => "unsupported_element",
                TransformErrorKind::UnsupportedAttribute => "unsupported_attribute",
                TransformErrorKind::UnsupportedOperator => "unsupported_operator",
                TransformErrorKind::UnsupportedContent => "unsupported_content",
                TransformErrorKind::InvalidStructure => "invalid_structure",
                TransformErrorKind::ResourceLimit => "resource_limit",
            }
            .into(),
        )
    })?;
    passed("transform", observations);
    let output = write(&formula).map_err(|e| {
        refusal(
            "writer",
            match e.kind {
                WriteErrorKind::InvalidStructure => "invalid_structure",
                WriteErrorKind::UnsupportedOperator => "unsupported_operator",
                WriteErrorKind::InvalidCharacter => "invalid_character",
                WriteErrorKind::ResourceLimit => "resource_limit",
            }
            .into(),
        )
    })?;
    passed("writer", observations);
    let reparsed = parse(&output)
        .map_err(|_| Observation::new("roundtrip", Outcome::Failure, "invalid_writer_output"))?;
    let restored = transform(&reparsed).map_err(|_| {
        Observation::new(
            "roundtrip",
            Outcome::Failure,
            "untransformable_writer_output",
        )
    })?;
    if restored != formula {
        return Err(Observation::new(
            "roundtrip",
            Outcome::Failure,
            "formula_mismatch",
        ));
    }
    passed("roundtrip", observations);
    render(formula, fonts, observations, captured)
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
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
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

/// Lays the formula out with the grading font and emits it deterministically;
/// the tail every input kind shares once a Formula exists.
fn render(
    formula: Formula,
    fonts: Option<&mut FontProvider>,
    observations: &mut Vec<Observation>,
    captured: &mut Option<Capture>,
) -> Result<(), Observation> {
    let refusal = |category: String| Observation::new("layout", Outcome::Refusal, category);
    let fonts = fonts.ok_or_else(|| refusal("font_not_configured".to_owned()))?;
    let boxes = layout(
        &formula,
        fonts,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display: false,
        },
    )
    .map_err(|e| refusal(e.code().to_owned()))?;
    passed("layout", observations);
    let svg = emit(&boxes.tree, &boxes.glyphs, &SvgOptions::default()).map_err(|e| {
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
    let repeated = emit(&boxes.tree, &boxes.glyphs, &SvgOptions::default())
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
