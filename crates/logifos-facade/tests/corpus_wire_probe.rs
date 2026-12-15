use std::{collections::BTreeMap, path::Path};

/// Tallies, over the derived plurimath-testsuite cases, which stage refuses
/// each case on the wire path — the follow-up wire slices' work list.
/// Ignored: a reporting tool, not a gate. Run with the corpus fetched:
///   cargo test -p logifos-facade --test corpus_wire_probe -- --ignored --nocapture
#[test]
#[ignore = "work-list probe; run with --ignored --nocapture"]
fn tally_wire_refusals_over_the_corpus() {
    let dir = std::env::var("LOGIFOS_PROBE_DIR").map_or_else(
        |_| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../corpus/reference/plurimath-testsuite/derived")
        },
        std::path::PathBuf::from,
    );
    if !dir.is_dir() {
        eprintln!("probe dir not found ({}); skipping", dir.display());
        return;
    }
    let mut tallies: BTreeMap<String, u64> = BTreeMap::new();
    for entry in std::fs::read_dir(&dir).expect("derived dir reads") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("mml") {
            continue;
        }
        let bytes = std::fs::read(&path).expect("case reads");
        let mut tally = |key: &str| *tallies.entry(key.to_owned()).or_default() += 1;
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|_| "parse:invalid_utf8".to_owned())
            .and_then(|source| {
                plurimath_facade::parse(source, "mathml").map_err(|error| {
                    let code = error
                        .get("code")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("refused");
                    format!("parse:{code}")
                })
            })
            .and_then(|model| {
                logifos_model::Formula::from_wire(
                    model.as_object().unwrap_or(&serde_json::Map::new()),
                )
                .map_err(|error| format!("transform:{:?}", error.code))
            });
        match parsed {
            Err(kind) => tally(&kind),
            Ok(formula) => match formula.to_wire() {
                Ok(_) => tally("encoded"),
                Err(e) => tally(&format!(
                    "wire:{:?} at {} :: {}",
                    e.code,
                    e.path,
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
                )),
            },
        }
    }
    for (key, count) in &tallies {
        println!("{count:5}  {key}");
    }
}
