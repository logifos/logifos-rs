//! The `logifos` command line: render and batch conversion over the engine's
//! typed facade (`logifos::api`) — the same requests, fonts, options and
//! typed refusals the runtimes speak, without writing code.

use std::collections::BTreeSet;
use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use base64::Engine as _;
use logifos::api::{self, ApiError, Failure};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

const USAGE: &str = "\
logifos — render math formulas to deterministic SVG

Usage:
  logifos render <input> [-o <output.svg>] --font <face.ttf>... [--latex]
                 [--display inline|block] [--alt-text none|mathml|latex|speech|speech-ssml]
                 [--font-size-px <px>] [--color <#rrggbb>] [--explorer]
                 [--profile mathjax] [--line-width-px <px>]
                 [--display-overflow overflow|scale|truncate|linebreak]
                 [--receipt [<file.json>]]
  logifos batch <dir> -o <outdir> --font <face.ttf>... [--latex]
                 [--display inline|block] [--alt-text none|mathml|latex|speech|speech-ssml]
                 [--font-size-px <px>] [--color <#rrggbb>] [--explorer]
                 [--profile mathjax] [--line-width-px <px>]
                 [--display-overflow overflow|scale|truncate|linebreak]
                 [--receipt]
  logifos verify <document.svg> <receipt.json>
  logifos --help | --version

render reads a MathML document (a LaTeX one with --latex) and writes the SVG
to -o, or to standard output without a trailing newline when -o is absent.
batch converts every regular file of <dir>, in file-name order, to
<outdir>/<name>.svg. --font is repeatable and its order is the fallback
order. --receipt writes the render receipt (svg_sha256, engine_version, fonts,
formula_contract) beside the SVG: to <file.json> when given, else to
<output>.receipt.json (batch: <stem>.receipt.json beside each SVG).
--explorer groups the glyphs per Formula node (data-logifos-node) for a
keyboard explorer. --profile mathjax applies the MathJax 4 design preset
(the design block's profile field); --line-width-px arms the width-aware
line breaking (design.line_breaking.width_px) and --display-overflow names
the display-overflow policy (design.display_overflow).
verify recomputes the SHA-256 of the SVG's bytes and compares it with the
receipt's svg_sha256, names the engine, faces and contract the receipt
records, and prints the identity. Exit status: 0 rendered or verified, 3
refused by the engine (the typed code is on standard error), 4 the document
does not match its receipt, 1 usage or I/O error.";

/// A command-line failure: usage errors exit 1, engine refusals exit 3 with
/// the typed failure on standard error.
#[derive(Debug)]
enum CliError {
    Usage(String),
    Io(String),
    Refused(Failure),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) | Self::Io(message) => formatter.write_str(message),
            Self::Refused(failure) => failure.fmt(formatter),
        }
    }
}

enum Command {
    Help,
    Version,
    Render { input: PathBuf, flags: Flags },
    Batch { input: PathBuf, flags: Flags },
    Verify { document: PathBuf, receipt: PathBuf },
}

/// The render options the flags name, shared by render and batch.
#[derive(Default)]
struct Flags {
    fonts: Vec<PathBuf>,
    output: Option<PathBuf>,
    latex: bool,
    display: Option<String>,
    alt_text: Option<String>,
    font_size_px: Option<f64>,
    color: Option<String>,
    explorer: bool,
    profile: Option<String>,
    line_width_px: Option<f64>,
    display_overflow: Option<String>,
    receipt: Option<ReceiptMode>,
}

/// Where a receipt goes: an explicit file, or beside each SVG.
enum ReceiptMode {
    Beside,
    Path(PathBuf),
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match run(&arguments) {
        Ok(code) => code,
        Err(CliError::Usage(message)) => {
            eprintln!("logifos: {message}");
            eprintln!();
            eprintln!("{USAGE}");
            ExitCode::from(1)
        }
        Err(CliError::Io(message)) => {
            eprintln!("logifos: {message}");
            ExitCode::from(1)
        }
        Err(CliError::Refused(failure)) => {
            eprintln!("logifos: {failure}");
            ExitCode::from(3)
        }
    }
}

