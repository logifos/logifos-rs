//! The fuzz gate: mutations of real inputs must never panic the boundary
//! or any parser below it. Every facade request either returns an ok
//! envelope or a typed refusal; every parser returns a value or a typed
//! error. A panic, a hang within the iteration budget, or an unclassified
//! facade response fails the gate. Seeds are the real inputs - valid MathML,
//! wire model JSON, a valid font, and the corpus's intentional rejection
//! fixtures - and the mutation loop is a deterministic LCG so a run is
//! reproducible for a given iteration count.
//!
//! The targets, one per parser plus the boundary: the facade envelope over
//! request bytes; the MathML syntax parser over raw bytes, carrying a
//! document that parses on through the transformer, the writer and the wire;
//! the JSON decoder; the wire decoder over structurally mutated models,
//! carrying a model that decodes on into layout; and the font reader over
//! mutated font bytes, directly and over the boundary's render.

mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos_facade::request_json;
use logifos_layout::font::{FontFace, FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::Formula;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// The CI budget: each seed family mutates this many times.
const ITERATIONS_PER_SEED: u32 = 512;

/// The iteration count: the CI budget, or `LOGIFOS_FUZZ_ITERATIONS` for a
/// sustained run of the same deterministic loop.
fn iterations() -> u32 {
    std::env::var("LOGIFOS_FUZZ_ITERATIONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(ITERATIONS_PER_SEED)
}

struct Mutator {
    state: u64,
}

impl Mutator {
    fn new(seed: u64) -> Self {
        Self { state: seed | 1 }
    }

    fn next(&mut self) -> u64 {
        // xorshift64*: deterministic, fast, reproducible across platforms.
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        self.state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// One structural mutation of `input`: truncation, byte flip, byte
    /// insertion, repetition, or JSON-structural splicing.
    fn mutate(&mut self, input: &[u8]) -> Vec<u8> {
        let mut bytes = input.to_vec();
        if bytes.is_empty() {
            bytes.extend_from_slice(b"<math/>");
        }
        match self.next() % 6 {
            0 => bytes.truncate((self.next() as usize) % bytes.len()),
            1 => {
                let at = (self.next() as usize) % bytes.len();
                bytes[at] ^= 1 << (self.next() % 8);
            }
            2 => {
                let at = (self.next() as usize) % bytes.len();
                bytes.insert(at, b'<');
            }
            3 => {
                let at = (self.next() as usize) % bytes.len();
                let end = at + (self.next() as usize) % bytes.len().max(1) + 1 + at;
                let end = end.min(bytes.len());
                let slice = bytes[at..end].to_vec();
                bytes.extend_from_slice(&slice);
                bytes.extend_from_slice(&slice);
            }
            4 => bytes.extend_from_slice(b"}{\"op\":"),
            _ => {
                let at = (self.next() as usize) % bytes.len();
                bytes[at] = b'"';
            }
        }
        bytes
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound.max(1)
    }

    /// One mutation of a token language: a token of the language is
    /// inserted, written over a span, or a span is deleted or repeated.
    fn splice(&mut self, input: &[u8], tokens: &[&str]) -> Vec<u8> {
        let mut bytes = input.to_vec();
        if bytes.is_empty() {
            bytes.extend_from_slice(tokens[0].as_bytes());
        }
        let at = self.below(bytes.len());
        let token = tokens[self.below(tokens.len())].as_bytes();
        match self.next() % 4 {
            0 => {
                let mut out = bytes[..at].to_vec();
                out.extend_from_slice(token);
                out.extend_from_slice(&bytes[at..]);
                out
            }
            1 => {
                let end = (at + self.below(24)).min(bytes.len());
                let mut out = bytes[..at].to_vec();
                out.extend_from_slice(token);
                out.extend_from_slice(&bytes[end..]);
                out
            }
            2 => {
                let end = (at + self.below(24)).min(bytes.len());
                let mut out = bytes[..at].to_vec();
                out.extend_from_slice(&bytes[end..]);
                out
            }
            _ => {
                let end = (at + self.below(64) + 1).min(bytes.len());
                let mut out = bytes[..end].to_vec();
                out.extend_from_slice(&bytes[at..end]);
                out.extend_from_slice(&bytes[end..]);
                out
            }
        }
    }

    /// A random node at most `depth` levels below the root: at each level
    /// a random member of an object or of an array, and the node itself
    /// once it has neither.
    fn descend<'a>(&mut self, root: &'a mut Value, depth: usize) -> &'a mut Value {
        let members = match root {
            Value::Object(map) => map.len(),
            Value::Array(items) => items.len(),
            _ => 0,
        };
        if depth == 0 || members == 0 {
            return root;
        }
        let next = match root {
            Value::Object(map) => {
                let keys: Vec<String> = map.keys().cloned().collect();
                let key = keys[self.below(keys.len())].clone();
                map.get_mut(&key).expect("key just listed")
            }
            Value::Array(items) => {
                let index = self.below(items.len());
                &mut items[index]
            }
            _ => unreachable!("a value without members returned above"),
        };
        self.descend(next, depth - 1)
    }
}

/// The classes a mutated wire node may claim: the vocabulary's own and
/// spellings just outside it.
const WIRE_CLASSES: [&str; 10] = [
    "Math::Formula",
    "Math::Function::Frac",
    "Math::Function::Stackrel",
    "Math::Function::Scarries",
    "Math::Function::Scarry",
    "Math::Function::Longdiv",
    "Math::Function::Table",
    "Math::Symbols::Symbol",
    "Math::Function::Unheard",
    "",
];

/// One structural mutation of a wire model.
fn restructure(mutator: &mut Mutator, model: &mut Value) {
    let node = mutator.descend(model, 7);
    match mutator.next() % 7 {
        0 => *node = Value::Null,
        1 => match node.as_object_mut() {
            Some(map) => {
                map.insert("edition".into(), json!("x"));
            }
            None => *node = json!({"class": "Math::Formula", "fields": {"value": []}}),
        },
        2 => match node.as_object_mut() {
            Some(map) if map.contains_key("class") => {
                map.insert(
                    "class".into(),
                    json!(WIRE_CLASSES[mutator.below(WIRE_CLASSES.len())]),
                );
            }
            _ => *node = json!(mutator.next() as i64),
        },
        3 => match node.as_object_mut() {
            Some(map) => {
                let keys: Vec<String> = map.keys().cloned().collect();
                if !keys.is_empty() {
                    let key = keys[mutator.below(keys.len())].clone();
                    map.remove(&key);
                }
            }
            None => *node = json!([null]),
        },
        4 => match node.as_array_mut() {
            Some(items) if !items.is_empty() => {
                let index = mutator.below(items.len());
                let item = items[index].clone();
                items.extend(std::iter::repeat_n(item, mutator.below(8)));
            }
            Some(items) => items.push(json!({"class": "Math::Formula", "fields": {"value": []}})),
            None => *node = json!([1, "two", null]),
        },
        5 => {
            *node = match mutator.next() % 3 {
                0 => json!(""),
                1 => json!("\u{d7ff}".repeat(mutator.below(64))),
                _ => json!(mutator.next().to_string()),
            }
        }
        _ => {
            let old = node.take();
            *node = json!({"class": "Math::Formula", "fields": {"value": [old]}});
        }
    }
}

fn run(seed_family: &str, seed: u64, input: &[u8]) {
    let mut mutator = Mutator::new(seed);
    for _ in 0..iterations() {
        let bytes = mutator.mutate(input);
        let response = request_json(&bytes);
        // The invariant: every response is a well-formed envelope, ok or a
        // typed refusal. A panic above fails the gate; reaching here means
        // the boundary held.
        let ok = response["ok"].as_bool();
        let classified = response["error"]["code"].is_string();
        assert!(
            ok.is_some() && (ok.unwrap() || classified),
            "{seed_family}: unclassified response for input {:?}: {response}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

#[test]
fn mutations_of_valid_mathml_never_panic_the_boundary() {
    for (index, source) in [
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi><mo>+</mo><mn>1</mn></math>",
        "<math><mfrac><mfrac><mfrac><mi>a</mi></mfrac></mfrac></mfrac></math>",
        "<math><mtable><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><munderover><mo>&#x2211;</mo><mi>i</mi><mi>n</mi></munderover><mo>.</mo></math>",
    ]
    .into_iter()
    .enumerate()
    {
        let parse_request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": {}, "format": "mathml", "source": source,
        })
        .to_string();
        run(
            &format!("mathml-{index}"),
            0x5EED_0001 + index as u64,
            parse_request.as_bytes(),
        );
    }
}

#[test]
fn mutations_of_wire_model_json_never_panic_the_boundary() {
    // A real parsed model rides the render op: the wire decode and the
    // contract identity checks are the adversarial surface here.
    let source = "<math><msub><mi>y</mi><mn>2</mn></msub></math>";
    let parse_request = json!({
        "abi_version": 1, "schema_version": 1, "op": "parse",
        "options": {}, "format": "mathml", "source": source,
    });
    let parsed = request_json(parse_request.to_string().as_bytes());
    let render_request = json!({
        "abi_version": 1, "schema_version": 1, "op": "render",
        "options": {}, "output": "svg",
        "formula": parsed["result"]["model"].clone(),
        "formula_contract": parsed["result"]["formula_contract"].clone(),
    })
    .to_string();
    run("wire-render", 0x5EED_0100, render_request.as_bytes());
}

#[test]
fn mutations_of_rejection_fixtures_never_panic_the_boundary() {
    // The corpus's intentional rejection fixtures: malformed XML the
    // parser must refuse cleanly.
    let fixtures = std::fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/reference/plurimath-testsuite/derived"
    ));
    let Ok(entries) = fixtures else {
        println!("skipping: the reference corpus is not fetched");
        return;
    };
    let mut seeds: Vec<Vec<u8>> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains("rejection"))
        })
        .filter_map(|path| std::fs::read(path).ok())
        .take(8)
        .collect();
    if seeds.is_empty() {
        println!("skipping: no rejection fixtures under the corpus dir");
        return;
    }
    for (index, seed) in seeds.drain(..).enumerate() {
        // Each fixture rides a real parse envelope as its source, so the
        // mutations reach the parser over the boundary's true input shape
        // instead of stopping at the envelope checks.
        let source = String::from_utf8_lossy(&seed).into_owned();
        let parse_request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": {}, "format": "mathml", "source": source,
        })
        .to_string()
        .into_bytes();
        run(
            &format!("rejection-{index}"),
            0x5EED_0200 + index as u64,
            &parse_request,
        );
    }
}

