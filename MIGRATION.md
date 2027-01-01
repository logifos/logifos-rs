# Migrating from Lasem to Logifos

Lasem is retired: plurimath renders through logifos only, and the `lasem`
gem receives no further releases. This document maps every consumer-facing
surface from lasem-ruby to logifos, then states the wire contract the
runtimes share as the engine implements it.

## Why logifos

* One Rust core with Ruby, TypeScript/WASM and Python runtimes over the same
  wire schemas - no GNOME/Cairo/Pango system stack, no native-extension build
  against system libraries.
* Deterministic output: the same MathML, font bytes and options produce the
  same SVG on every platform. A rendering change is deliberate and re-pins
  the conformance stage; the contract identities a request carries are
  asserted, never assumed.
* A conformance corpus with pinned desired renders (logifos-testsuite) and
  reference-corpus grading against MathJax, JEuclid, Lasem and WebKit
  outputs - quality is measured, not claimed. (KaTeX is LaTeX source; it
  resolves through plurimath's conversion boundary.)

## Dependency model

| lasem | logifos |
| --- | --- |
| `gem "lasem"` - Ruby native extension built against the Lasem C library, cairo, pango | `gem "logifos"` - the engine bundled two ways: an MRI extension (`lib/logifos/<major.minor>/`) and a portable cdylib loaded through ffi when the extension is absent |
| system font discovery | explicit math fonts per call (OpenType MATH faces such as STIX Two Math or Cambria Math) |
| SVG, PNG, PDF, PostScript | SVG; the wire accepts `png` and refuses it typed (`UNSUPPORTED_OUTPUT`) until raster output lands through svgpng |

The engine ships bundled: the platform gems vendor the engine cdylib per
platform (cross-gem built, smoke-tested by the release train), so a plain
install renders with no setup. Fonts stay caller-side - the SVG is one test
outcome per font, not a system-dependent accident. `library_path:` still
selects an external engine explicitly when a caller wants to pin the dylib.

## API mapping

### Through plurimath (recommended)

plurimath parses any supported notation and renders through logifos; the
retired `engine: :lasem` default is now `:logifos`.

```ruby
require "plurimath"
require "logifos"

font = Logifos::NativeRuntime.font(id: "stix", bytes: File.binread("STIXTwoMath-Regular.ttf"))
formula = Plurimath::Math.parse("sum_(i=1)^n i^3", :asciimath)
svg = formula.render(
  format: :svg,
  engine: :logifos,
  fonts: [font],
)
```

`Plurimath::Math.render(text, type, format: :svg, ...)` and the
`plurimath render` CLI (`--library-path`, `--font`, or the
`LOGIFOS_LIBRARY_PATH` / `LOGIFOS_FONT` environment variables) share this
path. `format:` accepts `:svg` only; raster formats retired with lasem.

### Direct runtime

`Lasem.render(mathml, input: :mathml, output: format, **geometry)` becomes:

```ruby
require "logifos"

runtime = Logifos::NativeRuntime.new
svg = runtime.render_mathml(mathml, fonts: [font], format: :svg)
```

`render_mathml` sends the `parse` operation and then `render` with the model
and the contract the parse returned, so the contract a render asserts is
always the engine's own. `runtime.render(model, formula_contract:, format:,
options:)` and `runtime.request(message)` expose the wire operations directly;
`runtime.negotiate(options:)` returns the capabilities.

Options map:

| lasem | logifos |
| --- | --- |
| `input:` (always `:mathml` for this path) | the parse op accepts MathML source |
| `output:` (`:svg` survives; `:png`/`:pdf`/`:ps` retire) | `format: :svg` |
| `ppi:`, `zoom:` | `options.font_size_px:` (CSS pixels; the wire default is 24) |
| `width:`, `height:` | not authored: the layout derives extents from the math |
| `offset_x:`, `offset_y:` | not authored: SVG coordinates are already positioned |

## The wire contract as implemented (ABI 1, schema 1)

The normative statement is `crates/logifos/src/wire.rs`; every
runtime (the Ruby gem, logifos-ts over WASM, logifos-py, the raw FFI)
enters through it. Messages are length-delimited UTF-8 JSON.

### Requests

Every request carries integer `abi_version: 1` and `schema_version: 1`, an
`op`, an optional `options` object, and the operation's own fields. Envelopes
are closed: an unknown request field is `INVALID_REQUEST`, an unknown option
key is `UNKNOWN_OPTION`.

| `op` | Required fields | Result |
| --- | --- | --- |
| `negotiate` | none | capabilities: `kind: "capabilities"`, `abi_versions`, `schema_versions`, `implemented_operations` (`negotiate`, `parse`, `render`, `batch`), `outputs` (`["svg"]`), the pinned `formula_contract` identity, `syntax_contract: null`, and the effective `limits` |
| `parse` | `format: "mathml"`, `"latex"` or `"typst"`, `source` (string) | `model` (the Formula wire model: `{class, fields}`) and the `formula_contract` identity it was encoded against |
| `render` | `formula` (a Formula wire model), `formula_contract` (an identity), `output` (`"svg"` or `"png"`) | `svg` (string) and `receipt`: `svg_sha256`, `engine_version`, `fonts` (`[{id, sha256, face_index}]`, in `fallback_order`) and `formula_contract` |
| `batch` | `items` (a list of `parse` and `render` item envelopes, at most `batch_items`) | `items`: one result per item, in request order |

`parse`'s `format` names the notation plurimath's facade converts: `"mathml"`,
`"latex"` or `"typst"` (Typst math notation). Any other value refuses
`INVALID_REQUEST` at `/format`; a source the conversion refuses is
`INVALID_SOURCE` at `/source`.

A contract identity is `{origin, revision, schema_path, sha256}`: a non-empty
origin and schema path, a 40-hex-digit revision and a 64-hex-digit SHA-256.
`render` accepts exactly the engine's pinned formula contract; anything else
is `UNSUPPORTED_CONTRACT` at `/formula_contract`.

`batch` (rs#235) runs many items under one request options block, so the font
resources are decoded and hash-verified once and the resolved faces are kept
for every render item of the batch. An item is `{op: "parse", format,
source}` or `{op: "render", formula, formula_contract, output}` — the
single-op envelope without the version fields and without options. The batch
answer is `{"items": [...]}`: each entry is `{"ok": true, "result": ...}`
(the op's result shape unchanged) or `{"ok": false, "error": {...}}` (the
typed refusal the single-op request would return for the same fields, with
its path: `/source`, `/format`, `/formula_contract`, `/output`,
`/options/fonts`). One refused item never stops the rest. The batch envelope
itself refuses typed (unknown operation, malformed item fields, limits, font
identity, an oversized request or response) before any item runs. The
stateless single-request path is unchanged.

`transform` (`format`, `direction`, `input`, `input_contract`,
`output_contract`) is recognized by the envelope and is not advertised: it
always refuses `UNPINNED_CONTRACT`, at `/mathml_syntax` for
`syntax_to_formula` and at `/formula` for `formula_to_syntax`. The `parse`
operation already returns the Formula model; there is no separate
syntax-value result.

`options` (every operation):

| Option | Shape |
| --- | --- |
| `limits` | a subset of the limit names below; each value an integer above zero and at most the ceiling - a caller can lower a limit, never raise it |
| `font_size_px` | a finite number above 0 and at most 4096 (default 24) |
| `display` | `"inline"` or `"block"` |
| `color` | `#rrggbb` |
| `fonts` | at most 16 resources, each `{id, sha256, bytes_base64, face_index}`, all four required: an id matching `[A-Za-z][A-Za-z0-9_-]{0,63}`, the lowercase hex SHA-256 of the decoded bytes, canonical padded base64, a face index at most 65535 |
| `fallback_order` | every font id exactly once, in fallback order |
| `design` | the render configuration object (`docs/CONFIG.adoc`): typography, spacing, structure defaults, canvas and `alt_text` |

