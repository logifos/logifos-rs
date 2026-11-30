//! The fuzz gate: mutations of real boundary inputs must never panic the
//! facade. Every request either returns an ok envelope or a typed refusal;
//! a panic, a hang within the iteration budget, or an unclassified failure
//! fails the gate. Seeds come from the boundary's real inputs - valid
//! MathML, wire model JSON, and the corpus's intentional rejection
//! fixtures - and the mutation loop is a deterministic LCG so CI runs are
//! reproducible.

use logifos_facade::request_json;
use serde_json::json;

/// Sustained CI budget: each seed family mutates this many times.
const ITERATIONS_PER_SEED: u32 = 512;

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
}

fn run(seed_family: &str, seed: u64, input: &[u8]) {
    let mut mutator = Mutator::new(seed);
    for _ in 0..ITERATIONS_PER_SEED {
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
