//! Typed Rust calls over the versioned JSON boundary.
//!
//! Every function builds the request envelope the runtimes send, passes it
//! through [`crate::request_json`] (the single wire implementation) and
//! decodes the reply into typed results or a typed refusal. `options` is the
//! same per-call options object the wire accepts, left as a [`Value`].

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::request_json;

/// The notation a `parse` converts (the wire's `format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// MathML.
    Mathml,
    /// LaTeX, converted through plurimath's facade.
    Latex,
    /// Typst math notation, converted through plurimath's facade.
    Typst,
}

impl Format {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mathml => "mathml",
            Self::Latex => "latex",
            Self::Typst => "typst",
        }
    }
}

/// The output a `render` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// SVG, the implemented output.
    Svg,
    /// PNG, refused `UNSUPPORTED_OUTPUT` by the core.
    Png,
}

impl Output {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
        }
    }
}

/// The refusal codes the engine emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    /// The message is not UTF-8.
    #[serde(rename = "INVALID_UTF8")]
    InvalidUtf8,
    /// The message is not strict JSON.
    #[serde(rename = "INVALID_JSON")]
    InvalidJson,
    /// A transport ABI version other than 1.
    #[serde(rename = "UNSUPPORTED_ABI")]
    UnsupportedAbi,
    /// A schema version other than 1.
    #[serde(rename = "UNSUPPORTED_SCHEMA")]
    UnsupportedSchema,
    /// A missing or misshapen field, or an invalid limit.
    #[serde(rename = "INVALID_REQUEST")]
    InvalidRequest,
    /// An unknown option key.
    #[serde(rename = "UNKNOWN_OPTION")]
    UnknownOption,
    /// A request, source, depth, font or response ceiling was exceeded.
    #[serde(rename = "RESOURCE_LIMIT")]
    ResourceLimit,
    /// The conversion refused the source document.
    #[serde(rename = "INVALID_SOURCE")]
    InvalidSource,
    /// A `render` model that does not decode as the wire vocabulary.
    #[serde(rename = "INVALID_FORMULA")]
    InvalidFormula,
    /// A `formula_contract` other than the pinned one.
    #[serde(rename = "UNSUPPORTED_CONTRACT")]
    UnsupportedContract,
    /// An output the core does not provide.
    #[serde(rename = "UNSUPPORTED_OUTPUT")]
    UnsupportedOutput,
    /// A `render` without fonts.
    #[serde(rename = "MISSING_FONT")]
    MissingFont,
    /// A font resource that is not canonical, unique or usable.
    #[serde(rename = "INVALID_FONT")]
    InvalidFont,
    /// A font resource whose bytes do not match its SHA-256.
    #[serde(rename = "FONT_HASH_MISMATCH")]
    FontHashMismatch,
    /// A Formula construct or font feature without layout yet.
    #[serde(rename = "NOT_IMPLEMENTED")]
    NotImplemented,
    /// The face lacks a required glyph.
    #[serde(rename = "MISSING_GLYPH")]
    MissingGlyph,
    /// The face lacks the MATH table constants.
    #[serde(rename = "MISSING_METRICS")]
    MissingMetrics,
    /// The layout produced a non-finite or out-of-range measurement.
    #[serde(rename = "INVALID_GEOMETRY")]
    InvalidGeometry,
    /// The SVG emitter refused the laid-out tree.
    #[serde(rename = "RENDER_FAILED")]
    RenderFailed,
    /// The `transform` operation, which has no pinned contract.
    #[serde(rename = "UNPINNED_CONTRACT")]
    UnpinnedContract,
    /// The chosen alternative-text writer refused the formula.
    #[serde(rename = "UNSUPPORTED_ALT_TEXT")]
    UnsupportedAltText,
}