fn run(arguments: &[String]) -> Result<ExitCode, CliError> {
    match parse(arguments)? {
        Command::Help => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        Command::Version => {
            println!("logifos {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        Command::Render { input, flags } => {
            render_file(&input, &flags)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Batch { input, flags } => batch(&input, &flags),
        Command::Verify { document, receipt } => verify(&document, &receipt),
    }
}

fn parse(arguments: &[String]) -> Result<Command, CliError> {
    let Some(first) = arguments.first() else {
        return Err(CliError::Usage("a command is required".into()));
    };
    match first.as_str() {
        "--help" | "-h" | "help" => Ok(Command::Help),
        "--version" | "-V" => Ok(Command::Version),
        "verify" => {
            let mut paths: Vec<PathBuf> = Vec::new();
            for argument in &arguments[1..] {
                match argument.as_str() {
                    "--help" | "-h" => return Ok(Command::Help),
                    other if other.starts_with('-') && other != "-" => {
                        return Err(CliError::Usage(format!("unknown option {other}")));
                    }
                    positional => paths.push(PathBuf::from(positional)),
                }
            }
            match paths.as_slice() {
                [document, receipt] => Ok(Command::Verify {
                    document: document.clone(),
                    receipt: receipt.clone(),
                }),
                _ => Err(CliError::Usage(
                    "verify needs <document.svg> and <receipt.json>".into(),
                )),
            }
        }
        "render" | "batch" => {
            let batch = first == "batch";
            let mut flags = Flags::default();
            let mut input: Option<PathBuf> = None;
            let mut rest = arguments[1..].iter();
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--help" | "-h" => return Ok(Command::Help),
                    "-o" | "--output" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| CliError::Usage(format!("{argument} needs a path")))?;
                        if flags.output.replace(PathBuf::from(value)).is_some() {
                            return Err(CliError::Usage("-o given twice".into()));
                        }
                    }
                    "--font" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| CliError::Usage("--font needs a file".into()))?;
                        flags.fonts.push(PathBuf::from(value));
                    }
                    "--latex" => flags.latex = true,
                    "--display" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| CliError::Usage("--display needs a value".into()))?;
                        if !matches!(value.as_str(), "inline" | "block") {
                            return Err(CliError::Usage(format!(
                                "--display must be inline or block, not {value}"
                            )));
                        }
                        flags.display = Some(value.clone());
                    }
                    "--alt-text" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| CliError::Usage("--alt-text needs a value".into()))?;
                        if !matches!(
                            value.as_str(),
                            "none" | "mathml" | "latex" | "speech" | "speech-ssml"
                        ) {
                            return Err(CliError::Usage(format!(
                                "--alt-text must be none, mathml, latex, speech or speech-ssml, not {value}"
                            )));
                        }
                        flags.alt_text = Some(value.clone());
                    }
                    "--explorer" => flags.explorer = true,
                    "--profile" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| CliError::Usage("--profile needs a value".into()))?;
                        if value != "mathjax" {
                            return Err(CliError::Usage(format!(
                                "--profile must be mathjax, not {value}"
                            )));
                        }
                        flags.profile = Some(value.clone());
                    }
                    "--font-size-px" => {
                        let value = rest.next().ok_or_else(|| {
                            CliError::Usage("--font-size-px needs a number".into())
                        })?;
                        let size: f64 = value.parse().map_err(|_| {
                            CliError::Usage(format!("--font-size-px is not a number: {value}"))
                        })?;
                        if !size.is_finite() || size <= 0.0 {
                            return Err(CliError::Usage(format!(
                                "--font-size-px must be a positive number, not {value}"
                            )));
                        }
                        flags.font_size_px = Some(size);
                    }
                    "--line-width-px" => {
                        let value = rest.next().ok_or_else(|| {
                            CliError::Usage("--line-width-px needs a number".into())
                        })?;
                        let width: f64 = value.parse().map_err(|_| {
                            CliError::Usage(format!("--line-width-px is not a number: {value}"))
                        })?;
                        if !width.is_finite() || width <= 0.0 {
                            return Err(CliError::Usage(format!(
                                "--line-width-px must be a positive number, not {value}"
                            )));
                        }
                        flags.line_width_px = Some(width);
                    }
                    "--display-overflow" => {
                        let value = rest.next().ok_or_else(|| {
                            CliError::Usage("--display-overflow needs a value".into())
                        })?;
                        if !matches!(
                            value.as_str(),
                            "overflow" | "scale" | "truncate" | "linebreak"
                        ) {
                            return Err(CliError::Usage(format!(
                                "--display-overflow must be overflow, scale, truncate or linebreak, not {value}"
                            )));
                        }
                        flags.display_overflow = Some(value.clone());
                    }
                    "--color" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| CliError::Usage("--color needs a value".into()))?;
                        let valid = value.len() == 7
                            && value.starts_with('#')
                            && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit);
                        if !valid {
                            return Err(CliError::Usage(format!(
                                "--color must be #RRGGBB, not {value}"
                            )));
                        }
                        flags.color = Some(value.clone());
                    }
                    "--receipt" => {
                        // An optional path: a following argument that is not
                        // an option names the receipt file (render only).
                        let mode = match rest.clone().next() {
                            Some(value) if !value.starts_with('-') => {
                                rest.next();
                                ReceiptMode::Path(PathBuf::from(value))
                            }
                            _ => ReceiptMode::Beside,
                        };
                        if batch && matches!(mode, ReceiptMode::Path(_)) {
                            return Err(CliError::Usage(
                                "batch writes each receipt beside its SVG; --receipt takes no path"
                                    .into(),
                            ));
                        }
                        if flags.receipt.replace(mode).is_some() {
                            return Err(CliError::Usage("--receipt given twice".into()));
                        }
                    }
                    other if other.starts_with('-') && other != "-" => {
                        return Err(CliError::Usage(format!("unknown option {other}")));
                    }
                    positional => {
                        if input.replace(PathBuf::from(positional)).is_some() {
                            return Err(CliError::Usage(format!(
                                "one input path expected, got {positional} as well"
                            )));
                        }
                    }
                }
            }
            let input = input.ok_or_else(|| CliError::Usage("an input path is required".into()))?;
            if flags.fonts.is_empty() {
                return Err(CliError::Usage("at least one --font is required".into()));
            }
            if batch {
                if flags.output.is_none() {
                    return Err(CliError::Usage("batch needs -o <outdir>".into()));
                }
                Ok(Command::Batch { input, flags })
            } else {
                if matches!(flags.receipt, Some(ReceiptMode::Beside)) && flags.output.is_none() {
                    return Err(CliError::Usage(
                        "--receipt needs a path when the SVG goes to standard output".into(),
                    ));
                }
                Ok(Command::Render { input, flags })
            }
        }
        other => Err(CliError::Usage(format!("unknown command {other}"))),
    }
}

