//! Counts the wire gaps of the reference corpora's converted models (rs#214).
//!
//! Every fetched corpus's extracted MathML/LaTeX cases convert through
//! `plurimath-facade` and every `{class, fields}` node of the converted model
//! is decoded on its own, so a refusal is never hidden behind the first one
//! on its path. One line per gap goes to stdout, the gap reaching the most
//! cases first: the class of the node refused, the refusal, the JSON pointer
//! it names inside that node (array indices shown as `[]`), the nodes
//! refused, the cases holding them and the first of those cases. A first line
//! states how many whole models decode, how many refuse and how many are the
//! converter's own refusals.
//!
//! ```sh
//! cargo run --release -p logifos-corpus --example reference_census
//! ```
use logifos_corpus::{extract, listed_corpora};
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutError, LayoutOptions};
use logifos_model::{Formula, WireError};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

/// One refusal: the class of the node refused, its code and where it points.
type Gap = (String, String, String);

/// One verified grading face loaded for the layout census.
struct GradingFace {
    id: String,
    sha256: String,
    face_index: u16,
    bytes: Vec<u8>,
}

/// The fetched grading faces pinned in `corpus/fonts.json`.
fn grading_faces(reference: &Path) -> Vec<GradingFace> {
    let root = reference.parent().unwrap_or(reference);
    let Ok(listing) = std::fs::read(root.join("fonts.json")) else {
        return Vec::new();
    };
    let Ok(document) = logifos_json::decode(&listing) else {
        return Vec::new();
    };
    let mut faces = Vec::new();
    for font in document["fonts"].as_array().into_iter().flatten() {
        let (Some(id), Some(sha256)) = (font["id"].as_str(), font["sha256"].as_str()) else {
            continue;
        };
        let Some(file) = font["path"]
            .as_str()
            .and_then(|path| Path::new(path).file_name())
        else {
            continue;
        };
        let face_index = u16::try_from(font["face_index"].as_u64().unwrap_or(0)).unwrap_or(0);
        let Ok(bytes) = std::fs::read(root.join("fonts").join(id).join(file)) else {
            continue;
        };
        faces.push(GradingFace {
            id: id.to_owned(),
            sha256: sha256.to_owned(),
            face_index,
            bytes,
        });
    }
    faces
}