impl ErrorCode {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidUtf8 => "INVALID_UTF8",
            Self::InvalidJson => "INVALID_JSON",
            Self::UnsupportedAbi => "UNSUPPORTED_ABI",
            Self::UnsupportedSchema => "UNSUPPORTED_SCHEMA",
            Self::InvalidRequest => "INVALID_REQUEST",
            Self::UnknownOption => "UNKNOWN_OPTION",
            Self::ResourceLimit => "RESOURCE_LIMIT",
            Self::InvalidSource => "INVALID_SOURCE",
            Self::InvalidFormula => "INVALID_FORMULA",
            Self::UnsupportedContract => "UNSUPPORTED_CONTRACT",
            Self::UnsupportedOutput => "UNSUPPORTED_OUTPUT",
            Self::MissingFont => "MISSING_FONT",
            Self::InvalidFont => "INVALID_FONT",
            Self::FontHashMismatch => "FONT_HASH_MISMATCH",
            Self::NotImplemented => "NOT_IMPLEMENTED",
            Self::MissingGlyph => "MISSING_GLYPH",
            Self::MissingMetrics => "MISSING_METRICS",
            Self::InvalidGeometry => "INVALID_GEOMETRY",
            Self::RenderFailed => "RENDER_FAILED",
            Self::UnpinnedContract => "UNPINNED_CONTRACT",
            Self::UnsupportedAltText => "UNSUPPORTED_ALT_TEXT",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Where a refusal was decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// The message never became JSON.
    Decode,
    /// Every later refusal.
    Contract,
}

impl Stage {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decode => "decode",
            Self::Contract => "contract",
        }
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A typed engine refusal: the `error` object of a refused envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    /// The refusal code.
    pub code: ErrorCode,
    /// Diagnostic text, not a stable API.
    pub message: String,
    /// JSON Pointer into the request; empty means the whole message.
    pub path: String,
    /// Where the refusal was decided.
    pub stage: Stage,
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = if self.path.is_empty() {
            "/"
        } else {
            self.path.as_str()
        };
        write!(
            formatter,
            "{} at {} ({}): {}",
            self.code, path, self.stage, self.message
        )
    }
}

impl std::error::Error for Failure {}

/// A call's error: the engine's refusal, or a reply that did not match the
/// wire contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// The engine refused the request with a typed [`Failure`].
    Refused(Failure),
    /// The reply did not match the wire contract.
    InvalidResponse(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(failure) => failure.fmt(formatter),
            Self::InvalidResponse(message) => write!(formatter, "invalid response: {message}"),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<Failure> for ApiError {
    fn from(failure: Failure) -> Self {
        Self::Refused(failure)
    }
}

/// The Formula contract identity a parse records and a render asserts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractIdentity {
    /// Upstream repository URL.
    pub origin: String,
    /// Full 40-character upstream revision.
    pub revision: String,
    /// Upstream schema path.
    pub schema_path: String,
    /// SHA-256 of the exact original schema file.
    pub sha256: String,
}

impl ContractIdentity {
    /// The engine's pinned Formula contract (`logifos_model::FORMULA_CONTRACT`).
    pub fn formula() -> Self {
        let pin = logifos_model::FORMULA_CONTRACT;
        Self {
            origin: pin.origin.to_owned(),
            revision: pin.revision.to_owned(),
            schema_path: pin.definition_path.to_owned(),
            sha256: pin.sha256.to_owned(),
        }
    }
}

/// The per-call resource ceilings the engine advertises, by name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// Request envelope byte ceiling.
    pub request_bytes: u64,
    /// JSON container depth ceiling.
    pub json_depth: u64,
    /// Source document byte ceiling.
    pub source_bytes: u64,
    /// Model tree node ceiling.
    pub tree_nodes: u64,
    /// Model tree depth ceiling.
    pub tree_depth: u64,
    /// Font resource count ceiling.
    pub font_count: u64,
    /// Font bytes per resource ceiling.
    pub font_bytes: u64,
    /// Font bytes across the call ceiling.
    pub total_font_bytes: u64,
    /// Response envelope byte ceiling.
    pub response_bytes: u64,
    /// Positioned glyph ceiling.
    pub glyphs: u64,
    /// Batch item count ceiling.
    pub batch_items: u64,
}

/// The `negotiate` result: operations, outputs, contract and limits.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    /// Always `"capabilities"`.
    pub kind: String,
    /// The ABI versions the engine speaks.
    pub abi_versions: Vec<u32>,
    /// The schema versions the engine speaks.
    pub schema_versions: Vec<u32>,
    /// The operations the engine implements.
    pub implemented_operations: Vec<String>,
    /// The outputs the engine provides.
    pub outputs: Vec<String>,
    /// The pinned Formula contract identity.
    pub formula_contract: ContractIdentity,
    /// Always `None`: the engine has no syntax contract.
    pub syntax_contract: Option<ContractIdentity>,
    /// The effective hard limits.
    pub limits: Limits,
}