#[test]
fn mutations_of_raw_json_never_panic_the_envelope_checks() {
    for (index, seed) in [
        r#"{"abi_version":1,"schema_version":1,"op":"negotiate"}"#,
        r#"{"abi_version":1,"schema_version":1,"op":"parse","format":"mathml","source":"<math/>"}"#,
        r#"{"abi_version":1,"schema_version":1,"op":"render","output":"png"}"#,
    ]
    .into_iter()
    .enumerate()
    {
        run(
            &format!("raw-json-{index}"),
            0x5EED_0300 + index as u64,
            seed.as_bytes(),
        );
    }
}

const MATHML_TOKENS: [&str; 24] = [
    "<math>",
    "</math>",
    "<mrow>",
    "</mrow>",
    "<mi>",
    "</mi>",
    "<mo>",
    "<mn>",
    "<mfrac>",
    "<msup>",
    "<mtable>",
    "<mtd>",
    "<mstack>",
    "<mscarries>",
    "<mscarry crossout=\"updiagonalstrike\">",
    "<maligngroup/>",
    "<maction selection=\"2\">",
    "<menclose notation=\"left right\">",
    "<semantics>",
    "<annotation encoding=\"x\">",
    "<!--",
    "]]>",
    "&#x110000;",
    "&hearts;",
];