/// The wire options: the font resources (id, SHA-256, base64), the fallback
/// order and the per-call presentation.
fn wire_options(flags: &Flags) -> Result<Value, CliError> {
    let mut resources = Vec::with_capacity(flags.fonts.len());
    let mut order = Vec::with_capacity(flags.fonts.len());
    let mut used = BTreeSet::new();
    for path in &flags.fonts {
        let bytes = fs::read(path).map_err(|error| {
            CliError::Io(format!("cannot read font {}: {error}", path.display()))
        })?;
        let id = font_id(path, &mut used);
        let digest = Sha256::digest(&bytes);
        let mut hex = String::with_capacity(64);
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        resources.push(json!({
            "id": id,
            "sha256": hex,
            "bytes_base64": base64::engine::general_purpose::STANDARD.encode(&bytes),
            "face_index": 0,
        }));
        order.push(id);
    }
    let mut options = Map::new();
    options.insert("fonts".into(), Value::Array(resources));
    options.insert("fallback_order".into(), json!(order));
    if let Some(display) = &flags.display {
        options.insert("display".into(), json!(display));
    }
    if let Some(size) = flags.font_size_px {
        options.insert("font_size_px".into(), json!(size));
    }
    if let Some(color) = &flags.color {
        options.insert("color".into(), json!(color));
    }
    if flags.alt_text.is_some()
        || flags.explorer
        || flags.profile.is_some()
        || flags.line_width_px.is_some()
        || flags.display_overflow.is_some()
    {
        let mut design = Map::new();
        design.insert("version".into(), json!(1));
        if let Some(alt_text) = &flags.alt_text {
            design.insert("alt_text".into(), json!(alt_text));
        }
        if flags.explorer {
            design.insert("explorer".into(), json!(true));
        }
        if let Some(profile) = &flags.profile {
            design.insert("profile".into(), json!(profile));
        }
        if let Some(width) = flags.line_width_px {
            design.insert("line_breaking".into(), json!({"width_px": width}));
        }
        if let Some(policy) = &flags.display_overflow {
            design.insert("display_overflow".into(), json!(policy));
        }
        options.insert("design".into(), Value::Object(design));
    }
    Ok(Value::Object(options))
}