/// The `parse` result: the Formula wire model and the contract it was
/// encoded against.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParsedFormula {
    /// The Formula wire model (`{class, fields}`).
    pub model: Value,
    /// The contract identity the model was encoded against.
    pub formula_contract: ContractIdentity,
}

/// The `render` result: the SVG document and its receipt.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SvgResult {
    /// The SVG document.
    pub svg: String,
    /// What produced the document: its hash, the engine version, the faces
    /// the layout drew on and the contract identity.
    pub receipt: Receipt,
}

/// One face a render drew on, as the receipt names it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptFont {
    /// The font resource id the request supplied.
    pub id: String,
    /// The SHA-256 the request proved the font bytes against.
    pub sha256: String,
    /// The face within the font the layout used.
    pub face_index: u16,
}

/// The `render` receipt (rs#267): a consumer verifies which engine, fonts
/// and contract produced a document from these four fields alone.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    /// SHA-256 of the SVG document's UTF-8 bytes.
    pub svg_sha256: String,
    /// The engine version (`logifos::ENGINE_VERSION`).
    pub engine_version: String,
    /// The faces the layout drew on, in `fallback_order`.
    pub fonts: Vec<ReceiptFont>,
    /// The contract the Formula was encoded against.
    pub formula_contract: ContractIdentity,
}

impl AsRef<str> for SvgResult {
    fn as_ref(&self) -> &str {
        &self.svg
    }
}

impl fmt::Display for SvgResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.svg)
    }
}

/// One `batch` request item: a `parse` or a `render` without the version
/// fields and options.
#[derive(Debug, Clone)]
pub enum BatchItem {
    /// A `parse` item: convert `source` from `format`.
    Parse {
        /// The notation of the source.
        format: Format,
        /// The source document.
        source: String,
    },
    /// A `render` item: lay out a Formula wire model.
    Render {
        /// The Formula wire model.
        formula: Value,
        /// The contract identity the model was encoded against.
        formula_contract: ContractIdentity,
        /// The requested output.
        output: Output,
    },
}

impl BatchItem {
    /// A `parse` item.
    pub fn parse(format: Format, source: impl Into<String>) -> Self {
        Self::Parse {
            format,
            source: source.into(),
        }
    }

    /// A `render` item.
    pub fn render(formula: Value, formula_contract: ContractIdentity, output: Output) -> Self {
        Self::Render {
            formula,
            formula_contract,
            output,
        }
    }

    fn wire(&self) -> Value {
        match self {
            Self::Parse { format, source } => {
                json!({ "op": "parse", "format": format.as_str(), "source": source })
            }
            Self::Render {
                formula,
                formula_contract,
                output,
            } => json!({
                "op": "render",
                "formula": formula,
                "formula_contract": formula_contract,
                "output": output.as_str(),
            }),
        }
    }
}

/// One batch item's result.
#[derive(Debug, Clone)]
pub enum OperationResult {
    /// A parse result.
    Parsed(ParsedFormula),
    /// A render result.
    Svg(SvgResult),
}

/// One batch item's outcome: its result, or its typed refusal.
#[derive(Debug, Clone)]
pub enum BatchOutcome {
    /// The item succeeded.
    Ok(OperationResult),
    /// The item was refused; the batch carried on.
    Refused(Failure),
}

/// The `batch` result: one outcome per item, in request order.
#[derive(Debug, Clone)]
pub struct BatchResult {
    /// The item outcomes.
    pub items: Vec<BatchOutcome>,
}

/// `negotiate`: the engine's capabilities and effective limits.
pub fn negotiate(options: Option<&Value>) -> Result<Capabilities, ApiError> {
    let reply = request_json(envelope("negotiate", options).to_string().as_bytes());
    let capabilities: Capabilities = send(reply, typed)?;
    if capabilities.kind != "capabilities" {
        return Err(ApiError::InvalidResponse(
            "the capabilities kind is not capabilities".into(),
        ));
    }
    Ok(capabilities)
}

