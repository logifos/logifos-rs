# logifos-rs

The Logifos engine: math formulas to deterministic SVG. A Rust engine with
Ruby, TypeScript (WASM) and Python runtimes.

`logifos` is the engine's versioned JSON boundary: one request envelope in,
one response envelope out, with typed refusals (code, JSON path, stage).
Parsing and writing math syntax belong to [plurimath](https://github.com/plurimath/plurimath-rs);
the engine converts through plurimath's facade into the shared Formula model,
gets laid out into a box tree with Fontisan metrics and the OpenType MATH
table, and renders to byte-stable SVG. Fonts are caller-supplied on every
call.

## Crates

The engine publishes five crates.io crates (0.1.1):

| Crate | Purpose |
| --- | --- |
| [`logifos`](https://crates.io/crates/logifos) | the JSON request boundary: `negotiate`, `parse`, `render`, `batch` |
| [`logifos-model`](https://crates.io/crates/logifos-model) | the typed Formula tree and its wire encode/decode |
| [`logifos-layout`](https://crates.io/crates/logifos-layout) | Formula to box tree: Fontisan metrics and the OpenType MATH table |
| [`logifos-svg`](https://crates.io/crates/logifos-svg) | byte-stable SVG emission |
| [`logifos-json`](https://crates.io/crates/logifos-json) | bounded JSON decoding (depth and size ceilings) |

`logifos-ffi` (the C ABI, with magnus and pyo3 bindings), `logifos-wasm` and
`logifos-corpus` stay workspace-only.

## Use

```rust
use serde_json::json;

let request = json!({
    "abi_version": 1,
    "schema_version": 1,
    "op": "parse",
    "format": "mathml",   // or "latex", "typst"
    "source": "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>"
});
let reply = logifos::request_json(request.to_string().as_bytes());
assert_eq!(reply["ok"], true);
let model = &reply["result"]["model"];
let contract = &reply["result"]["formula_contract"];
```

A `render` request carries the Formula model, its `formula_contract`, and the
caller's fonts as base64 resources with their SHA-256 and a `fallback_order`;
it answers `{"svg": "...", "receipt": {svg_sha256, engine_version, fonts,
formula_contract}}` — the receipt names what produced the document.
`negotiate` answers the capabilities, the
effective limits and the pinned `formula_contract`. `batch` runs a list of
`parse` and `render` items under one shared options block, each answering
`{"ok":true,"result":...}` or `{"ok":false,"error":{code,message,path,stage}}`.

The boundary never panics; every refusal is typed with a code, a JSON path
and a stage. JSON decoding is bounded by `logifos-json` before allocation.

`logifos::api` wraps the same envelope for Rust callers who want typed
results: `negotiate`, `parse`, `render`, `render_mathml`, `render_latex` and
`batch` answer a `Capabilities`, `ParsedFormula`, `SvgResult` or `BatchResult`,
or an `ApiError` — the engine's typed `Failure` (code, message, path, stage)
or a reply that did not match the wire contract. `options` stays the wire's
per-call options object.

```rust
use logifos::api::{self, BatchItem, ContractIdentity, Format, Output};
use serde_json::json;

let parsed = api::parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>", Format::Mathml, None)?;
let items = [
    BatchItem::parse(Format::Latex, "x + 1"),
    BatchItem::render(json!({}), ContractIdentity::formula(), Output::Svg),
];
let outcomes = api::batch(&items, Some(&render_options))?;
```

## Documentation

- [docs/CONTRACT.md](docs/CONTRACT.md): the wire contract and refusal vocabulary
- [docs/BINDINGS.md](docs/BINDINGS.md): the Go and .NET bindings over the C ABI
- [docs/PLAN.adoc](docs/PLAN.adoc): architecture, crates and phased plan
- [CHANGELOG.md](CHANGELOG.md): unreleased workspace status
- [CONTRIBUTING.md](CONTRIBUTING.md): development setup and local hooks
- [SECURITY.md](SECURITY.md): reporting
- [docs/CLI.md](docs/CLI.md): the `logifos` command line (render, batch, verify)

Runtimes: [logifos-ruby](https://github.com/logifos/logifos-ruby),
[logifos-ts](https://github.com/logifos/logifos-ts),
[logifos-py](https://github.com/logifos/logifos-py). Go and .NET bindings
over the C ABI: `bindings/go`, `bindings/dotnet` ([docs/BINDINGS.md](docs/BINDINGS.md)).
The site is [www.logifos.org](https://www.logifos.org).

Clean-room: no Lasem relation and no Lasem code. JEuclid, Lasem, WebKit
MathML, MathJAX, and KaTeX are architecture study references only.

MIT licensed.
