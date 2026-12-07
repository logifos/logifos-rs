//! The `formula_wire` and `conversion_refused` input kinds (#94): a case
//! file carries what plurimath's conversion produced for a source, the
//! Formula wire model with the contract it was converted against, or the
//! converter's refusal; the grader enters the pipeline at layout, or
//! records the refusal as the conversion's.

#[allow(dead_code)]
#[path = "../../logifos-layout/tests/support/mod.rs"]
mod font_support;

use logifos_corpus::{grade, grade_with_captures, Capture};
use logifos_layout::font::{FontProvider, FontResource};
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf, process::Command};

/// A one-kind corpus whose cases are conversion documents.
struct Corpus {
    root: PathBuf,
    manifest: Value,
}

impl Corpus {
    fn new(inputs: &[(&str, &[u8])]) -> Self {
        Self::of_kind("formula_wire", inputs)
    }

    fn of_kind(kind: &str, inputs: &[(&str, &[u8])]) -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "logifos-formula-wire-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        let cases: Vec<_> = inputs
            .iter()
            .map(|(id, bytes)| {
                let path = format!("{id}.json");
                std::fs::write(root.join(&path), bytes).unwrap();
                json!({"id":id,"path":path,"input_kind":kind,
                       "sha256":format!("{:x}",Sha256::digest(bytes)),"font_sha256":null})
            })
            .collect();
        let corpus = Self {
            root,
            manifest: json!({"format_version":1,"cases":cases}),
        };
        corpus.save();
        corpus
    }

    fn save(&self) {
        std::fs::write(self.path(), self.manifest.to_string()).unwrap();
    }

    fn path(&self) -> PathBuf {
        self.root.join("manifest.json")
    }
}

impl Drop for Corpus {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn pinned_contract() -> Value {
    json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    })
}

fn document(formula: Value, contract: Value) -> Vec<u8> {
    json!({"formula": formula, "formula_contract": contract})
        .to_string()
        .into_bytes()
}

fn symbol(text: &str) -> Value {
    json!({"class": "Math::Symbols::Symbol", "fields": {"value": text}})
}

fn fonts() -> (Vec<u8>, FontProvider) {
    let bytes = font_support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1)], 250, false).finish();
    let hash = font_support::digest(&bytes);
    let provider = FontProvider::new(
        &[FontResource {
            id: "test",
            sha256: &hash,
            bytes: &bytes,
            face_index: 0,
        }],
        &["test"],
    )
    .unwrap();
    (bytes, provider)
}

#[test]
fn a_pinned_wire_model_lays_out_and_emits_without_the_syntax_stages() {
    let corpus = Corpus::new(&[("x", &document(symbol("x"), pinned_contract()))]);
    let (_font_bytes, mut provider) = fonts();
    let mut captures: BTreeMap<String, Capture> = BTreeMap::new();
    let report = grade_with_captures(&corpus.path(), Some(&mut provider), &mut captures).unwrap();
    assert_eq!(report["counts"], json!({"pass":1,"refusal":0,"failure":0}));
    assert_eq!(
        report["stage_counts"],
        json!({"wire:pass:complete":1,"layout:pass:complete":1,"emit:pass:complete":1})
    );
    let svg = &captures["x"].svg;
    assert!(svg.starts_with("<svg") && svg.contains("<path"), "{svg}");
    assert!(captures["x"].metrics.0 > 0.0);
}

