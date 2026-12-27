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
                 [--display inline|block] [--alt-text none|mathml|latex|speech]
                 [--font-size-px <px>] [--color <#rrggbb>] [--receipt [<file.json>]]
  logifos batch <dir> -o <outdir> --font <face.ttf>... [--latex]
                 [--display inline|block] [--alt-text none|mathml|latex|speech]
                 [--font-size-px <px>] [--color <#rrggbb>] [--receipt]
  logifos --help | --version

render reads a MathML document (a LaTeX one with --latex) and writes the SVG
to -o, or to standard output without a trailing newline when -o is absent.
batch converts every regular file of <dir>, in name order, to
<outdir>/<name>.svg. --font is repeatable and its order is the fallback
order. --receipt writes the render receipt (svg_sha256, engine_version, fonts,
formula_contract) beside the SVG: to <file.json> when given, else to
<output>.receipt.json (batch: <stem>.receipt.json beside each SVG). Exit
status: 0 rendered, 3 refused by the engine (the typed code is on standard
error), 1 usage or I/O error.";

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
    }
}

fn parse(arguments: &[String]) -> Result<Command, CliError> {
    let Some(first) = arguments.first() else {
        return Err(CliError::Usage("a command is required".into()));
    };
    match first.as_str() {
        "--help" | "-h" | "help" => Ok(Command::Help),
        "--version" | "-V" => Ok(Command::Version),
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
                        if !matches!(value.as_str(), "none" | "mathml" | "latex" | "speech") {
                            return Err(CliError::Usage(format!(
                                "--alt-text must be none, mathml, latex or speech, not {value}"
                            )));
                        }
                        flags.alt_text = Some(value.clone());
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
    if let Some(alt_text) = &flags.alt_text {
        options.insert(
            "design".into(),
            json!({ "version": 1, "alt_text": alt_text }),
        );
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
    use super::{beside, font_id, parse, receipt_value, CliError, Command, ReceiptMode};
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
}
