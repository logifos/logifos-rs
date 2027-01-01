# Facade wire contract, version 1

This document describes the wire contract `crates/logifos/src/wire.rs`
implements (ABI 1, schema 1). `contracts/request.schema.json` and
`response.schema.json` define the closed JSON envelopes; `contracts/check.py`
adds byte, encoding, identity and resource checks; `contracts/pins.json`
records the pinned Formula contract. The checker validates authored transport
messages; its results are not parser, renderer, font-backend or ABI execution
results. No successful engine outputs or geometry baselines are supplied here.

## Authority and external payloads

`contracts/request.schema.json` and `response.schema.json` define closed JSON
envelopes. `contracts/check.py` adds byte, encoding, identity and resource
checks. A contract identity has `origin`, full 40-character Git `revision`,
repository-relative `schema_path`, and lowercase SHA-256 `sha256` of the exact
original schema file. Record the immutable upstream revision, never a branch or
a mutable URL. Resolve references relative to that pinned schema; record their
pins too before validation is enabled.

The Formula origin is the upstream Plurimath Rust project. `contracts/pins.json`
pins it to `plurimath/src/model.rs` at revision
`b1f9db1524f7adcf563345efdd278201ddabb471` with the SHA-256 of the exact file —
the identity the engine declares as `FORMULA_CONTRACT` in `logifos-model` and
returns in every `formula_contract`. A `render` naming any other identity
refuses `UNSUPPORTED_CONTRACT`. The engine has no syntax contract: syntax
conversion belongs to plurimath, which converts a source into the Formula
model this boundary re-exports; `syntax_contract` is null and `transform`
refuses `UNPINNED_CONTRACT`. The engine defines no Formula classes, fields or
conversion mapping of its own; content the model cannot represent refuses
typed, never dropped or reconstructed from old source.

## Bytes, versions and operations

Every request and response has integer `abi_version: 1` and `schema_version: 1`.
The ABI version governs transport ownership; the schema version governs JSON
meaning. Versions match exactly, with no downgrade or best-effort decoding.
`negotiate` has no operation-specific fields and returns `kind: capabilities`:
the ABI and schema version lists, the implemented operation and output lists,
the pinned `formula_contract` identity, `syntax_contract` (null) and the
effective hard limits. An advertised version does not imply an implemented
operation: an operation the engine does not implement refuses typed and is
absent from the implemented list.

Messages are length-delimited UTF-8 JSON, without a BOM or NUL terminator.
Duplicate keys, malformed UTF-8, unpaired Unicode surrogates, nonfinite numbers,
and trailing non-whitespace bytes fail. Strings preserve Unicode scalar values;
no NFC normalization is implied. JSON object-key order has no meaning. Byte
limits and error offsets count UTF-8 bytes, never UTF-16 units or characters.
The error `path` is a JSON Pointer (RFC 6901); the empty string means the whole
message. Unknown envelope fields are `INVALID_REQUEST`; unknown option keys are
`UNKNOWN_OPTION`. All objects are closed unless an external schema owns them.

| Operation | Required operation fields | Result |
| --- | --- | --- |
| `negotiate` | none | `kind: capabilities`: versions, `implemented_operations`, `outputs`, `formula_contract`, `syntax_contract: null`, `limits` |
| `parse` | `format: mathml`, `latex` or `typst`, `source: string` | `model` (the Formula wire model: `{class, fields}`) and `formula_contract` |
| `render` | `formula`, `formula_contract`, `output: svg` or `png` | `svg`: the SVG document string; `receipt`: `svg_sha256`, `engine_version`, `fonts`, `formula_contract` |
| `batch` | `items`: a list of `parse` and `render` item envelopes (each item omits the version fields and options) | `items`: one `{ok: true, result}` or `{ok: false, error}` per item, in request order |
| `transform` | `format: mathml`, `direction: syntax_to_formula` or `formula_to_syntax`, `input`, `input_contract`, `output_contract` | always refuses `UNPINNED_CONTRACT`; not advertised |

`parse`'s `format` names the notation plurimath's facade converts: `mathml`,
`latex` or `typst` (Typst math notation). Any other value refuses
`INVALID_REQUEST` at `/format`; a source the conversion refuses is
`INVALID_SOURCE` at `/source`. The result is the Formula wire model and the
contract it was encoded against; there is no separate syntax-value result.
`transform` is recognized by its envelope only: it always refuses
`UNPINNED_CONTRACT`, at `/mathml_syntax` for `syntax_to_formula` and at
`/formula` for `formula_to_syntax`. AsciiMath is not a v1 format.

`render` accepts exactly the pinned `formula_contract`; any other identity is
`UNSUPPORTED_CONTRACT` at `/formula_contract`, and a `formula` that does not
decode as the Formula wire vocabulary is `INVALID_FORMULA` at `/formula`.

`output: png` always returns `UNSUPPORTED_OUTPUT` from the core after envelope
validation, before font loading or model/layout work. PNG belongs to runtime
rasterization of a qualified SVG through its declared converter. The core does
not return empty PNG bytes, an SVG mislabeled as PNG, or a success placeholder.

