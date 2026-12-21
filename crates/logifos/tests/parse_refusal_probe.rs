use std::{collections::BTreeMap, path::Path};

/// Prints, per corpus case, why `parse` refuses — the MalformedXml work list.
/// Ignored: a reporting tool, not a gate.
#[test]
#[ignore = "work-list probe; run with --ignored --nocapture"]
fn print_parse_refusals_over_the_corpus() {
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
        let name = path
            .file_name()
            .expect("named")
            .to_string_lossy()
            .to_string();
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|_| "invalid_utf8".to_owned())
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
        if let Err(error) = parsed {
            *tallies.entry(format!("{error:?} :: {name}")).or_default() += 1;
        }
    }
    for (key, count) in &tallies {
        println!("{count:5}  {key}");
    }
}