/// A source that converts is carried on through every stage that consumes
/// the model; none of them may panic on what an arbitrary document says.
fn carry(model: &serde_json::Value) {
    let Some(object) = model.as_object() else {
        return;
    };
    let Ok(formula) = Formula::from_wire(object) else {
        return;
    };
    let _ = write_spelled(&formula);
    let Ok(wire) = formula.to_wire() else {
        return;
    };
    if let Ok(decoded) = Formula::from_wire(wire.as_object().expect("wire is an object")) {
        let _ = decoded.to_wire();
        let _ = write_spelled(&decoded);
    }
}

/// plurimath's writer spells the model in the notation (rs#211).
fn write_spelled(formula: &Formula) -> Result<String, String> {
    let wire = formula.to_wire().map_err(|error| format!("{error:?}"))?;
    plurimath_facade::writer::write(&wire, "mathml", &serde_json::json!({}))
}

#[test]
fn mutations_of_mathml_never_panic_the_syntax_parser() {
    let seeds = [
        "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>",
        "<math><mfrac><mfrac><mfrac><mi>a</mi></mfrac></mfrac></mfrac></math>",
        "<math><mtable><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><munderover><mo>&#x2211;</mo><mi>i</mi><mi>n</mi></munderover><mo>.</mo></math>",
        "<math><mstack stackalign=\"right\"><mscarries position=\"1\" location=\"nw\"><mscarry crossout=\"verticalstrike\"><mn>1</mn></mscarry></mscarries><msgroup shift=\"-1\"><msrow><mn>12</mn></msrow><msline length=\"2\"/></msgroup></mstack></math>",
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><semantics><mmultiscripts><mi>x</mi><none/><mn>2</mn><mprescripts/><mi>a</mi><none/></mmultiscripts><annotation encoding=\"MathType-MTEF\">MathType@MTEF@5</annotation></semantics></math>",
    ];
    for (index, source) in seeds.iter().enumerate() {
        let mut mutator = Mutator::new(0x5EED_1000 + index as u64);
        for _ in 0..iterations() {
            let bytes = if mutator.below(2) == 0 {
                mutator.splice(source.as_bytes(), &MATHML_TOKENS)
            } else {
                mutator.mutate(source.as_bytes())
            };
            let text = String::from_utf8_lossy(&bytes);
            if let Ok(model) = plurimath_facade::parse(&text, "mathml") {
                carry(&model);
            }
        }
    }
}