/// The wire font id derived from the file name: ASCII letters, digits, `_`
/// and `-`, starting with a letter, at most 64 characters, unique within the
/// call.
fn font_id(path: &Path, used: &mut BTreeSet<String>) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("font");
    let mut base: String = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
                character
            } else {
                '-'
            }
        })
        .collect();
    if !base.starts_with(|character: char| character.is_ascii_alphabetic()) {
        base.insert_str(0, "font-");
    }
    base.truncate(64);
    let mut id = base.clone();
    let mut suffix = 2;
    while !used.insert(id.clone()) {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    id
}

fn render_source(source: &str, latex: bool, options: &Value) -> Result<api::SvgResult, CliError> {
    let result = if latex {
        api::render_latex(source, Some(options))
    } else {
        api::render_mathml(source, Some(options))
    };
    match result {
        Ok(svg) => Ok(svg),
        Err(ApiError::Refused(failure)) => Err(CliError::Refused(failure)),
        Err(ApiError::InvalidResponse(message)) => Err(CliError::Io(format!(
            "the engine's reply did not match the wire contract: {message}"
        ))),
    }
}

fn read_source(path: &Path) -> Result<String, CliError> {
    fs::read_to_string(path)
        .map_err(|error| CliError::Io(format!("cannot read {}: {error}", path.display())))
}

fn render_file(input: &Path, flags: &Flags) -> Result<(), CliError> {
    let source = read_source(input)?;
    let options = wire_options(flags)?;
    let result = render_source(&source, flags.latex, &options)?;
    match &flags.output {
        Some(path) => fs::write(path, result.svg.as_bytes())
            .map_err(|error| CliError::Io(format!("cannot write {}: {error}", path.display())))?,
        None => print!("{}", result.svg),
    }
    if let Some(mode) = &flags.receipt {
        let path = match mode {
            ReceiptMode::Path(path) => path.clone(),
            // parse() refuses Beside without an output path.
            ReceiptMode::Beside => beside(flags.output.as_ref().expect("-o")),
        };
        write_receipt(&path, &result.receipt)?;
    }
    Ok(())
}

/// The receipt file beside an SVG: its extension becomes `receipt.json`.
fn beside(output: &Path) -> PathBuf {
    output.with_extension("receipt.json")
}

/// The receipt as the wire spells it, with its keys in the contract's order.
fn receipt_value(receipt: &api::Receipt) -> Value {
    let fonts = receipt
        .fonts
        .iter()
        .map(|font| {
            json!({
                "id": font.id,
                "sha256": font.sha256,
                "face_index": font.face_index,
            })
        })
        .collect::<Vec<_>>();
    let contract = &receipt.formula_contract;
    json!({
        "svg_sha256": receipt.svg_sha256,
        "engine_version": receipt.engine_version,
        "fonts": fonts,
        "formula_contract": {
            "origin": contract.origin,
            "revision": contract.revision,
            "schema_path": contract.schema_path,
            "sha256": contract.sha256,
        },
    })
}

fn write_receipt(path: &Path, receipt: &api::Receipt) -> Result<(), CliError> {
    let mut text = serde_json::to_string_pretty(&receipt_value(receipt))
        .map_err(|error| CliError::Io(format!("cannot encode the receipt: {error}")))?;
    text.push('\n');
    fs::write(path, text)
        .map_err(|error| CliError::Io(format!("cannot write {}: {error}", path.display())))
}

/// The exit status of a document that does not match its receipt.
const MISMATCH_EXIT: u8 = 4;

/// One face the receipt names.
struct ReceiptFont {
    id: String,
    sha256: String,
    face_index: u64,
}

/// The receipt's identity, read from the JSON `render --receipt` wrote: the
/// document digest, the engine version, the faces drawn on and the contract.
struct ReceiptIdentity {
    svg_sha256: String,
    engine_version: String,
    fonts: Vec<ReceiptFont>,
    origin: String,
    revision: String,
    schema_path: String,
    contract_sha256: String,
}