/// The first Styled wrapper the layout's `valid_for` would refuse, with its
/// set style fields and content shape.
fn invalid_style_cause(formula: &Formula) -> String {
    fn check(style: &logifos_model::PresentationStyle, content: &Formula) -> Option<String> {
        if style.valid_for(content, false, false)
            || style.valid_for(content, true, false)
            || style.valid_for(content, false, true)
        {
            return None;
        }
        let text = format!("{style:?}");
        let fields: Vec<&str> = text
            .trim_start_matches("PresentationStyle { ")
            .trim_end_matches(" }")
            .split(", ")
            .filter(|part| part.contains(": Some("))
            .filter_map(|part| part.split(':').next())
            .collect();
        let content_text = format!("{content:?}");
        let kind = content_text
            .split(['(', ' ', '{'])
            .next()
            .unwrap_or("?")
            .to_owned();
        Some(format!("style=[{}] content={kind}", fields.join("+")))
    }
    fn walk(value: &Formula, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        if let Formula::Styled { style, content } = value {
            if let Some(cause) = check(style, content) {
                *out = Some(cause);
                return;
            }
        }
        match value {
            Formula::Sequence(items)
            | Formula::Style(items)
            | Formula::ErrorGroup(items)
            | Formula::Padded(items)
            | Formula::Phantom(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            Formula::PaddedBox { content, .. } => {
                for item in content {
                    walk(item, out);
                }
            }
            Formula::Styled { content, .. } => walk(content, out),
            Formula::Fraction(a, b)
            | Formula::FractionNoBar(a, b)
            | Formula::Bevelled(a, b)
            | Formula::Superscript(a, b)
            | Formula::Subscript(a, b)
            | Formula::Root(a, b)
            | Formula::Under(a, b)
            | Formula::Over(a, b) => {
                walk(a, out);
                walk(b, out);
            }
            Formula::SubSup(a, b, c) | Formula::UnderOver(a, b, c) => {
                walk(a, out);
                walk(b, out);
                walk(c, out);
            }
            Formula::Sqrt(a) => walk(a, out),
            Formula::MultiScripts {
                base,
                postscripts,
                prescripts,
            } => {
                walk(base, out);
                for pair in postscripts.iter().chain(prescripts.iter().flatten()) {
                    if let Some(sub) = &pair.subscript {
                        walk(sub, out);
                    }
                    if let Some(sup) = &pair.superscript {
                        walk(sup, out);
                    }
                }
            }
            Formula::Menclose { content, .. } => walk(content, out),
            Formula::LineBreak {
                content: Some(content),
                ..
            } => walk(content, out),
            Formula::MathChoice {
                display,
                text,
                script,
                script_script,
            } => {
                walk(display, out);
                walk(text, out);
                walk(script, out);
                walk(script_script, out);
            }
            Formula::Table(rows, _) => {
                for row in rows {
                    for cell in row {
                        walk(cell, out);
                    }
                }
            }
            Formula::Stack(_, rows) => walk_rows(rows, out),
            Formula::LongDivision(division) => {
                for child in &division.children {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }
    fn walk_rows(rows: &[logifos_model::StackRow], out: &mut Option<String>) {
        for row in rows {
            match row {
                logifos_model::StackRow::Cells { cells, .. } => {
                    for cell in cells {
                        walk(cell, out);
                    }
                }
                logifos_model::StackRow::Group { rows, .. } => walk_rows(rows, out),
                logifos_model::StackRow::Carries { cells, .. } => {
                    for cell in cells {
                        if let Some(content) = &cell.content {
                            walk(content, out);
                        }
                    }
                }
                logifos_model::StackRow::Line { .. } => {}
            }
        }
    }
    let mut out = None;
    walk(formula, &mut out);
    out.unwrap_or_else(|| "no_styled".to_owned())
}

/// Whether a not-laid-out construct is a colored rule (the style carries a
/// color over a fraction, radical or bevelled fraction) or an enclosure
/// notation the layout does not draw yet.
fn not_laid_out_cause(formula: &Formula) -> String {
    let text = format!("{formula:?}");
    if text.contains("math_color: Some") {
        "colored_rule".to_owned()
    } else if text.contains("Menclose") {
        "menclose".to_owned()
    } else {
        "other".to_owned()
    }
}

/// A layout refusal's code with its variant detail.
fn layout_refusal(error: &LayoutError) -> String {
    match error {
        LayoutError::UnsupportedOperator(operator) => {
            format!("NOT_IMPLEMENTED:unsupported_operator:{operator}")
        }
        LayoutError::NotLaidOutYet => "NOT_IMPLEMENTED:not_laid_out_yet".to_owned(),
        LayoutError::InvalidOptions => "INVALID_REQUEST:invalid_options".to_owned(),
        LayoutError::InvalidMathConstants => "MISSING_METRICS".to_owned(),
        LayoutError::ResourceLimit => "RESOURCE_LIMIT".to_owned(),
        LayoutError::Font(error) => match error.missing_char {
            Some(character) => format!("FONT:{}:U+{:04X}", error.code(), character as u32),
            None => format!("FONT:{}", error.code()),
        },
        LayoutError::Geometry(error) => format!("INVALID_GEOMETRY:{error:?}"),
    }
}

fn main() {
    let reference = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/reference"));
    let listed = listed_corpora(&reference).expect("sources.json");
    let faces = grading_faces(&reference);
    let mut providers: Vec<(String, FontProvider)> = Vec::new();
    for face in &faces {
        let resource = FontResource {
            id: &face.id,
            sha256: &face.sha256,
            bytes: &face.bytes,
            face_index: face.face_index,
        };
        match FontProvider::new(std::slice::from_ref(&resource), &[face.id.as_str()]) {
            Ok(provider) => providers.push((face.id.clone(), provider)),
            Err(error) => eprintln!("skip grading font {}: {error}", face.id),
        }
    }
    let mut layout_outcomes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let (mut whole, mut refused, mut conversion_refusals, mut skipped) =
        (0usize, 0usize, 0usize, 0usize);
    let mut cases = 0usize;
    let mut nodes: BTreeMap<Gap, usize> = BTreeMap::new();
    let mut documents: BTreeMap<Gap, BTreeSet<String>> = BTreeMap::new();
    let mut first_refusals: BTreeMap<Gap, BTreeSet<String>> = BTreeMap::new();
    for (id, revision) in &listed {
        let dir = reference.join(id);
        let fetched = std::fs::read_to_string(dir.join(".fetched")).unwrap_or_default();
        if fetched.trim() != revision {
            eprintln!("skip {id}: corpus is not fetched at {revision}");
            continue;
        }
        let extracted = match extract(id, &dir) {
            Ok(cases) => cases,
            Err(error) => {
                eprintln!("skip {id}: {error}");
                continue;
            }
        };
        for case in extracted {
            if case.kind != "mathml" && case.kind != "latex" {
                skipped += 1;
                continue;
            }
            let Ok(bytes) = std::fs::read(dir.join(&case.path)) else {
                skipped += 1;
                continue;
            };
            let Ok(text) = std::str::from_utf8(&bytes) else {
                skipped += 1;
                continue;
            };
            cases += 1;
            let model = match plurimath_facade::parse(text, case.kind) {
                Ok(model) => model,
                Err(_) => {
                    conversion_refusals += 1;
                    continue;
                }
            };
            let name = format!("{id}/{}", case.id);
            match Formula::from_wire(model.as_object().expect("a model is an object")) {
                Ok(formula) => {
                    whole += 1;
                    for (font_id, provider) in providers.iter_mut() {
                        let outcome = match layout(
                            &formula,
                            provider,
                            LayoutOptions {
                                font_size_px: 18.0,
                                script_level: 0,
                                display: false,
                            },
                        ) {
                            Ok(_) => "ok".to_owned(),
                            Err(LayoutError::InvalidOptions) => {
                                format!("INVALID_REQUEST:{}", invalid_style_cause(&formula))
                            }
                            Err(LayoutError::NotLaidOutYet) => {
                                format!("NOT_IMPLEMENTED:{}", not_laid_out_cause(&formula))
                            }
                            Err(error) => layout_refusal(&error),
                        };
                        layout_outcomes
                            .entry(outcome)
                            .or_default()
                            .insert(format!("{font_id}/{name}"));
                    }
                }
                Err(error) => {
                    refused += 1;
                    let gap: Gap = (class_at(&model, &error.path), refusal(&error), at(&error));
                    first_refusals.entry(gap).or_default().insert(name.clone());
                }
            }
            let mut holding = BTreeSet::new();
            visit(&model, &mut |node| {
                let class = node["class"].as_str().unwrap_or_default().to_owned();
                if let Err(error) =
                    Formula::from_wire(node.as_object().expect("a node is an object"))
                {
                    let gap: Gap = (class, refusal(&error), at(&error));
                    *nodes.entry(gap.clone()).or_default() += 1;
                    holding.insert(gap);
                }
            });
            for gap in holding {
                documents.entry(gap).or_default().insert(name.clone());
            }
        }
    }
    println!(
        "of {cases} cases, {whole} models decode whole, {refused} refuse, {conversion_refusals} are conversion refusals ({skipped} non-source cases skipped)"
    );
    println!(
        "{:<40} {:<20} {:<52} {:>6} {:>5}  example",
        "class", "refusal", "at", "nodes", "cases"
    );
    let mut gaps: Vec<(Gap, usize, usize, String)> = nodes
        .into_iter()
        .map(|(gap, count)| {
            let reached = documents.get(&gap).map_or(0, BTreeSet::len);
            let example = documents
                .get(&gap)
                .and_then(|names| names.iter().next())
                .cloned()
                .unwrap_or_default();
            (gap, count, reached, example)
        })
        .collect();
    gaps.sort_by(|a, b| (b.2, b.1, &a.0).cmp(&(a.2, a.1, &b.0)));
    for ((class, refusal, at), count, reached, example) in gaps {
        println!("{class:<40} {refusal:<20} {at:<52} {count:>6} {reached:>5}  {example}");
    }
    println!();
    println!("first refusals of whole models (the class at the refused pointer):");
    println!(
        "{:<40} {:<20} {:<52} {:>5}  example",
        "class", "refusal", "at", "cases"
    );
    let mut ranked: Vec<(Gap, usize, String)> = first_refusals
        .into_iter()
        .map(|(gap, names)| {
            let reached = names.len();
            let example = names.into_iter().next().unwrap_or_default();
            (gap, reached, example)
        })
        .collect();
    ranked.sort_by(|a, b| (b.1, &a.0).cmp(&(a.1, &b.0)));
    for ((class, refusal, at), reached, example) in ranked {
        println!("{class:<40} {refusal:<20} {at:<52} {reached:>5}  {example}");
    }
    if !layout_outcomes.is_empty() {
        println!();
        println!("layout outcomes of the decoded models (per grading font):");
        println!("{:<64} {:>6}  example", "outcome", "cases");
        let mut rows: Vec<(String, usize, String)> = layout_outcomes
            .into_iter()
            .map(|(outcome, names)| {
                let count = names.len();
                let example = names.into_iter().next().unwrap_or_default();
                (outcome, count, example)
            })
            .collect();
        rows.sort_by(|a, b| (b.1, &a.0).cmp(&(a.1, &b.0)));
        for (outcome, count, example) in rows {
            println!("{outcome:<64} {count:>6}  {example}");
        }
    }
}

/// The class of the nearest `{class, fields}` node around a JSON pointer.
fn class_at(model: &Value, path: &str) -> String {
    let mut node = model;
    let mut class = node["class"].as_str().unwrap_or_default().to_owned();
    for segment in path.split('/').skip(1) {
        let key = segment.replace("~1", "/").replace("~0", "~");
        node = match (key.parse::<usize>(), node.as_array()) {
            (Ok(index), Some(items)) => items.get(index).unwrap_or(&Value::Null),
            _ => node.get(key.as_str()).unwrap_or(&Value::Null),
        };
        if let Some(name) = node["class"].as_str() {
            class = name.to_owned();
        }
    }
    class
}

fn refusal(error: &WireError) -> String {
    format!("{:?}", error.code)
}

/// The pointer the refusal names, with an array index shown as `[]` so one
/// gap is one line wherever in a row it sits.
fn at(error: &WireError) -> String {
    error
        .path
        .split('/')
        .map(|segment| {
            if !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()) {
                "[]"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Every `{class, fields}` node of a model, depth first.
fn visit(value: &Value, node: &mut impl FnMut(&Value)) {
    match value {
        Value::Object(object) => {
            if object.get("class").is_some_and(Value::is_string) {
                node(value);
            }
            for child in object.values() {
                visit(child, node);
            }
        }
        Value::Array(items) => {
            for item in items {
                visit(item, node);
            }
        }
        _ => {}
    }
}