/// `parse`: convert a source into the Formula wire model and its contract.
pub fn parse(
    source: &str,
    format: Format,
    options: Option<&Value>,
) -> Result<ParsedFormula, ApiError> {
    let mut request = envelope("parse", options);
    request["format"] = json!(format.as_str());
    request["source"] = json!(source);
    let reply = request_json(request.to_string().as_bytes());
    send(reply, typed)
}

/// `render`: lay out a Formula wire model under the pinned contract.
pub fn render(
    formula: &Value,
    formula_contract: &ContractIdentity,
    output: Output,
    options: Option<&Value>,
) -> Result<SvgResult, ApiError> {
    let mut request = envelope("render", options);
    request["formula"] = formula.clone();
    request["formula_contract"] = json!(formula_contract);
    request["output"] = json!(output.as_str());
    let reply = request_json(request.to_string().as_bytes());
    send(reply, typed)
}

/// Parse a MathML source and render it under the contract the parse returned.
pub fn render_mathml(source: &str, options: Option<&Value>) -> Result<SvgResult, ApiError> {
    let parsed = parse(source, Format::Mathml, options)?;
    render(
        &parsed.model,
        &parsed.formula_contract,
        Output::Svg,
        options,
    )
}

/// Parse a LaTeX source and render it under the contract the parse returned.
pub fn render_latex(source: &str, options: Option<&Value>) -> Result<SvgResult, ApiError> {
    let parsed = parse(source, Format::Latex, options)?;
    render(
        &parsed.model,
        &parsed.formula_contract,
        Output::Svg,
        options,
    )
}

/// Parse a Typst math source and render it under the contract the parse
/// returned.
pub fn render_typst(source: &str, options: Option<&Value>) -> Result<SvgResult, ApiError> {
    let parsed = parse(source, Format::Typst, options)?;
    render(
        &parsed.model,
        &parsed.formula_contract,
        Output::Svg,
        options,
    )
}

