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
use logifos_model::{Formula, WireError};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

/// One refusal: the class of the node refused, its code and where it points.
type Gap = (String, String, String);

fn main() {
    let reference = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/reference"));
    let listed = listed_corpora(&reference).expect("sources.json");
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
                Ok(_) => whole += 1,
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
