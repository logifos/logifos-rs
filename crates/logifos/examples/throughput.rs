//! Times the facade's boundary per formula, min-of-N over a case list.
//!
//! The first argument names a JSON document:
//! `{ "font": { "path", "id" }, "runs": 15, "boundary_runs": 3, "cases": [{ "id", "source", "format"? }] }`,
//! each source a MathML document unless `format` is `"latex"`. One JSON line
//! per case goes to stdout: `parse_ns` is a `parse` request (MathML to the
//! wire model) and `render_ns` a `render` request of that model (to the SVG),
//! both over the boundary, which decodes, hashes and parses the font on every
//! request; `hot_ns` is the same render through the native stages with the
//! font loaded once beforehand, the way a host that keeps its fonts loaded
//! pays it. The boundary legs take `boundary_runs` runs because each costs the
//! font; the native leg takes `runs`. A case the boundary refuses is reported
//! with its refusal code and is not timed, so a comparison never times a
//! half-consumed document. A `"latex"` case has no facade boundary leg (the
//! facade's `parse` op takes MathML only): it times the plurimath LaTeX
//! conversion followed by the native stages, the end-to-end path the LaTeX
//! corpus grades, and reports `hot_ns`, `native_refused` and `output_bytes`.
//! After the per-case lines, a summary `{"batch": {...}}` line times the
//! same boundary work in page-sized `batch` requests (rs#235), each chunk
//! one request with one font set, against the per-case columns.
use base64::{engine::general_purpose::STANDARD, Engine};
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::Formula;
use logifos_svg::{emit, SvgOptions};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::time::Instant;

/// The plurimath conversion boundary (rs#211): the notation source converts
/// to this engine's Formula on plurimath's side.
fn convert(source: &str, format: &str) -> Result<Formula, String> {
    let model =
        plurimath_facade::parse(source, format).map_err(|error| format!("parse: {error}"))?;
    let object = model
        .as_object()
        .ok_or_else(|| "parse: invalid model".to_owned())?;
    Formula::from_wire(object).map_err(|error| format!("transform: {error}"))
}

/// The native stages answer a size or the stage's own refusal text.
type Timed = Result<usize, String>;

fn request(value: &Value) -> Value {
    let bytes = value.to_string().into_bytes();
    serde_json::from_slice(&logifos::request_bytes(&bytes)).expect("a JSON envelope")
}

