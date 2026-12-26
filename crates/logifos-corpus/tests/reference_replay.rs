#[allow(dead_code)]
#[path = "../../logifos-layout/tests/support/mod.rs"]
mod font_support;

use logifos_corpus::{canon_report, emit_desired, replay_reference};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Reference {
    root: PathBuf,
}

impl Reference {
    fn new(sources: Value) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "logifos-reference-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        // The reference dir nests under its own parent so fonts.json and
        // corpus files stay isolated from the shared temp directory.
        let reference = root.join("reference");
        std::fs::create_dir_all(&reference).unwrap();
        std::fs::write(reference.join("sources.json"), sources.to_string()).unwrap();
        Self { root: reference }
    }

    fn corpus(&self, id: &str, revision: &str) -> PathBuf {
        let dir = self.root.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".fetched"), format!("{revision}\n")).unwrap();
        dir
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

fn sources(entries: &[(&str, &str)]) -> Value {
    json!({
        "sources": entries
            .iter()
            .map(|(id, revision)| json!({"id": id, "revision": revision}))
            .collect::<Vec<_>>(),
    })
}

#[test]
fn corpora_replay_through_the_shared_pipeline() {
    let reference = Reference::new(sources(&[
        ("jeuclid", "a1"),
        ("katex", "b2"),
        ("webkit-mathml", "c3"),
    ]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(
        jeuclid.join("contentmath.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    )
    .unwrap();
    let katex = reference.corpus("katex", "b2");
    std::fs::create_dir_all(katex.join("screenshotter")).unwrap();
    std::fs::write(
        katex.join("screenshotter/ss_data.yaml"),
        "Accents: \\vec{x}\nBlockForm:\n    tex: |\n      x^2\nSkipped:\n    other: 1\n",
    )
    .unwrap();
    let webkit = reference.corpus("webkit-mathml", "c3");
    std::fs::write(
        webkit.join("two-roots.html"),
        "<p><math><mi>a</mi></math></p><p><math><mi>b</mi></math> <math",
    )
    .unwrap();

    let report = replay_reference(reference.path()).unwrap();
    // The LaTeX rows convert through plurimath and decode at the wire:
    // \vec{x} and x^2 run the parse/transform path and stop at the font
    // gate like the MathML rows, so the totals stay five typed refusals.
    assert_eq!(report["totals"], json!({"pass":0,"refusal":5,"failure":0}));
    let by_id = |id: &str| -> Value {
        report["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == json!(id))
            .unwrap()
            .clone()
    };
    // Sorted by corpus id; each case lands in a typed refusal category.
    let jeuclid = by_id("jeuclid");
    assert_eq!(jeuclid["total"], json!(1));
    assert_eq!(
        jeuclid["categories"]["refusal:layout:font_not_configured"],
        json!(1),
        "the full parse/transform path runs before the font gate"
    );
    let katex = by_id("katex");
    assert_eq!(katex["total"], json!(2), "entries without tex are skipped");
    assert_eq!(
        katex["categories"]["refusal:layout:font_not_configured"],
        json!(2),
        "the LaTeX rows run the parse/transform path before the font gate"
    );
    // Each LaTeX source is its own derived file, pinned by its own hash.
    let derived = |name: &str| {
        std::fs::read_to_string(reference.path().join("katex/derived").join(name)).unwrap()
    };
    assert_eq!(derived("Accents.tex"), "\\vec{x}");
    assert_eq!(derived("BlockForm.tex"), "x^2\n", "the block scalar clips");
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(reference.path().join("katex/manifest.json")).unwrap(),
    )
    .unwrap();
    let pinned: Vec<Value> = manifest["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| json!([case["path"], case["sha256"]]))
        .collect();
    assert_eq!(
        pinned,
        vec![
            json!([
                "derived/Accents.tex",
                format!("{:x}", Sha256::digest(b"\\vec{x}"))
            ]),
            json!([
                "derived/BlockForm.tex",
                format!("{:x}", Sha256::digest(b"x^2\n"))
            ]),
        ]
    );
    let webkit = by_id("webkit-mathml");
    assert_eq!(webkit["total"], json!(2), "unclosed roots are not cases");
    assert_eq!(
        webkit["categories"]["refusal:layout:font_not_configured"],
        json!(2),
        "the extracted spans parse and transform; the fontless gate is the refusal"
    );
    // Derived manifests exist and repeat identically.
    let manifest = std::fs::read(reference.path().join("jeuclid/manifest.json")).unwrap();
    let again = replay_reference(reference.path()).unwrap();
    assert_eq!(report, again);
    let repeated = std::fs::read(reference.path().join("jeuclid/manifest.json")).unwrap();
    assert_eq!(manifest, repeated);
}

#[test]
fn canon_compares_structural_records_on_shared_cases() {
    let reference = Reference::new(sources(&[("jeuclid", "a1")]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(
        jeuclid.join("contentmath.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    )
    .unwrap();
    // A grading font, so the case renders.
    let font = font_support::font();
    let dir = reference.root.parent().unwrap().join("fonts").join("main");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fixture.ttf"), &font).unwrap();
    std::fs::write(dir.join(".fetched"), "f1\n").unwrap();
    std::fs::write(
        reference.root.parent().unwrap().join("fonts.json"),
        json!({"fonts": [{"id": "main", "revision": "f1", "path": "fixture.ttf",
            "sha256": format!("{:x}", Sha256::digest(&font))}]})
        .to_string(),
    )
    .unwrap();
    // The reference renderer's artifacts: one SVG and one render error.
    let canon = reference.root.parent().unwrap().join("canon");
    std::fs::create_dir_all(canon.join("mathjax")).unwrap();
    std::fs::write(
        canon.join("mathjax.json"),
        json!({"renderer": "mathjax", "version": "4.1.3"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        canon.join("mathjax/jeuclid__contentmath.mml.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><defs/><use/><path/></svg>",
    )
    .unwrap();
    // A stale render left by an older run: the canon pass prunes it, so the
    // artifact directory is exactly this run's renders.
    let logifos_dir = canon.join("logifos").join("main");
    std::fs::create_dir_all(&logifos_dir).unwrap();
    let stale = logifos_dir.join("jeuclid__gone.mml.svg");
    std::fs::write(&stale, "<svg/>").unwrap();

    let replayed = replay_reference(reference.path()).unwrap();
    assert_eq!(replayed["totals"]["pass"], json!(1));
    let artifacts = std::fs::read_dir(canon.join("mathjax")).unwrap().count();
    assert_eq!(artifacts, 1, "only the artifact");
    let report = canon_report(reference.path(), "mathjax").unwrap();
    assert_eq!(report["shared"], json!(1));
    assert_eq!(report["version"], json!("4.1.3"));
    assert_eq!(report["cases"][0]["mathjax"]["path"], json!(1));
    assert_eq!(report["cases"][0]["mathjax"]["use"], json!(1));
    assert_eq!(
        report["cases"][0]["logifos"]["view_box"],
        json!(true),
        "logifos SVGs always carry a viewBox"
    );
    assert!(!stale.exists(), "a stale canon artifact is pruned");
    assert!(
        logifos_dir.join("jeuclid__contentmath.mml.svg").is_file(),
        "the run's render is written"
    );
}

#[test]
fn a_fetched_grading_font_opens_the_layout_gate() {
    let reference = Reference::new(sources(&[("jeuclid", "a1")]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(
        jeuclid.join("contentmath.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    )
    .unwrap();
    // A hash-pinned font materializes where fonts.json says it does.
    let font = font_support::font();
    let dir = reference.root.parent().unwrap().join("fonts").join("main");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fixture.ttf"), &font).unwrap();
    std::fs::write(dir.join(".fetched"), "f1\n").unwrap();
    std::fs::write(
        reference.root.parent().unwrap().join("fonts.json"),
        json!({"fonts": [{"id": "main", "revision": "f1", "path": "fixture.ttf",
            "sha256": format!("{:x}", Sha256::digest(&font))}]})
        .to_string(),
    )
    .unwrap();

    let report = replay_reference(reference.path()).unwrap();
    assert_eq!(report["totals"], json!({"pass":1,"refusal":0,"failure":0}));
    let source = &report["sources"][0];
    assert_eq!(
        source["stage_counts"]["emit:pass:complete"],
        json!(1),
        "the case renders to deterministic SVG through the fixture font"
    );
    assert_ne!(source["font"], Value::Null, "the report names the font");
}

#[test]
fn each_grading_font_is_its_own_scoreboard_entry() {
    let reference = Reference::new(sources(&[("jeuclid", "a1")]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(
        jeuclid.join("contentmath.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    )
    .unwrap();
    // Two fetched grading fonts: glyph metrics and renders differ per face,
    // so the corpus grades once per font.
    let font = font_support::font();
    let other = font_support::font();
    let parent = reference.root.parent().unwrap();
    for (id, file, bytes) in [
        ("stix", "stix.ttf", &font),
        ("cambria", "cambria.ttf", &other),
    ] {
        let dir = parent.join("fonts").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    std::fs::write(
        parent.join("fonts.json"),
        json!({"fonts": [
            {"id": "stix", "path": "stix.ttf", "sha256": format!("{:x}", Sha256::digest(&font))},
            {"id": "cambria", "path": "cambria.ttf", "sha256": format!("{:x}", Sha256::digest(&other))},
        ]})
        .to_string(),
    )
    .unwrap();

    let report = replay_reference(reference.path()).unwrap();
    assert_eq!(report["totals"]["pass"], json!(2), "one pass per font");
    let entries = report["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["id"] == json!("jeuclid"))
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 2, "one scoreboard entry per font");
    let font_ids = entries
        .iter()
        .map(|s| s["font"]["id"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(font_ids, ["cambria", "stix"], "entries sort by font id");
    assert!(
        entries
            .iter()
            .all(|s| s["stage_counts"]["emit:pass:complete"] == json!(1)),
        "each font renders the case through its own face"
    );
}

#[test]
fn desired_renders_land_per_font_with_metrics() {
    let reference = Reference::new(sources(&[("jeuclid", "a1")]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(
        jeuclid.join("contentmath.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    )
    .unwrap();
    let font = font_support::font();
    let parent = reference.root.parent().unwrap();
    let dir = parent.join("fonts").join("main");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fixture.ttf"), &font).unwrap();
    std::fs::write(
        parent.join("fonts.json"),
        json!({"fonts": [{"id": "main", "path": "fixture.ttf",
            "sha256": format!("{:x}", Sha256::digest(&font))}]})
        .to_string(),
    )
    .unwrap();

    let out = parent.join("desired");
    let report = emit_desired(reference.path(), &out).unwrap();
    assert_eq!(report["format_version"], json!(2));
    assert_eq!(report["written"], json!(1));
    let relative = "main/jeuclid/contentmath.mml.svg";
    let written = out.join(relative);
    assert!(written.is_file(), "the render lands under its font id");
    let expected = format!("{:x}", Sha256::digest(std::fs::read(&written).unwrap()));
    assert_eq!(report["sha256"][relative], json!(expected));
    let metrics = report["metrics"][relative]
        .as_array()
        .expect("metrics are a recorded outcome");
    assert_eq!(metrics.len(), 3, "width, height, depth");
    assert!(
        metrics.iter().all(|v| v.is_number()),
        "every measurement is numeric"
    );
    assert_eq!(
        report["fonts"][0]["id"],
        json!("main"),
        "the manifest names the grading fonts"
    );
}

#[test]
fn unfetched_or_mismatched_corpora_are_configuration_errors() {
    let reference = Reference::new(sources(&[("jeuclid", "a1")]));
    let error = replay_reference(reference.path()).unwrap_err();
    assert_eq!(error, "jeuclid is not fetched");
    reference.corpus("jeuclid", "stale");
    let error = replay_reference(reference.path()).unwrap_err();
    assert_eq!(error, "jeuclid is at stale, pinned to a1");
}

#[test]
fn refused_documents_are_listed_with_stage_code_and_detail() {
    let reference = Reference::new(sources(&[("jeuclid", "a1"), ("katex", "b2")]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(jeuclid.join("broken.mml"), "<math><mi>x</mi>").unwrap();
    std::fs::write(
        jeuclid.join("ok.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    )
    .unwrap();
    let katex = reference.corpus("katex", "b2");
    std::fs::create_dir_all(katex.join("screenshotter")).unwrap();
    std::fs::write(
        katex.join("screenshotter/ss_data.yaml"),
        "Accents: \\vec{x}\n",
    )
    .unwrap();

    let report = replay_reference(reference.path()).unwrap();
    assert_eq!(report["format_version"], json!(2));
    assert_eq!(report["totals"], json!({"pass":0,"refusal":3,"failure":0}));
    let refusals = report["refusals"].as_array().unwrap();
    assert_eq!(refusals.len(), 3, "one row per refused document");
    let row = |corpus: &str, path: &str| -> Value {
        refusals
            .iter()
            .find(|r| r["corpus"] == json!(corpus) && r["path"] == json!(path))
            .unwrap()
            .clone()
    };
    let broken = row("jeuclid", "broken.mml");
    assert_eq!(broken["font"], Value::Null, "no grading font was fetched");
    assert_eq!(broken["input_kind"], json!("mathml"));
    assert_eq!(broken["stage"], json!("parse"));
    assert_eq!(broken["code"], json!("PARSE_ERROR"));
    assert!(
        !broken["detail"].as_str().unwrap_or_default().is_empty(),
        "the converter's message is the detail"
    );
    let ok = row("jeuclid", "ok.mml");
    assert_eq!(ok["stage"], json!("layout"));
    assert_eq!(ok["code"], json!("font_not_configured"));
    assert!(
        ok.get("detail").is_none(),
        "a refusal without a named cause carries no detail"
    );
    let latex = row("katex", "derived/Accents.tex");
    assert_eq!(latex["input_kind"], json!("latex"));
    assert_eq!(latex["stage"], json!("layout"));
    assert_eq!(latex["code"], json!("font_not_configured"));
}

#[test]
fn missing_glyph_refusals_name_the_character_and_font() {
    let reference = Reference::new(sources(&[("jeuclid", "a1")]));
    let jeuclid = reference.corpus("jeuclid", "a1");
    std::fs::write(
        jeuclid.join("q.mml"),
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>q</mi></math>",
    )
    .unwrap();
    let font = font_support::font();
    let parent = reference.root.parent().unwrap();
    let dir = parent.join("fonts").join("main");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fixture.ttf"), &font).unwrap();
    std::fs::write(
        parent.join("fonts.json"),
        json!({"fonts": [{"id": "main", "path": "fixture.ttf",
            "sha256": format!("{:x}", Sha256::digest(&font))}]})
        .to_string(),
    )
    .unwrap();

    let report = replay_reference(reference.path()).unwrap();
    let refusals = report["refusals"].as_array().unwrap();
    assert_eq!(refusals.len(), 1);
    let row = &refusals[0];
    assert_eq!(row["corpus"], json!("jeuclid"));
    assert_eq!(row["font"], json!("main"), "the row names the graded face");
    assert_eq!(row["path"], json!("q.mml"));
    assert_eq!(row["stage"], json!("layout"));
    assert_eq!(row["code"], json!("MISSING_GLYPH"));
    assert!(
        row["detail"].as_str().unwrap_or_default().starts_with("U+"),
        "the missing character is named: {:?}",
        row["detail"]
    );
}