fn is_hex_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Reads and validates the receipt's shape: the four keys the wire's render
/// receipt defines (rs#267), every value typed, nothing else.
fn receipt_identity(value: &Value) -> Result<ReceiptIdentity, String> {
    let object = value
        .as_object()
        .ok_or("the receipt is not a JSON object")?;
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["engine_version", "fonts", "formula_contract", "svg_sha256"] {
        return Err(
            "the receipt must carry svg_sha256, engine_version, fonts and formula_contract only"
                .into(),
        );
    }
    let svg_sha256 = object["svg_sha256"]
        .as_str()
        .filter(|digest| is_hex_digest(digest))
        .ok_or("svg_sha256 must be a 64-digit hex digest")?
        .to_ascii_lowercase();
    let engine_version = object["engine_version"]
        .as_str()
        .filter(|version| !version.is_empty())
        .ok_or("engine_version must be a non-empty string")?
        .to_owned();
    let fonts = object["fonts"]
        .as_array()
        .ok_or("fonts must be an array")?
        .iter()
        .map(|font| {
            let font = font.as_object().ok_or("a font entry is not an object")?;
            let mut font_keys: Vec<&str> = font.keys().map(String::as_str).collect();
            font_keys.sort_unstable();
            if font_keys != ["face_index", "id", "sha256"] {
                return Err("a font entry carries id, sha256 and face_index only".to_owned());
            }
            let id = font["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .ok_or("a font id is not a non-empty string")?;
            let sha256 = font["sha256"]
                .as_str()
                .filter(|digest| is_hex_digest(digest))
                .ok_or("a font sha256 is not a 64-digit hex digest")?;
            let face_index = font["face_index"]
                .as_u64()
                .ok_or("a font face_index is not an unsigned integer")?;
            Ok(ReceiptFont {
                id: id.to_owned(),
                sha256: sha256.to_ascii_lowercase(),
                face_index,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let contract = object["formula_contract"]
        .as_object()
        .ok_or("formula_contract is not an object")?;
    let mut contract_keys: Vec<&str> = contract.keys().map(String::as_str).collect();
    contract_keys.sort_unstable();
    if contract_keys != ["origin", "revision", "schema_path", "sha256"] {
        return Err(
            "formula_contract must carry origin, revision, schema_path and sha256 only".into(),
        );
    }
    let field = |name: &str| -> Result<String, String> {
        contract[name]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("formula_contract.{name} must be a non-empty string"))
    };
    let identity = ReceiptIdentity {
        svg_sha256,
        engine_version,
        fonts,
        origin: field("origin")?,
        revision: field("revision")?,
        schema_path: field("schema_path")?,
        contract_sha256: field("sha256")?,
    };
    if !is_hex_digest(&identity.contract_sha256) {
        return Err("formula_contract.sha256 must be a 64-digit hex digest".into());
    }
    Ok(identity)
}

fn digest_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// `logifos verify <document.svg> <receipt.json>`: recompute the document's
/// SHA-256 and compare it with the receipt's `svg_sha256`, then name the
/// identity the receipt records. Needs no font and executes no engine code:
/// a consumer of an SVG and its receipt checks provenance with stdlib alone.
fn verify(document: &Path, receipt_path: &Path) -> Result<ExitCode, CliError> {
    let bytes = fs::read(document)
        .map_err(|error| CliError::Io(format!("cannot read {}: {error}", document.display())))?;
    let text = read_source(receipt_path)?;
    let receipt: Value = serde_json::from_str(&text)
        .map_err(|error| CliError::Io(format!("the receipt is not JSON: {error}")))?;
    let identity = receipt_identity(&receipt)
        .map_err(|detail| CliError::Io(format!("the receipt is malformed: {detail}")))?;
    let actual = digest_hex(&bytes);
    if actual != identity.svg_sha256 {
        eprintln!(
            "logifos: {} does not match its receipt: sha256 {actual}, receipt says {}",
            document.display(),
            identity.svg_sha256
        );
        return Ok(ExitCode::from(MISMATCH_EXIT));
    }
    println!("verified {}", document.display());
    println!("svg_sha256 {actual}");
    println!("engine_version {}", identity.engine_version);
    for font in &identity.fonts {
        println!("font {} {} {}", font.id, font.sha256, font.face_index);
    }
    println!(
        "formula_contract {} {} {} {}",
        identity.origin, identity.revision, identity.schema_path, identity.contract_sha256
    );
    Ok(ExitCode::SUCCESS)
}

fn batch(input_dir: &Path, flags: &Flags) -> Result<ExitCode, CliError> {
    let mut inputs: Vec<PathBuf> = fs::read_dir(input_dir)
        .map_err(|error| {
            CliError::Io(format!(
                "cannot read directory {}: {error}",
                input_dir.display()
            ))
        })?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .collect();
    inputs.sort();
    if inputs.is_empty() {
        return Err(CliError::Io(format!(
            "no files to convert in {}",
            input_dir.display()
        )));
    }
    let output_dir = flags
        .output
        .as_ref()
        .ok_or_else(|| CliError::Usage("batch needs -o <outdir>".into()))?;
    let mut outputs = Vec::with_capacity(inputs.len());
    let mut names = BTreeSet::new();
    for input in &inputs {
        let name = input
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("formula");
        let output_name = format!("{name}.svg");
        if !names.insert(output_name.clone()) {
            return Err(CliError::Usage(format!(
                "two inputs would write {output_name}; rename one"
            )));
        }
        outputs.push(output_dir.join(output_name));
    }
    let options = wire_options(flags)?;
    fs::create_dir_all(output_dir).map_err(|error| {
        CliError::Io(format!("cannot create {}: {error}", output_dir.display()))
    })?;
    let mut refused = 0;
    for (input, output) in inputs.iter().zip(&outputs) {
        let source = read_source(input)?;
        match render_source(&source, flags.latex, &options) {
            Ok(result) => {
                fs::write(output, result.svg.as_bytes()).map_err(|error| {
                    CliError::Io(format!("cannot write {}: {error}", output.display()))
                })?;
                if flags.receipt.is_some() {
                    // parse() allows batch only the beside mode.
                    write_receipt(&beside(output), &result.receipt)?;
                }
            }
            Err(CliError::Refused(failure)) => {
                eprintln!("logifos: {}: {failure}", input.display());
                refused += 1;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(if refused > 0 {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
mod tests {
    use super::{
        beside, font_id, parse, receipt_identity, receipt_value, CliError, Command, ReceiptMode,
    };
    use serde_json::json;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn receipt_takes_an_optional_path_on_render_only() {
        let Command::Render { flags, .. } = parse(&args(&[
            "render",
            "f.mathml",
            "-o",
            "f.svg",
            "--font",
            "f.ttf",
            "--receipt",
            "f.json",
        ]))
        .expect("render parses") else {
            panic!("expected render");
        };
        assert!(
            matches!(flags.receipt, Some(ReceiptMode::Path(ref path)) if path == Path::new("f.json"))
        );

        let Command::Render { flags, .. } = parse(&args(&[
            "render",
            "f.mathml",
            "-o",
            "f.svg",
            "--font",
            "f.ttf",
            "--receipt",
        ]))
        .expect("render parses") else {
            panic!("expected render");
        };
        assert!(matches!(flags.receipt, Some(ReceiptMode::Beside)));

        let Command::Batch { flags, .. } = parse(&args(&[
            "batch",
            "dir",
            "-o",
            "out",
            "--font",
            "f.ttf",
            "--receipt",
        ]))
        .expect("batch parses") else {
            panic!("expected batch");
        };
        assert!(matches!(flags.receipt, Some(ReceiptMode::Beside)));
    }

    #[test]
    fn receipt_refuses_a_path_on_batch_and_a_bare_flag_on_stdout() {
        for values in [
            &["render", "f.mathml", "--font", "f.ttf", "--receipt"][..],
            &[
                "batch",
                "dir",
                "-o",
                "out",
                "--font",
                "f.ttf",
                "--receipt",
                "r.json",
            ][..],
            &[
                "render",
                "f.mathml",
                "-o",
                "f.svg",
                "--font",
                "f.ttf",
                "--receipt",
                "a.json",
                "--receipt",
            ][..],
        ] {
            assert!(
                matches!(parse(&args(values)), Err(CliError::Usage(_))),
                "{values:?} must be a usage error"
            );
        }
    }

    #[test]
    fn the_receipt_file_sits_beside_the_svg() {
        assert_eq!(
            beside(Path::new("out/formula.svg")),
            PathBuf::from("out/formula.receipt.json")
        );
        assert_eq!(
            beside(Path::new("formula")),
            PathBuf::from("formula.receipt.json")
        );
        assert_eq!(
            beside(Path::new("a.b.svg")),
            PathBuf::from("a.b.receipt.json")
        );
    }

    #[test]
    fn the_receipt_json_is_the_wire_shape() {
        let receipt = logifos::api::Receipt {
            svg_sha256: "ab".repeat(32),
            engine_version: "0.1.2".into(),
            fonts: vec![logifos::api::ReceiptFont {
                id: "stix".into(),
                sha256: "cd".repeat(32),
                face_index: 0,
            }],
            formula_contract: logifos::api::ContractIdentity::formula(),
        };
        let value = receipt_value(&receipt);

        assert_eq!(value.as_object().map(|object| object.len()), Some(4));
        assert_eq!(value["svg_sha256"], "ab".repeat(32));
        assert_eq!(value["engine_version"], "0.1.2");
        assert_eq!(value["fonts"][0]["id"], "stix");
        assert_eq!(value["fonts"][0]["sha256"], "cd".repeat(32));
        assert_eq!(value["fonts"][0]["face_index"], 0);
        assert_eq!(
            value["formula_contract"]["sha256"],
            logifos::api::ContractIdentity::formula().sha256
        );
    }

    #[test]
    fn help_and_version_are_commands() {
        assert!(matches!(parse(&args(&["--help"])), Ok(Command::Help)));
        assert!(matches!(parse(&args(&["-h"])), Ok(Command::Help)));
        assert!(matches!(parse(&args(&["--version"])), Ok(Command::Version)));
        assert!(matches!(parse(&args(&[])), Err(CliError::Usage(_))));
        assert!(matches!(parse(&args(&["draw"])), Err(CliError::Usage(_))));
    }

    #[test]
    fn render_parses_every_flag() {
        let Command::Render { input, flags } = parse(&args(&[
            "render",
            "formula.mathml",
            "-o",
            "formula.svg",
            "--font",
            "STIXTwoMath-Regular.ttf",
            "--font",
            "fallback.otf",
            "--latex",
            "--display",
            "block",
            "--alt-text",
            "speech",
            "--font-size-px",
            "24",
            "--color",
            "#000000",
        ]))
        .expect("render parses") else {
            panic!("expected render");
        };
        assert_eq!(input, PathBuf::from("formula.mathml"));
        assert_eq!(flags.output, Some(PathBuf::from("formula.svg")));
        assert_eq!(
            flags.fonts,
            vec![
                PathBuf::from("STIXTwoMath-Regular.ttf"),
                PathBuf::from("fallback.otf")
            ]
        );
        assert!(flags.latex);
        assert_eq!(flags.display.as_deref(), Some("block"));
        assert_eq!(flags.alt_text.as_deref(), Some("speech"));
        assert_eq!(flags.font_size_px, Some(24.0));
        assert_eq!(flags.color.as_deref(), Some("#000000"));
    }

    #[test]
    fn bad_arguments_are_usage_errors() {
        for values in [
            &["render", "f.mathml"][..],
            &["render", "--font", "f.ttf"][..],
            &["render", "f.mathml", "--font"][..],
            &["render", "f.mathml", "--font", "f.ttf", "--display", "wide"][..],
            &[
                "render",
                "f.mathml",
                "--font",
                "f.ttf",
                "--alt-text",
                "ssml",
            ][..],
            &["render", "f.mathml", "--font", "f.ttf", "--color", "red"][..],
            &[
                "render",
                "f.mathml",
                "--font",
                "f.ttf",
                "--font-size-px",
                "0",
            ][..],
            &[
                "render",
                "f.mathml",
                "--font",
                "f.ttf",
                "--font-size-px",
                "big",
            ][..],
            &["render", "f.mathml", "g.mathml", "--font", "f.ttf"][..],
            &["render", "f.mathml", "--font", "f.ttf", "--unknown"][..],
            &["batch", "dir", "--font", "f.ttf"][..],
        ] {
            assert!(
                matches!(parse(&args(values)), Err(CliError::Usage(_))),
                "{values:?} must be a usage error"
            );
        }
    }

    #[test]
    fn batch_needs_an_output_directory() {
        let Command::Batch { input, flags } = parse(&args(&[
            "batch", "inputs", "-o", "out", "--font", "face.ttf",
        ]))
        .expect("batch parses") else {
            panic!("expected batch");
        };
        assert_eq!(input, PathBuf::from("inputs"));
        assert_eq!(flags.output, Some(PathBuf::from("out")));
    }

    #[test]
    fn font_ids_follow_the_wire_pattern() {
        let mut used = BTreeSet::new();
        assert_eq!(
            font_id(Path::new("STIXTwoMath-Regular.ttf"), &mut used),
            "STIXTwoMath-Regular"
        );
        assert_eq!(
            font_id(Path::new("STIXTwoMath-Regular.otf"), &mut used),
            "STIXTwoMath-Regular-2"
        );
        assert_eq!(font_id(Path::new("1face.ttf"), &mut used), "font-1face");
        assert_eq!(font_id(Path::new("my face.ttf"), &mut used), "my-face");
        let long = format!("{}.ttf", "a".repeat(100));
        assert_eq!(font_id(Path::new(&long), &mut used).len(), 64);
        assert_eq!(font_id(Path::new(".hidden.ttf"), &mut used), "font--hidden");
    }

    #[test]
    fn verify_takes_a_document_and_a_receipt_only() {
        let Command::Verify { document, receipt } =
            parse(&args(&["verify", "f.svg", "f.receipt.json"])).expect("verify parses")
        else {
            panic!("expected verify");
        };
        assert_eq!(document, PathBuf::from("f.svg"));
        assert_eq!(receipt, PathBuf::from("f.receipt.json"));
        assert!(parse(&args(&["verify", "f.svg"])).is_err());
        assert!(parse(&args(&["verify", "f.svg", "f.json", "extra"])).is_err());
        assert!(parse(&args(&["verify", "f.svg", "f.json", "--explorer"])).is_err());
    }

    #[test]
    fn explorer_and_ssml_alt_text_parse_into_the_design_flags() {
        let Command::Render { flags, .. } = parse(&args(&[
            "render",
            "f.mathml",
            "--font",
            "f.ttf",
            "--alt-text",
            "speech-ssml",
            "--explorer",
        ]))
        .expect("render parses") else {
            panic!("expected render");
        };
        assert!(flags.explorer);
        assert_eq!(flags.alt_text.as_deref(), Some("speech-ssml"));
        assert!(parse(&args(&[
            "render",
            "f.mathml",
            "--font",
            "f.ttf",
            "--alt-text",
            "ssml",
        ]))
        .is_err());
    }

    #[test]
    fn profile_flag_takes_mathjax_only() {
        let Command::Render { flags, .. } = parse(&args(&[
            "render",
            "f.mathml",
            "--font",
            "f.ttf",
            "--profile",
            "mathjax",
        ]))
        .expect("render parses") else {
            panic!("expected render");
        };
        assert_eq!(flags.profile.as_deref(), Some("mathjax"));
        assert!(parse(&args(&[
            "render",
            "f.mathml",
            "--font",
            "f.ttf",
            "--profile",
            "tex",
        ]))
        .is_err());
    }

    #[test]
    fn receipt_identity_reads_the_wire_shape_and_refuses_others() {
        let digest = "ab".repeat(32);
        let good = json!({
            "svg_sha256": digest,
            "engine_version": "0.1.2",
            "fonts": [{"id": "stix", "sha256": digest, "face_index": 0}],
            "formula_contract": {
                "origin": "https://example.test/formula",
                "revision": "0".repeat(40),
                "schema_path": "model.rs",
                "sha256": digest,
            },
        });
        let identity = receipt_identity(&good).expect("the wire receipt reads");
        assert_eq!(identity.svg_sha256, digest);
        assert_eq!(identity.engine_version, "0.1.2");
        assert_eq!(identity.fonts.len(), 1);
        assert_eq!(identity.fonts[0].id, "stix");
        assert_eq!(identity.contract_sha256, digest);

        let mut upper = good.clone();
        upper["svg_sha256"] = json!(digest.to_ascii_uppercase());
        assert_eq!(
            receipt_identity(&upper).expect("hex case folds").svg_sha256,
            digest
        );

        let mut missing = good.clone();
        missing["formula_contract"]
            .as_object_mut()
            .unwrap()
            .remove("sha256");
        assert!(receipt_identity(&missing).is_err());
        let mut short = good.clone();
        short["svg_sha256"] = json!("ab");
        assert!(receipt_identity(&short).is_err());
        let mut extra = good.clone();
        extra["extra"] = json!(1);
        assert!(receipt_identity(&extra).is_err());
        let mut font = good.clone();
        font["fonts"][0]["face_index"] = json!("0");
        assert!(receipt_identity(&font).is_err());
        assert!(receipt_identity(&json!([])).is_err());
    }
}