`batch` runs many items under one request options block (the font resources are
decoded and hash-verified once and the resolved faces are kept for every render
item of the batch). An item is the `parse` or `render` envelope without the
version fields and options; its slot in `items` is `{ok: true, result}` — the
op's result shape unchanged — or `{ok: false, error}`, the typed refusal the
single-op request would return for the same fields. One refused item never
stops the rest; the batch envelope itself refuses typed before any item runs
(unknown operation, malformed item fields, limits, font identity, an oversized
request or response).

## Per-call options and limits

Optional `options` are local to one call. Omitting them means:
`font_size_px: 24`, `display: inline`, `color: #000000`, `fonts: []`,
`fallback_order: []`, and the hard ceilings below. A call cannot mutate defaults
or resources of another call. Limits are an initial contract budget, not measured
runtime guarantees. Callers may only lower limits: a value above its ceiling or
not a positive integer is `INVALID_REQUEST` at `/options/limits`, and a request
that exceeds an effective limit refuses `RESOURCE_LIMIT`. `font_size_px` is
finite and in `(0, 4096]`; display is `inline|block`; color is a six-digit RGB
hex string.

| Bound | Hard ceiling |
| --- | ---: |
| Entire request bytes | 8,388,608 |
| JSON container depth (root object is 1) | 32 |
| UTF-8 source bytes | 65,536 |
| External tree nodes / depth | 100,000 / 128 |
| Font resources | 16 |
| Decoded bytes per font / total | 4,194,304 / 4,194,304 |
| Entire response bytes | 8,388,608 |
| Positioned glyphs | 100,000 |
| Batch items | 1,024 |

The request byte ceiling includes base64 expansion. JSON depth is checked before
recursive decoding. The tree-node/depth and glyph bounds are enforced in the
owning model/layout stage; this envelope checker cannot qualify those stages.
No request accepts a resource path or remote URL. Response limits apply to the
complete encoded envelope, not just SVG text; return a bounded `RESOURCE_LIMIT`
response instead of a partial success. No wall-clock guarantee is part of this
version.

## Caller fonts and fallback

A font resource is `{id, sha256, bytes_base64, face_index}`. Bytes use canonical
padded RFC 4648 base64, with no whitespace or URL alphabet. SHA-256 identifies
the full decoded supplied file; `face_index` selects a face within that file.
IDs are per-call ASCII identifiers and must be unique. The full resource key is
`(sha256, face_index)`, never a filename or family-name string. No fonts or metrics
are bundled, fetched or found on the host. Rendering requires nonempty caller
font resources.

`fallback_order` must list every resource ID exactly once; array order is the
lookup order, with the first font supplying primary math constants. Fontisan
must validate every face, outlines and required MATH data before layout. Invalid
bytes/face/MATH data produce `INVALID_FONT`; hash mismatch produces
`FONT_HASH_MISMATCH`. The wire checker verifies byte identity and list integrity
only and cannot assert font-file validity. Select the first font with the
required glyph/variant in caller order; never use host fallback. If no supplied
font covers a required glyph, return `MISSING_GLYPH`, with no partial SVG.
Fallback does not override primary MATH constants. Fonts supplied for
parse/transform have no semantic effect and still undergo identity/resource
validation.

## The SVG result