#[test]
fn wire_refusals_name_the_document_the_contract_and_the_model() {
    let mut foreign = pinned_contract();
    foreign["origin"] = json!("https://example.invalid/formula");
    let mut shapeless = pinned_contract();
    shapeless.as_object_mut().unwrap().remove("sha256");
    let mut extra = pinned_contract();
    extra["extra"] = json!("1");
    let corpus = Corpus::new(&[
        ("no-font", &document(symbol("x"), pinned_contract())),
        ("foreign", &document(symbol("x"), foreign)),
        ("shapeless", &document(symbol("x"), shapeless)),
        ("extra-field", &document(symbol("x"), extra)),
        (
            "class",
            &document(json!({"class":"Math::Nope","fields":{}}), pinned_contract()),
        ),
        (
            "field",
            &document(
                json!({"class":"Math::Symbols::Symbol","fields":{"nope":1}}),
                pinned_contract(),
            ),
        ),
        (
            "value",
            &document(
                json!({"class":"Math::Symbols::Symbol","fields":{"value":7}}),
                pinned_contract(),
            ),
        ),
        ("malformed", b"{not json"),
        (
            "bare-model",
            br#"{"class":"Math::Symbols::Symbol","fields":{"value":"x"}}"#,
        ),
    ]);
    let report = grade(&corpus.path(), None).unwrap();
    assert_eq!(report["total"], 9);
    assert_eq!(report["counts"], json!({"pass":0,"refusal":9,"failure":0}));
    assert_eq!(
        report["categories"],
        json!({
            // the document and the contract passed; only the font is missing
            "refusal:layout:font_not_configured": 1,
            "refusal:wire:unsupported_contract": 1,
            // a missing field and an extra one are both malformed identities
            "refusal:wire:invalid_contract": 2,
            "refusal:wire:unsupported_class": 1,
            "refusal:wire:unsupported_field": 1,
            "refusal:wire:invalid_value": 1,
            "refusal:wire:invalid_document": 2,
        })
    );
    let cli = Command::new(env!("CARGO_BIN_EXE_logifos-corpus"))
        .arg(corpus.path())
        .output()
        .unwrap();
    // Typed refusals are observations, not harness failures: only a failure
    // changes the CLI's exit status.
    assert_eq!(cli.status.code(), Some(0));
    assert_eq!(logifos_json::decode(&cli.stdout).unwrap(), report);
}

#[test]
fn a_wire_refusal_names_the_class_and_the_position_inside_it() {
    let corpus = Corpus::new(&[
        (
            "field",
            &document(
                json!({"class":"Math::Symbols::Symbol","fields":{"value":"x","nope":1}}),
                pinned_contract(),
            ),
        ),
        (
            "nested",
            &document(
                json!({"class":"Math::Formula","fields":{"value":[
                    {"class":"Math::Symbols::Symbol","fields":{"value":"x","nope":1}}]}}),
                pinned_contract(),
            ),
        ),
        (
            "root",
            &document(json!({"class":"Math::Nope","fields":{}}), pinned_contract()),
        ),
    ]);
    let report = grade(&corpus.path(), None).unwrap();
    assert_eq!(report["counts"], json!({"pass":0,"refusal":3,"failure":0}));
    // Cases sort by id: the nearest class around the pointer, then the pointer.
    let stages: Vec<Value> = report["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case["stages"][0].clone())
        .collect();
    assert_eq!(
        stages,
        vec![
            json!({"stage":"wire","outcome":"refusal","category":"unsupported_field",
                   "detail":"Math::Symbols::Symbol /fields/nope"}),
            json!({"stage":"wire","outcome":"refusal","category":"unsupported_field",
                   "detail":"Math::Symbols::Symbol /fields/value/0/fields/nope"}),
            // an unknown class refuses at its own class key
            json!({"stage":"wire","outcome":"refusal","category":"unsupported_class",
                   "detail":"Math::Nope /class"}),
        ]
    );
}

#[test]
fn a_conversion_refusal_is_recorded_as_the_conversion_sides() {
    let refused = |error: Value| json!({"refused": error}).to_string().into_bytes();
    let corpus = Corpus::of_kind(
        "conversion_refused",
        &[
            (
                "syntax",
                &refused(json!({"code":"syntax_error","message":"unexpected }"})),
            ),
            (
                "spelled",
                &refused(json!({"code":"not a category","message":"x"})),
            ),
            ("silent", &refused(json!({"code":"syntax_error"}))),
            (
                "shaped",
                &json!({"refused":{"code":"syntax_error"},"model":{}})
                    .to_string()
                    .into_bytes(),
            ),
            ("malformed", b"{not json"),
        ],
    );
    let report = grade(&corpus.path(), None).unwrap();
    assert_eq!(report["total"], 5);
    assert_eq!(report["counts"], json!({"pass":0,"refusal":5,"failure":0}));
    assert_eq!(
        report["categories"],
        json!({
            "refusal:conversion:conversion_error": 1,
            "refusal:conversion:invalid_document": 2,
            "refusal:conversion:syntax_error": 2,
        })
    );
    let stage = |id: &str| {
        &report["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["id"] == id)
            .unwrap()["stages"][0]
    };
    // The converter's message is the detail; a refusal without one carries none.
    assert_eq!(
        stage("syntax"),
        &json!({"stage":"conversion","outcome":"refusal","category":"syntax_error",
                "detail":"unexpected }"})
    );
    assert_eq!(
        stage("silent"),
        &json!({"stage":"conversion","outcome":"refusal","category":"syntax_error"})
    );
}