/// The least wall time of `runs` calls, with the last reply.
fn min_of<T>(runs: usize, mut run: impl FnMut() -> T) -> (u128, T) {
    (0..runs)
        .map(|_| {
            let start = Instant::now();
            let reply = run();
            (start.elapsed().as_nanos(), reply)
        })
        .min_by_key(|(nanos, _)| *nanos)
        .expect("at least one run")
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: throughput <cases.json>");
    let document: Value = serde_json::from_slice(&std::fs::read(path).expect("cases are readable"))
        .expect("cases are JSON");
    let runs = document["runs"].as_u64().unwrap_or(15) as usize;
    let boundary_runs = document["boundary_runs"].as_u64().unwrap_or(3) as usize;
    let font_path = document["font"]["path"].as_str().expect("font.path");
    let font_id = document["font"]["id"].as_str().unwrap_or("bench");
    let font = std::fs::read(font_path).expect("font is readable");
    let hash = format!("{:x}", Sha256::digest(&font));
    // The engine's version leads, so a receipt can name it.
    println!("{}", json!({"engine": env!("CARGO_PKG_VERSION")}));

    // The boundary-rendered cases, packed into batch chunks at the end:
    // (source, single-request response bytes), for the chunk budget.
    let mut boundary_cases: Vec<(String, usize)> = Vec::new();
    for case in document["cases"].as_array().expect("cases") {
        let id = case["id"].as_str().unwrap_or("");
        let source = case["source"].as_str().unwrap_or("");
        if case["format"].as_str() == Some("latex") {
            let mut loaded = FontProvider::new(
                &[FontResource {
                    id: "bench",
                    sha256: &hash,
                    bytes: &font,
                    face_index: 0,
                }],
                &["bench"],
            )
            .expect("the font loads");
            let options = LayoutOptions {
                font_size_px: 24.0,
                script_level: 0,
                display: false,
            };
            let hot = || -> Timed {
                let formula = convert(source, "latex")?;
                let laid = layout(&formula, &mut loaded, options)
                    .map_err(|error| format!("layout: {}", error.code()))?;
                Ok(emit(&laid.tree, &laid.glyphs, &SvgOptions::default())
                    .map_err(|error| format!("emit: {error}"))?
                    .as_str()
                    .len())
            };
            let (hot_ns, hot) = min_of(runs, hot);
            println!(
                "{}",
                json!({
                    "id": id,
                    "format": "latex",
                    "source_bytes": source.len(),
                    "runs": runs,
                    "hot_ns": hot.as_ref().ok().map(|_| hot_ns),
                    "native_refused": hot.as_ref().err(),
                    "output_bytes": hot.as_ref().ok().copied().unwrap_or(0),
                })
            );
            continue;
        }
        let parse_request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": {}, "format": "mathml", "source": source,
        })
        .to_string()
        .into_bytes();
        let parsed = request(&serde_json::from_slice::<Value>(&parse_request).expect("request"));
        if parsed["ok"] != true {
            println!(
                "{}",
                json!({"id": id, "refused": parsed["error"]["code"], "stage": "parse"})
            );
            continue;
        }
        let render_request = json!({
            "abi_version": 1, "schema_version": 1, "op": "render", "output": "svg",
            "formula": parsed["result"]["model"],
            "formula_contract": parsed["result"]["formula_contract"],
            "options": {
                "fonts": [{
                    "id": font_id,
                    "sha256": hash,
                    "bytes_base64": STANDARD.encode(&font),
                    "face_index": 0,
                }],
                "fallback_order": [font_id],
            },
        })
        .to_string()
        .into_bytes();
        let rendered = request(&serde_json::from_slice::<Value>(&render_request).expect("request"));
        if rendered["ok"] != true {
            println!(
                "{}",
                json!({"id": id, "refused": rendered["error"]["code"], "stage": "render"})
            );
            continue;
        }

        let (parse_ns, _) = min_of(boundary_runs, || {
            black_box(logifos::request_bytes(&parse_request)).len()
        });
        let (render_ns, svg_bytes) = min_of(boundary_runs, || {
            black_box(logifos::request_bytes(&render_request)).len()
        });
        boundary_cases.push((source.to_owned(), svg_bytes));
        let mut loaded = FontProvider::new(
            &[FontResource {
                id: "bench",
                sha256: &hash,
                bytes: &font,
                face_index: 0,
            }],
            &["bench"],
        )
        .expect("the font loads");
        let options = LayoutOptions {
            font_size_px: 24.0,
            script_level: 0,
            display: false,
        };
        let hot = || -> Timed {
            let formula = convert(source, "mathml")?;
            let laid = layout(&formula, &mut loaded, options)
                .map_err(|error| format!("layout: {}", error.code()))?;
            Ok(emit(&laid.tree, &laid.glyphs, &SvgOptions::default())
                .map_err(|error| format!("emit: {error}"))?
                .as_str()
                .len())
        };
        let (hot_ns, hot) = min_of(runs, hot);
        println!(
            "{}",
            json!({
                "id": id,
                "source_bytes": source.len(),
                "response_bytes": svg_bytes,
                "runs": runs,
                "boundary_runs": boundary_runs,
                "parse_ns": parse_ns,
                "render_ns": render_ns,
                // The native stages may refuse what the boundary rendered:
                // the wire normalizes an operator the native tree keeps as
                // written. The refusal is reported, never hidden.
                "hot_ns": hot.as_ref().ok().map(|_| hot_ns),
                "native_refused": hot.as_ref().err(),
            })
        );
    }

    // The batch leg (rs#235): the same boundary work in page-sized batch
    // requests, one shared options block and one font set per chunk. A chunk
    // stays inside the request and response ceilings: at most
    // BATCH_CHUNK_ITEMS items, BATCH_CHUNK_SOURCE_BYTES of sources (the font
    // rides beside them), and BATCH_CHUNK_RESPONSE_BYTES of the single-pass
    // output bytes.
    const BATCH_CHUNK_ITEMS: usize = 64;
    const BATCH_CHUNK_SOURCE_BYTES: usize = 512 * 1024;
    const BATCH_CHUNK_RESPONSE_BYTES: usize = 4 << 20;
    let mut chunks: Vec<Vec<usize>> = Vec::new();
    let mut chunk: Vec<usize> = Vec::new();
    let mut chunk_source = 0usize;
    let mut chunk_response = 0usize;
    for (index, (source, response)) in boundary_cases.iter().enumerate() {
        let over = !chunk.is_empty()
            && (chunk.len() >= BATCH_CHUNK_ITEMS
                || chunk_source + source.len() > BATCH_CHUNK_SOURCE_BYTES
                || chunk_response + response > BATCH_CHUNK_RESPONSE_BYTES);
        if over {
            chunks.push(std::mem::take(&mut chunk));
            chunk_source = 0;
            chunk_response = 0;
        }
        chunk.push(index);
        chunk_source += source.len();
        chunk_response += response;
    }
    if !chunk.is_empty() {
        chunks.push(chunk);
    }
    let font_base64 = STANDARD.encode(&font);
    let mut batch_cases = 0usize;
    let mut batch_parse_ns = 0u128;
    let mut batch_render_ns = 0u128;
    let mut batch_refused = 0usize;
    let mut batch_response_bytes = 0usize;
    for chunk in &chunks {
        let parse_request = json!({
            "abi_version": 1, "schema_version": 1, "op": "batch",
            "items": chunk.iter().map(|&index| json!({
                "op": "parse", "format": "mathml", "source": boundary_cases[index].0,
            })).collect::<Vec<_>>(),
        })
        .to_string()
        .into_bytes();
        let (parse_ns, parse_reply) = min_of(boundary_runs, || {
            black_box(logifos::request_bytes(&parse_request))
        });
        let reply: Value = serde_json::from_slice(&parse_reply).expect("a JSON envelope");
        if reply["ok"] != true {
            batch_refused += chunk.len();
            continue;
        }
        let items = reply["result"]["items"].as_array().expect("batch items");
        let render_items: Vec<Value> = items
            .iter()
            .filter(|item| item["ok"] == true)
            .map(|item| {
                json!({
                    "op": "render",
                    "formula": item["result"]["model"],
                    "formula_contract": item["result"]["formula_contract"],
                    "output": "svg",
                })
            })
            .collect();
        let render_count = render_items.len();
        if render_count < items.len() {
            batch_refused += items.len() - render_count;
        }
        let render_request = json!({
            "abi_version": 1, "schema_version": 1, "op": "batch",
            "items": render_items,
            "options": {
                "fonts": [{
                    "id": font_id,
                    "sha256": hash,
                    "bytes_base64": font_base64,
                    "face_index": 0,
                }],
                "fallback_order": [font_id],
            },
        })
        .to_string()
        .into_bytes();
        let (render_ns, render_reply) = min_of(boundary_runs, || {
            black_box(logifos::request_bytes(&render_request))
        });
        let reply: Value = serde_json::from_slice(&render_reply).expect("a JSON envelope");
        batch_parse_ns += parse_ns;
        batch_render_ns += render_ns;
        batch_response_bytes += render_reply.len();
        match reply["result"]["items"].as_array() {
            Some(items) if reply["ok"] == true => {
                let rendered = items.iter().filter(|item| item["ok"] == true).count();
                batch_cases += rendered;
                batch_refused += items.len() - rendered;
            }
            _ => batch_refused += render_count,
        }
    }
    if batch_cases > 0 {
        println!(
            "{}",
            json!({
                "batch": {
                    "cases": batch_cases,
                    "chunks": chunks.len(),
                    "chunk_items_max": BATCH_CHUNK_ITEMS,
                    "refused": batch_refused,
                    "boundary_runs": boundary_runs,
                    "parse_ns": batch_parse_ns,
                    "render_ns": batch_render_ns,
                    "per_document_parse_ns": batch_parse_ns / batch_cases as u128,
                    "per_document_render_ns": batch_render_ns / batch_cases as u128,
                    "per_document_ns": (batch_parse_ns + batch_render_ns) / batch_cases as u128,
                    "response_bytes": batch_response_bytes,
                }
            })
        );
    }
}