/// MathJax's display style for a MathML document: display style when the
/// root `math` asks for it (`display="block"` or `displaystyle="true"`) or
/// wraps its content in a top-level `mstyle displaystyle="true"`, inline
/// otherwise — MathJax renders a plain `<math>` inline, unlike the
/// conversion's `displaystyle: true` default (rs#304).
pub fn mathjax_display(source: &str) -> bool {
    let Some(start) = source.find("<math") else {
        return false;
    };
    let rest = &source[start..];
    let Some(end) = rest.find('>') else {
        return false;
    };
    let tag = &rest[..end];
    // MathJax's MmlMath computes `displaystyle || display === "block"`: an
    // explicit displaystyle="true" makes the formula display, and a block
    // display (the MathML Core `display="block"`, or the MathML 3
    // `mode="display"` that sets the inherited display to block unless the
    // element authors its own) wins even beside displaystyle="false".
    if attribute(tag, "displaystyle").is_some_and(|value| value == "true") {
        return true;
    }
    match attribute(tag, "display") {
        Some(value) if value == "block" => return true,
        Some(_) => {}
        None => {
            if attribute(tag, "mode").is_some_and(|value| value == "display") {
                return true;
            }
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

/// Writes the document's MathJax display style into a wire model (rs#304):
/// the root `Math::Formula`'s `displaystyle` field and every nested row's,
/// where the model carries one. The conversion marks each row with the
/// inherited `displaystyle: true` default (MathML Core's `<math>` default),
/// and a nested row's hint would otherwise override the root's inline style
/// (rs#346); a nested `Math::Formula::Mstyle` keeps the `displaystyle` its
/// source authored. The wire's `parse` applies it for a request whose design
/// profile is `mathjax`.
pub fn apply_mathjax_display(source: &str, model: &mut Value) {
    apply_displaystyle(model, mathjax_display(source));
}

/// Writes the MathML source's `mtable` attributes into a wire model
/// (rs#358): the conversion carries only `frame`, `rowlines` and
/// `columnlines`, so the rest of MathJax's table vocabulary — including
/// the attributes inherited from `<math>`/`<mstyle>` ancestors, the
/// per-row and per-cell alignments, and the removal of the conversion's
/// columnline separator cells — is applied here. The wire's `parse` runs
/// it for a MathML request whose design profile is `mathjax`.
pub fn apply_mathjax_tables(source: &str, model: &mut Value) {
    crate::mathjax_tables::apply(source, model);
}

/// Writes the source's script-versus-limits placement for the large
/// operators the conversion collapses (rs#313): an `<munder>`, `<mover>` or
/// `<munderover>` over an integral or a sum/product becomes its limits
/// construct, a `<msub>`/`<msup>`/`<msubsup>` its scripts construct, and an
/// authored `movablelimits` rides the base as a hint. The wire's `parse`
/// runs it for a MathML request whose design profile is `mathjax`, as does
/// the corpus pipeline.
pub fn apply_mathjax_limits(source: &str, model: &mut Value) {
    crate::mathjax_limits::apply(source, model);
}

/// Writes the source's token identities and attributes into a wire model
/// (rs#359): an `<mo>` the conversion flattened to a plain Symbol becomes an
/// operator-marked Symbol, an `<mi>` the conversion gave a symbol class
/// becomes a plain Symbol, an `<mn>` takes the upright hint and the
/// hyphen-to-minus remap, and an authored `lspace`/`rspace` rides the
/// token. The wire's `parse` runs it for a MathML request whose design
/// profile is `mathjax`, as does the corpus pipeline.
pub fn apply_mathjax_tokens(source: &str, model: &mut Value) {
    crate::mathjax_tokens::apply(source, model);
}

/// Writes MathJax's `<mfenced>` attribute defaults into a wire model
/// (rs#393): the absent `open`/`close` delimiters become `(`/`)`, an empty
/// one is removed, `[ \t\n\r]` is stripped from the delimiters and
/// separators, and a short separator list repeats its last character to one
/// separator per gap, with the delimiters marked as upright fence operators
/// (the `Math::Formula::Styled` hints and the Fenced `mathjax` option the
/// wire decode reads). The wire's `parse` runs it for a MathML request whose
/// design profile is `mathjax`, as does the corpus pipeline.
pub fn apply_mathjax_fences(source: &str, model: &mut Value) {
    crate::mathjax_fences::apply(source, model);
}

/// Writes the MathML source's `mfrac` attributes into a wire model
/// (rs#360): the conversion keeps `linethickness` and `bevelled` but drops
/// `numalign`/`denomalign`, and neither inherits `numalign`, `denomalign`
/// nor `linethickness` from `<math>`/`<mstyle>` ancestors. The wire's
/// `parse` runs it for a MathML request whose design profile is `mathjax`,
/// as does the corpus pipeline.
pub fn apply_mathjax_fractions(source: &str, model: &mut Value) {
    crate::mathjax_fractions::apply(source, model);
}

/// MathJax's recovery from malformed MathML (rs#315): the source rewritten
/// with every element MathJax's verification replaces by an error box turned
/// into a `<merror>` carrying the element's kind name, or `None` when the
/// source needs no recovery. The wire's `parse` and the corpus pipeline run
/// it for a MathML source under the `mathjax` design profile before the
/// conversion, so the model, the alternative text and the layout all read
/// the recovered document.
pub fn mathjax_recover(source: &str) -> Option<String> {
    crate::mathjax_errors::recover(source)
}

fn apply_displaystyle(node: &mut Value, display: bool) {
    match node {
        Value::Array(items) => {
            for item in items {
                apply_displaystyle(item, display);
            }
        }
        Value::Object(object) => {
            let class = object
                .get("class")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let Some(fields) = object.get_mut("fields").and_then(Value::as_object_mut) else {
                return;
            };
            let mut child_display = display;
            match class.as_deref() {
                Some("Math::Formula" | "Math::Formula::Mrow") => {
                    if fields.contains_key("displaystyle") {
                        fields.insert("displaystyle".into(), Value::Bool(display));
                    }
                }
                // An mstyle's displaystyle is authored (or the inherited
                // default; the conversion cannot tell them apart, so the
                // author's value stands).
                Some("Math::Formula::Mstyle") => {
                    if let Some(value) = fields.get("displaystyle").and_then(Value::as_bool) {
                        child_display = value;
                    }
                }
                _ => {}
            }
            for value in fields.values_mut() {
                if value.is_object() || value.is_array() {
                    apply_displaystyle(value, child_display);
                }
            }
        }
        _ => {}
    }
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

/// `batch`: run `parse` and `render` items under one shared options block.
pub fn batch(items: &[BatchItem], options: Option<&Value>) -> Result<BatchResult, ApiError> {
    let mut request = envelope("batch", options);
    request["items"] = Value::Array(items.iter().map(BatchItem::wire).collect());
    let reply = request_json(request.to_string().as_bytes());
    send(reply, decode_batch)
}

fn envelope(operation: &str, options: Option<&Value>) -> Value {
    let mut request = json!({ "abi_version": 1, "schema_version": 1, "op": operation });
    if let Some(options) = options {
        request["options"] = options.clone();
    }
    request
}

fn send<T>(reply: Value, decode: impl FnOnce(Value) -> Result<T, ApiError>) -> Result<T, ApiError> {
    if reply.get("ok") == Some(&Value::Bool(true)) {
        let result = reply
            .get("result")
            .cloned()
            .ok_or_else(|| ApiError::InvalidResponse("the reply carries no result".into()))?;
        return decode(result);
    }
    let error = reply.get("error").cloned().ok_or_else(|| {
        ApiError::InvalidResponse("the reply carries neither result nor error".into())
    })?;
    let failure: Failure =
        typed(error).map_err(|_| ApiError::InvalidResponse("the refusal is malformed".into()))?;
    Err(ApiError::Refused(failure))
}

fn typed<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, ApiError> {
    serde_json::from_value(value).map_err(|error| ApiError::InvalidResponse(error.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBatch {
    items: Vec<RawOutcome>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutcome {
    ok: bool,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<Failure>,
}

fn decode_batch(result: Value) -> Result<BatchResult, ApiError> {
    let raw: RawBatch = typed(result)?;
    let items = raw
        .items
        .into_iter()
        .map(outcome_from_raw)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BatchResult { items })
}

fn outcome_from_raw(raw: RawOutcome) -> Result<BatchOutcome, ApiError> {
    match (raw.ok, raw.result, raw.error) {
        (true, Some(result), None) => operation_result(result).map(BatchOutcome::Ok),
        (false, None, Some(error)) => Ok(BatchOutcome::Refused(error)),
        _ => Err(ApiError::InvalidResponse(
            "the batch outcome is malformed".into(),
        )),
    }
}

fn operation_result(value: Value) -> Result<OperationResult, ApiError> {
    if value.get("svg").is_some() {
        typed(value).map(OperationResult::Svg)
    } else {
        typed(value).map(OperationResult::Parsed)
    }
}

#[cfg(test)]
mod tests {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use serde_json::json;
    use sha2::{Digest, Sha256};

    use super::*;

    fn fake_font_options() -> Value {
        let bytes = b"not-a-real-font";
        let sha256: String = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        json!({
            "fonts": [{
                "id": "fake",
                "sha256": sha256,
                "bytes_base64": STANDARD.encode(bytes),
                "face_index": 0,
            }],
            "fallback_order": ["fake"],
        })
    }

    #[test]
    fn negotiate_returns_typed_capabilities_and_the_pinned_contract() {
        let capabilities = negotiate(None).expect("negotiate succeeds");
        assert_eq!(capabilities.kind, "capabilities");
        assert_eq!(capabilities.formula_contract, ContractIdentity::formula());
        assert!(capabilities
            .implemented_operations
            .contains(&"parse".to_owned()));
        assert_eq!(capabilities.limits.json_depth, 32);
        assert_eq!(capabilities.limits.batch_items, 1024);
    }

    #[test]
    fn parse_returns_the_formula_model_and_contract() {
        let parsed =
            parse("<math><mi>x</mi></math>", Format::Mathml, None).expect("parse succeeds");
        assert_eq!(parsed.model["class"], json!("Math::Formula"));
        assert_eq!(parsed.formula_contract, ContractIdentity::formula());
    }

    #[test]
    fn parse_latex_converts_through_the_facade() {
        let parsed = parse("x + 1", Format::Latex, None).expect("LaTeX parse succeeds");
        assert_eq!(parsed.model["class"], json!("Math::Formula"));
    }

    #[test]
    fn format_typst_names_typst_and_reaches_the_converter() {
        assert_eq!(Format::Typst.as_str(), "typst");
        match parse("x^2", Format::Typst, None) {
            Ok(parsed) => assert_eq!(parsed.model["class"], json!("Math::Formula")),
            Err(ApiError::Refused(failure)) => {
                // Pending: the pinned plurimath revision predates the Typst
                // reader (plurimath-rs#112); the boundary accepted the format
                // and the converter refused the notation.
                assert_eq!(failure.code, ErrorCode::InvalidSource);
                assert_eq!(failure.path, "/source");
            }
            Err(other) => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn parse_refuses_an_invalid_source_with_the_typed_error() {
        let error = parse("<math><mi>x</mi>", Format::Mathml, None).expect_err("invalid MathML");
        match error {
            ApiError::Refused(failure) => {
                assert_eq!(failure.code, ErrorCode::InvalidSource);
                assert_eq!(failure.path, "/source");
                assert_eq!(failure.stage, Stage::Contract);
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn render_without_fonts_refuses_missing_font() {
        let contract = ContractIdentity::formula();
        let error = render(&json!({}), &contract, Output::Svg, None).expect_err("no fonts");
        assert!(matches!(
            error,
            ApiError::Refused(Failure {
                code: ErrorCode::MissingFont,
                ..
            })
        ));
    }

    #[test]
    fn render_png_refuses_unsupported_output() {
        let contract = ContractIdentity::formula();
        let output = render(&json!({}), &contract, Output::Png, None).expect_err("PNG refused");
        assert!(matches!(
            output,
            ApiError::Refused(Failure {
                code: ErrorCode::UnsupportedOutput,
                ..
            })
        ));
    }

    #[test]
    fn render_with_a_foreign_contract_refuses_unsupported_contract() {
        let foreign = ContractIdentity {
            origin: "example".into(),
            revision: "0".repeat(40),
            schema_path: "formula.json".into(),
            sha256: "0".repeat(64),
        };
        let options = fake_font_options();
        let error = render(&json!({}), &foreign, Output::Svg, Some(&options))
            .expect_err("foreign contract");
        assert!(matches!(
            error,
            ApiError::Refused(Failure {
                code: ErrorCode::UnsupportedContract,
                ..
            })
        ));
    }

    #[test]
    fn batch_returns_typed_outcomes_in_order() {
        let items = [
            BatchItem::parse(Format::Mathml, "<math><mi>x</mi></math>"),
            BatchItem::parse(Format::Mathml, "<math><mi>x</mi>"),
            BatchItem::render(json!({}), ContractIdentity::formula(), Output::Png),
        ];
        let result = batch(&items, None).expect("batch succeeds");
        assert_eq!(result.items.len(), 3);
        assert!(matches!(
            result.items[0],
            BatchOutcome::Ok(OperationResult::Parsed(_))
        ));
        assert!(matches!(
            result.items[1],
            BatchOutcome::Refused(Failure {
                code: ErrorCode::InvalidSource,
                ..
            })
        ));
        assert!(matches!(
            result.items[2],
            BatchOutcome::Refused(Failure {
                code: ErrorCode::UnsupportedOutput,
                ..
            })
        ));
    }

    #[test]
    fn failures_display_code_path_stage_and_message() {
        let failure = Failure {
            code: ErrorCode::MissingFont,
            message: "request refused".into(),
            path: "/options/fonts".into(),
            stage: Stage::Contract,
        };
        assert_eq!(
            failure.to_string(),
            "MISSING_FONT at /options/fonts (contract): request refused"
        );
    }

    #[test]
    fn a_malformed_reply_is_an_invalid_response() {
        let error = send(json!({ "ok": true }), typed::<SvgResult>).expect_err("no result");
        assert!(matches!(error, ApiError::InvalidResponse(_)));
        let error = send(
            json!({ "ok": false, "error": { "code": "INVENTED", "message": "x", "path": "", "stage": "contract" } }),
            typed::<SvgResult>,
        )
        .expect_err("unknown code");
        assert!(matches!(error, ApiError::InvalidResponse(_)));
    }
}