#[test]
fn mutations_of_request_bytes_never_panic_the_json_decoder() {
    let font = support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1)], 250, true).finish();
    let seeds = [
        r#"{"abi_version":1,"schema_version":1,"op":"negotiate"}"#.to_owned(),
        json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": {}, "format": "mathml", "source": "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>",
        })
        .to_string(),
        render_request("<math><msup><mi>x</mi><mn>2</mn></msup></math>", &font, 0)
            .to_string(),
    ];
    for (index, seed) in seeds.iter().enumerate() {
        let mut mutator = Mutator::new(0x5EED_2000 + index as u64);
        for _ in 0..iterations() {
            let bytes = mutator.mutate(seed.as_bytes());
            // The decoder answers a value or a typed code for any bytes.
            let _ = logifos_json::decode_checked(&bytes, 8 << 20, 32);
        }
    }
}

#[test]
fn mutations_of_wire_models_never_panic_the_wire_decoder() {
    let sources = [
        "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>",
        "<math><mtable frame=\"dashed\"><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><mstack><mscarries crossout=\"updiagonalstrike\"><mn>2</mn><mscarry><none/></mscarry></mscarries><mn>2,327</mn></mstack></math>",
    ];
    let font =
        support::FontBuilder::new(&[('x', 1), ('+', 2), ('1', 3), ('\u{1d465}', 1)], 250, true)
            .finish();
    let hash = format!("{:x}", Sha256::digest(&font));
    for (index, source) in sources.iter().enumerate() {
        let request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": {}, "format": "mathml", "source": source,
        });
        let parsed = request_json(request.to_string().as_bytes());
        assert_eq!(parsed["ok"], true, "{source}");
        let mut mutator = Mutator::new(0x5EED_3000 + index as u64);
        for _ in 0..iterations() {
            let mut model = parsed["result"]["model"].clone();
            restructure(&mut mutator, &mut model);
            let Some(object) = model.as_object() else {
                continue;
            };
            let Ok(formula) = Formula::from_wire(object) else {
                continue;
            };
            // A model that decodes is laid out with a real face: the
            // layout answers a tree or a typed error for any tree the
            // wire can produce.
            let mut provider = FontProvider::new(
                &[FontResource {
                    id: "fuzz",
                    sha256: &hash,
                    bytes: &font,
                    face_index: 0,
                }],
                &["fuzz"],
            )
            .expect("the seed font loads");
            let _ = layout(
                &formula,
                &mut provider,
                LayoutOptions {
                    font_size_px: 18.0,
                    script_level: 0,
                    display: false,
                },
            );
        }
    }
}