A `render` is refused in this order: the font resources' shape
(`INVALID_REQUEST`), their byte identity - canonical base64, hash, unique
ids, a complete fallback order (`FONT_HASH_MISMATCH`, `INVALID_FONT`,
`RESOURCE_LIMIT`), the presence of at least one font (`MISSING_FONT`), the
contract (`UNSUPPORTED_CONTRACT`), the model (`INVALID_FORMULA`), the face
(`INVALID_FONT` when the bytes are not a usable font), then the layout.

The limits, with their ceilings (the defaults):

| Limit | Ceiling |
| --- | --- |
| `request_bytes` | 8,388,608 |
| `json_depth` | 32 |
| `source_bytes` | 65,536 |
| `tree_nodes` | 100,000 |
| `tree_depth` | 128 |
| `font_count` | 16 |
| `font_bytes` | 4,194,304 |
| `total_font_bytes` | 4,194,304 |
| `response_bytes` | 8,388,608 |
| `glyphs` | 100,000 |
| `batch_items` | 1,024 |

### Responses

A success is `{"abi_version":1,"schema_version":1,"ok":true,"result":{...}}`.
A refusal is:

```json
{"abi_version":1,"schema_version":1,"ok":false,
 "error":{"code":"INVALID_SOURCE","message":"...","path":"/source","stage":"contract"}}
```