A successful render result is `{"svg": "<svg ...>", "receipt": {...}}`: the
document string and the render receipt, the two fields of the closed result.
The root `<svg>` states its `width` and `height` in CSS pixels equal to the
viewBox extents, preserving one user unit per pixel; the viewBox origin
records any viewport padding. Alternative text (`design.alt_text`) travels
in the document as `<desc>` and, when present, makes the root an accessible
image (`role="img"` with the alt text as `aria-label`; under `speech-ssml`
the label is the plain narration while the `<desc>` carries the SSML
document, rs#280).

The receipt (rs#267) records what produced the document, so a consumer can
verify it without trusting the producer: `svg_sha256` is the SHA-256 of the
SVG document's UTF-8 bytes; `engine_version` is the engine's version
(`logifos::ENGINE_VERSION`); `fonts` lists the faces the layout drew on, in
`fallback_order`, each with the resource `id` the request supplied, the
`sha256` the request proved its bytes against, and the `face_index` within
it; and `formula_contract` is the identity the Formula was encoded against.
The receipt is deterministic with the document: equal inputs give equal
receipts. `contracts/check.py` refuses a receipt whose `formula_contract`
is not the pin, as it does for `parse`.

With `design.profile: "mathjax"`, `design.line_breaking.width_px` arms the
width-aware line-breaking path (rs#286, rs#362): a root row wider than the
width breaks at MathJax's break opportunities — before its binary and
relational operators, the operator opening the continuation line — and the
lines stack in the single emitted SVG with MathJax's 0.2 em line leading
(`max(0.25 em, depth) + 0.2 em + max(0.75 em, next height)` baseline to
baseline; `line_breaking.inline: false` leaves inline math unbroken). A row
that fits the width, or a design without the profile or the width, emits
byte-identically to a render without these fields. `design.display_overflow`
names what an overflowing formula does: `overflow` (the default) keeps the
natural width; `scale` shrinks the whole document uniformly to the width and
draws the content through a `scale()` transform; `truncate` clips at the
width through an explicit `<clipPath id="logifos-clip">`; `linebreak` breaks
the row regardless of `line_breaking.inline`. Under `scale` and `truncate`
the root `width`/`height` still equal the viewBox extents. A design naming
`line_breaking`, or an overflow policy other than `overflow`, without the
`mathjax` profile — or an overflow policy without `line_breaking.width_px` —
refuses `INVALID_REQUEST` at its design path.

Deterministic output requires equal pins, bytes, resource order, options and
engine artifact, not merely equal source strings.

With `design.explorer: true` the trailing `<g id="glyphs">` groups its glyphs
per Formula node: each glyph is wrapped in `<g data-logifos-node="...">`
groups named by the node's path — the root is `n`, a child is its parent's
path and its index over that node's children (the path scheme the speech
marks use, rs#265). A glyph belongs to the node that laid it out: a stretched
surd, stretched fence or the bevelled solidus to the construct itself. The
groups nest by path prefix, so a subtree's glyphs are one group to address.
With the flag absent or `false` the glyph layer is the flat list of `<path>`
elements and the document is byte-identical to a render without it.

## Structured failures and ABI ownership

A failure is `{schema_version, abi_version, ok: false, error: {code, message,
path, stage}}`. A success has `ok: true` and `result`, never both result and
error. Codes and stage vocabulary are enumerated by
`contracts/response.schema.json`: the enums list exactly the codes the engine
emits (`INVALID_UTF8`, `INVALID_JSON`, `UNSUPPORTED_ABI`, `UNSUPPORTED_SCHEMA`,
`INVALID_REQUEST`, `UNKNOWN_OPTION`, `RESOURCE_LIMIT`, `INVALID_SOURCE`,
`INVALID_FORMULA`, `UNSUPPORTED_CONTRACT`, `UNSUPPORTED_OUTPUT`, `MISSING_FONT`,
`INVALID_FONT`, `FONT_HASH_MISMATCH`, `NOT_IMPLEMENTED`, `MISSING_GLYPH`,
`MISSING_METRICS`, `INVALID_GEOMETRY`, `RENDER_FAILED`, `UNPINNED_CONTRACT`,
`UNSUPPORTED_ALT_TEXT`), and `stage` is `decode` for a message that never
became JSON and `contract` for every later refusal. Messages are bounded
diagnostics (at most 1,024 UTF-16 units), not stable assertion strings and must
not echo font bytes, full caller source or credentials. Failure precedence is
byte/depth/UTF-8/JSON decoding, versions, closed envelope/options, requested
limits and design, then the operation: core PNG refusal, resource identity,
contract, model, face, layout and emission. A `batch` carries each item's
refusal in its own slot; the batch envelope itself refuses typed first. The
checker returns exit 0 for a checked wire envelope, 1 for a contract refusal, 2
for I/O failure. None of these is an engine execution verdict.

The C ABI (`logifos-ffi`) takes `(const uint8_t *ptr, size_t len)` and returns
a transport status plus an owned response `(uint8_t *ptr, size_t len)` through
`logifos_request_v1` and `logifos_buffer_free_v1`; the query exports are
`logifos_abi_version`, `logifos_schema_version`, `logifos_features` and
`logifos_engine_version`, and the legacy NUL-terminated
`logifos_request_json`/`logifos_string_free` pair remains. A null input with
positive length is a transport `INVALID_REQUEST`; null/zero is an empty message
and fails JSON decoding. The caller retains input ownership; the callee neither
writes nor retains those bytes. The caller must release a successful response
allocation exactly once through the matching exported free from the same
library; pointers, length and allocator must not be mixed across artifacts. A
null response on allocation failure has length zero and a transport
`ALLOCATION_FAILED` status; no JSON allocation is promised in that case. Panics
must not unwind across C, WASM or runtime boundaries. Invalid foreign output
pointers are caller ABI misuse, not recoverable JSON errors.

## Focused checks and sources

Run `python3 contracts/test_contract.py` for named fresh envelope, refusal and
response-shape checks, or `python3 contracts/check.py contracts/cases/parse.json`.
No test invokes an engine, imports a renderer fixture or supplies a successful
render baseline.

Direct specification sources read for this contract:

- [RFC 8259 (December 2017), sections 4, 6, 8](https://www.rfc-editor.org/rfc/rfc8259): JSON, numbers, Unicode.
- [RFC 4648 (October 2006), sections 3–4](https://www.rfc-editor.org/rfc/rfc4648): base64 byte encoding.
- [SVG 2, chapter 8](https://www.w3.org/TR/SVG2/coords.html): coordinate systems and user units; the CSS-pixel choice above is Logifos policy.
- [OpenType 1.9.1, OpenType font file](https://learn.microsoft.com/en-us/typography/opentype/spec/otff): file/face and design-unit context; no font bytes or metrics were imported.