/// A valid face, and the outline calls a laid-out glyph leads to.
fn read_face(bytes: &[u8], face_index: u16) {
    let Ok(face) = FontFace::load(bytes, face_index) else {
        return;
    };
    let _ = face.scale(100.0, 18.0);
    for glyph in 0..12u16 {
        let _ = face.glyph_metrics(glyph);
        let _ = face.outline(glyph);
    }
    for character in ['x', '(', '+', '\u{1d465}', '\u{0}'] {
        if let Some(glyph) = face.glyph_id(character) {
            let _ = face.glyph_metrics(glyph);
            let _ = face.outline(glyph);
        }
    }
}

#[test]
fn mutations_of_font_bytes_never_panic_the_font_reader() {
    let seeds = [
        support::FontBuilder::new(&[('x', 1), ('+', 2), ('(', 3), ('\u{1d465}', 1)], 250, true)
            .finish(),
        support::cff_font(),
    ];
    for (index, seed) in seeds.iter().enumerate() {
        let mut mutator = Mutator::new(0x5EED_4000 + index as u64);
        for _ in 0..iterations() {
            let bytes = mutator.mutate(seed);
            let face_index = mutator.below(3) as u16;
            read_face(&bytes, face_index);
            // The same bytes over the boundary, in a render with a formula
            // that reaches the glyphs: the facade answers ok or a typed
            // refusal, never a panic.
            let request = render_request(
                "<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></math>",
                &bytes,
                face_index,
            );
            let response = request_json(request.as_bytes());
            let ok = response["ok"].as_bool();
            let classified = response["error"]["code"].is_string();
            assert!(
                ok.is_some() && (ok.unwrap() || classified),
                "font-{index}: unclassified response for face {face_index}: {response}"
            );
        }
    }
}

/// A render request of `source` carrying `font` as its only face.
fn render_request(source: &str, font: &[u8], face_index: u16) -> String {
    let parse = json!({
        "abi_version": 1, "schema_version": 1, "op": "parse",
        "options": {}, "format": "mathml", "source": source,
    });
    let parsed = request_json(parse.to_string().as_bytes());
    assert_eq!(parsed["ok"], true, "{source}");
    json!({
        "abi_version": 1, "schema_version": 1, "op": "render", "output": "svg",
        "formula": parsed["result"]["model"],
        "formula_contract": parsed["result"]["formula_contract"],
        "options": {
            "fonts": [{
                "id": "fuzz",
                "sha256": format!("{:x}", Sha256::digest(font)),
                "bytes_base64": STANDARD.encode(font),
                "face_index": face_index,
            }],
            "fallback_order": ["fuzz"],
        },
    })
    .to_string()
}