`message` is diagnostic text, not a stable API; `path` is a JSON Pointer into
the request (the empty string is the whole message). `stage` is `decode` for
a message that never became JSON and `contract` for every later refusal.

| Code | Meaning |
| --- | --- |
| `INVALID_JSON`, `INVALID_UTF8` | the message is not strict UTF-8 JSON (duplicate keys, unpaired surrogates and trailing bytes fail) |
| `UNSUPPORTED_ABI`, `UNSUPPORTED_SCHEMA` | a version other than 1 |
| `INVALID_REQUEST` | an unknown operation, a missing or misshapen field, an unknown request field, an invalid limit |
| `UNKNOWN_OPTION` | an unknown option key |
| `RESOURCE_LIMIT` | a request, source, depth, font or response ceiling was exceeded |
| `INVALID_SOURCE` | the conversion (plurimath's facade) refused the MathML document |
| `INVALID_FORMULA` | a `render` model that does not decode as the wire vocabulary |
| `UNSUPPORTED_CONTRACT` | a `formula_contract` other than the pinned one |
| `UNSUPPORTED_OUTPUT` | `output: "png"` |
| `UNSUPPORTED_ALT_TEXT` | the chosen `alt_text` writer refused the formula |
| `MISSING_FONT` | a `render` without fonts |
| `INVALID_FONT`, `FONT_HASH_MISMATCH` | a font resource that is not canonical, unique or hash-true |
| `NOT_IMPLEMENTED` | a Formula construct or font feature without layout yet |
| `MISSING_GLYPH`, `MISSING_METRICS` | the face lacks a glyph, or the MATH table constants |
| `INVALID_GEOMETRY` | the layout produced a non-finite or out-of-range measurement |
| `RENDER_FAILED` | the SVG emitter refused the laid-out tree |
| `UNPINNED_CONTRACT` | the `transform` operation |

The `parse` refusals point at `/source`; a `render` refusal from the layout
points at the whole message and carries `layout failed: ...`.

### Target documents

`docs/CONTRACT.md`, `contracts/*.schema.json`, `contracts/pins.json` and
`contracts/check.py` describe this implementation. The envelope documents that
preceded it (card 09) were brought in line with the wire in rs#246: the result
shapes are the capabilities, parse, svg and batch shapes above; the error code
and stage enums list exactly what the engine emits (`decode` and `contract`);
the limits are 32 JSON depth, 65,536 source bytes and 1,024 batch items;
`pins.json` records the `FORMULA_CONTRACT` identity `logifos-model` asserts;
and `check.py` refuses a foreign contract with `UNSUPPORTED_CONTRACT` and a
`transform` with `UNPINNED_CONTRACT`.

### Evolution

* Unreleased - accessibility (rs#236): `design.alt_text` accepts `speech`, the
  narration derived from the typed model (`logifos_model::speech::narrate`:
  operator words, "over" fractions, roots, scripts, limits, tables, stacks;
  invisible operators silent), and any alternative text makes the root
  `<svg>` an accessible image: `role="img"` with the same text as
  `aria-label`, beside the `<desc>` element.
* Unreleased - SSML alternative text (rs#265): `design.alt_text` accepts
  `speech-ssml`, the same narration as Speech Synthesis Markup Language
  (`logifos_model::speech::ssml`): `<speak xmlns=… version="1.1"
  xml:lang="en">`, a `<break time="200ms"/>` after every relation and
  binary-operator word, and a `<mark name="…"/>` at every node's first word
  named by the node's path (`n`, `n/0`, `n/0/1`); no `<prosody>` is emitted.
  Under `speech-ssml` the `<desc>` carries the SSML document and the root's
  `aria-label` the plain narration of the same reading (rs#280), so
  assistive technology announces words, not markup.
* Unreleased - speech parity (rs#364): `logifos_model::speech::narrate` and
  `ssml` follow MathJax 4.1.3's ClearSpeak rules for the constructs the
  model carries (fractions, roots, powers, function applications, operator
  names, sets and intervals, integrals, sums, matrices, accents, fences,
  enclosures); the SSML wraps single-letter identifiers in
  `<say-as interpret-as="character">`, uses SRE's 250 ms short pause and
  750 ms matrix-heading pause, and pauses after a big operator's limits and
  a structured function argument. `logifos_model::speech::braille`
  transcribes a formula into Euro Braille from SRE's euro tables. The wire
  `alt_text` options and the `<mark>` paths are unchanged.
* Unreleased - the `batch` operation (rs#235): many `parse`/`render` items in
  one request under one shared options block (the font set decoded and
  hash-verified once, the faces kept for each render item), with per-item
  results or typed refusals; `implemented_operations` lists `batch`, the
  `batch_items` limit (1,024) bounds the count, and the response ceiling
  rises to 8,388,608 to match the request ceiling and the shipped schema.
* Unreleased - a logifos extension: the styled wrapper
  `Math::Formula::Styled` carries the presentation hints the layout
  resolves, keyed by their MathML attribute spellings, and the writer emits
  it for a styled node whose hints have no dedicated carrier (rs#161). The
  generic Symbol carrier gains an operator marker, so an unknown operator
  keeps its spacing through the wire (rs#155c).
* Unreleased - the conversion vocabulary decodes: `Math::Number`,
  `Function::Text`, `Function::{Left,Right}`, `Function::{Vec,Dot,Ubrace}`,
  the named functions, `Function::{Sum,Int,Base,Rule,Color}`, the
  `Table::{Array,Matrix,Pmatrix}` environments with `Tr`/`Td` rows, and
  `Stackrel`'s two-argument shape as an over; decode also accepts plurimath's
  LaTeX font commands, short CSS hex colors, a variant or color over an
  operator-table token, and displaystyle over any content (rs#94).
* Unreleased - decode accepts plurimath's descriptive `input_string` and
  `left_right_wrapper` on `Math::Formula` and does not carry them (rs#94);
  the writer never emits them.
* 0.1.0 - ABI 1, schema 1: `negotiate`, `parse` and `render` as above.
* 0.1.1 - no envelope change. The Formula wire vocabulary grew (an `ms`
  string literal, the elementary-stack options map, a null entry for an empty
  multiscript slot); the wire mirror of each change is in
  `crates/logifos-model/src/wire.rs` and recorded in `CHANGELOG.md`.

## What refuses, and how

logifos refuses instead of guessing - a typed error names the construct.

Through plurimath, the renderer raises plurimath's errors:
`Plurimath::Errors::RenderingUnavailable` when the `logifos` gem or its
engine cannot load, `UnsupportedRenderFormat` / `UnsupportedRenderEngine`
for a format or engine name the registry does not know, and
`RenderingFailed`, which wraps the engine's own error.

On the direct runtime the gem's errors are `Logifos::Error` and its
subclasses:

* `Logifos::LibraryError` / `CompatibilityError` - the requested library
  could not be loaded, or does not speak ABI 1 / schema 1.
* `Logifos::ProtocolError` - a response that is not a valid wire envelope.
* `Logifos::TransportError` - a native call failed before producing JSON
  (`INVALID_REQUEST`, `ALLOCATION_FAILED`, `INTERNAL_ERROR`).
* `Logifos::EngineError` - a typed refusal from the core; it carries `code`,
  `path` and `stage` for programmatic handling (`MISSING_GLYPH` for a face
  without the glyph, `NOT_IMPLEMENTED` for constructs without layout yet,
  `RESOURCE_LIMIT` for runaway trees).

## Runtimes

The same wire schemas (ABI 1, schema 1) serve every runtime: the Ruby gem
`logifos`, the npm package `logifos` (logifos-ts, WASM through the facade),
the PyPI package `logifos` (logifos-py), and the raw FFI for other hosts.
Migrate once; the surface is shared.

## Releases

logifos-ruby tracks the Rust engine's release trains; pins move lockstep
with the engine so desired-render pins stay byte-identical. The lasem gem
is archived and receives nothing further.
