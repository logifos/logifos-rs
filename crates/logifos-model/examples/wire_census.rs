//! Counts the wire gaps of a directory of `formula_wire` documents.
//!
//! The argument is the directory `scripts/export-formula-wire.py` wrote. Every
//! `{class, fields}` node of every document's model is decoded on its own, so
//! a refusal is never hidden behind the first one on its path: a node that
//! cannot enter the tree is a gap whatever its parent carries. One line per
//! gap goes to stdout, the gap reaching the most documents first: the class
//! of the node refused, the refusal, the JSON pointer it names inside that
//! node (array indices shown as `[]`), the nodes refused, the documents
//! holding them and the first of those documents. A first line states how
//! many documents' whole models decode, and how many are the converter's
//! refusals. A class the tree holds only inside another one - a table's row
//! and cell - cannot decode on its own and appears here as well; its
//! parent's row is the real gap.
//!
//! ```sh
//! cargo run -p logifos-model --example wire_census -- corpus/reference/katex-wire
//! ```
use logifos_model::{Formula, WireError};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

/// One refusal: the class of the node refused, its code and where it points.
type Gap = (String, String, String);

fn main() {
    let directory = std::env::args_os()
        .nth(1)
        .unwrap_or_else(|| example_dir().into_os_string());
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("{}: {error}", Path::new(&directory).display()))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();

    let (mut whole, mut refused, mut unconverted) = (0usize, 0usize, 0usize);
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    let mut nodes: BTreeMap<Gap, usize> = BTreeMap::new();
    let mut documents: BTreeMap<Gap, usize> = BTreeMap::new();
    let mut first: BTreeMap<Gap, String> = BTreeMap::new();
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(document) = logifos_json::decode(&bytes) else {
            continue;
        };
        if document.get("refused").is_some() {
            unconverted += 1;
        }
        let Some(model) = document.get("formula") else {
            continue;
        };
        if Formula::from_wire(model.as_object().expect("a model is an object")).is_ok() {
            whole += 1;
        } else {
            refused += 1;
        }
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut holding = BTreeSet::new();
        visit(model, &mut |node| {
            let class = node["class"].as_str().unwrap_or_default().to_owned();
            *classes.entry(class.clone()).or_default() += 1;
            if let Err(error) = Formula::from_wire(node.as_object().expect("a node is an object")) {
                let gap: Gap = (class, refusal(&error), at(&error));
                *nodes.entry(gap.clone()).or_default() += 1;
                holding.insert(gap);
            }
        });
        for gap in holding {
            *documents.entry(gap.clone()).or_default() += 1;
            first.entry(gap).or_insert_with(|| name.clone());
        }
    }

    println!(
        "of {} documents, {whole} models decode whole, {refused} refuse, {unconverted} are conversion refusals; {} classes of node",
        whole + refused + unconverted,
        classes.len()
    );
    println!(
        "{:<40} {:<20} {:<48} {:>5} {:>4}  example",
        "class", "refusal", "at", "nodes", "docs"
    );
    let mut gaps: Vec<(Gap, usize, usize, String)> = nodes
        .into_iter()
        .map(|(gap, count)| {
            let reached = documents[&gap];
            let example = first.remove(&gap).unwrap_or_default();
            (gap, count, reached, example)
        })
        .collect();
    gaps.sort_by(|a, b| (b.2, b.1, &a.0).cmp(&(a.2, a.1, &b.0)));
    for ((class, refusal, at), nodes, documents, example) in gaps {
        println!("{class:<40} {refusal:<20} {at:<48} {nodes:>5} {documents:>4}  {example}");
    }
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

/// The derived corpus under the repository, for the argumentless run.
fn example_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/reference/katex-wire")
}
