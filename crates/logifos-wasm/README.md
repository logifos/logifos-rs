# WASM transport artifacts

This unpublished MIT crate wraps `logifos-facade`; all JSON decoding belongs to
`logifos-json`. The operations are the facade's - `negotiate`, `parse` and
`render` - over the envelopes `MIGRATION.md` states as implemented; `transform`
refuses `UNPINNED_CONTRACT` and PNG `UNSUPPORTED_OUTPUT`. The Formula contract
is the engine's pin and `parse` returns the model with it. Native and WASM share
these wire envelopes and errors, independently of their memory-ownership APIs.
The linear memory is capped at 64 MiB: the decoder's value budget (250,000
values) refuses a request whose decoded JSON would outgrow it with a typed
`RESOURCE_LIMIT` before the allocation, so the instance keeps answering (#163).

## Pinned build

Use Rust **1.95.0**, target `wasm32-unknown-unknown`, the committed `Cargo.lock`,
and **wasm-bindgen 0.2.130** for both the Rust dependency and CLI. Install tools
only into a chosen scratch directory, for example:

```sh
rustup target add --toolchain 1.95.0 wasm32-unknown-unknown
cargo +1.95.0 install wasm-bindgen-cli --version 0.2.130 --locked -j 2 --root "$TMPDIR/tools"
export WASM_BINDGEN="$TMPDIR/tools/bin/wasm-bindgen"
export CARGO_TARGET_DIR="$TMPDIR/target"
export WASM_CONTRACT_DIR=/path/to/authoritative/contracts
bash scripts/build-wasm.sh "$TMPDIR/wasm-candidate"
bash scripts/check-wasm.sh "$TMPDIR/wasm-candidate"
```

The repository stays on `stable`; only the WASM build selects Rust 1.95.0.
The output directory must be new. The build fetches the lockfile, uses the pinned tool versions,
`--locked`, release optimization and a 64 MiB linear-memory maximum, and remaps
the cargo home and the checkout to fixed names, so the bytes do not depend on
where a machine keeps them. The host toolchain still decides them: a build on
another host triple differs in the standard library's symbol hashes. It emits
separate `nodejs` CommonJS and `web` ES module packages, declarations, the MIT
notice, the dependencies' license notices and `receipt.json`. Both packages are
private; there is no publication command.
Generation uses bindgen's documented [deployment targets](https://wasm-bindgen.github.io/wasm-bindgen/reference/deployment.html).
The receipt binds exact source files, Cargo.lock, toolchain, the authoritative
request/response/pin files, and every generated glue/WASM/package file. Missing,
extra, altered or mismatched files fail closed. Consumers must trust the receipt
from their artifact supplier; hashes are integrity checks, not signatures.
Artifacts are scratch build results, never committed binaries.

## Ownership and use

Node consumers load the generated package's `index.js` and call
`request_json(new TextEncoder().encode(JSON.stringify(request)))`. The result is
an independent owned `Uint8Array` of UTF-8 JSON. Decode it with `TextDecoder`
and parse the JSON. Inputs must be `Uint8Array`; JavaScript API misuse throws
`TypeError`. Wire errors are JSON, with `abi_version`, `schema_version`, `ok:false`
and structured `error:{code,message,path,stage}`. Each request explicitly uses
integer `abi_version:1`, `schema_version:1`, and an `op`.

For web output, import the default initializer and `request_json` from `index.js`,
await initialization, then call the same bytes API. Serve the glue and its paired
`logifos_bg.wasm` together. There is no filesystem or Node import in this entry.
The Node acceptance checks also initialize the web module from supplied bytes;
that checks the recipe, and does **not** qualify a browser.

Bindgen copies input and frees temporary Rust allocations after each call. It
copies returned bytes into JavaScript and frees their Rust storage. No explicit
free function is needed in JavaScript. Oversized input is refused by the package
entry before bindgen copies the complete caller buffer; the shared Rust facade
produces that refusal from a bounded probe. Do not call raw glue as a public API.
No options, source bytes or font resources survive a call. A successful reply
never implies a renderer is available; inspect `implemented_operations`.

Unexpected panics and allocation exhaustion trap/abort rather than unwind across
WASM. Discard a trapped instance and initialize a fresh one; no JSON allocation
or instance recovery is promised after exhaustion. Ordinary malformed requests
and configured limit refusals return JSON and allow immediate reuse.

## Budget qualification

Transport limits as `negotiate` reports them: 8 MiB complete request, 64 KiB
UTF-8 source, 32 JSON container levels, 4 MiB decoded font bytes per font and
in total, 16 font resources and 1 MiB complete response. Native uses the same
ceilings. Callers may lower limits, never raise them. A response too small to
hold an envelope returns a minimal `RESOURCE_LIMIT` envelope bounded by the hard
response ceiling; no partial success is emitted. Tree and glyph ceilings keep
the wire contract's 100,000 nodes, 100,000 glyphs and tree depth 128; these are
not measured renderer budgets and cannot qualify unimplemented operations.

The Node checks measure the exact request, source and font boundaries, nesting,
malformed UTF-8 and JSON, duplicate keys, caller reductions, refusal and
recovery, independent reply ownership, and warmed linear-memory growth over 64
repeated worst-case transport cycles: an 8 MiB request at the limit, a 64 KiB
source and a 4 MiB font each time. One check renders a parsed model through a
real face when `WASM_TEST_FONT` names a font file; the other font checks test
supplied byte identity only, not usable font files, outlines or MATH data. On
the Linux runner of the `WASM` workflow (Node 24.22.3) and on macOS (Node
24.14.0), the warmed instance held 25,427,968 bytes of linear memory, unchanged
after 64 reuse cycles. The checks print the limits and the memory and Node
measurements for each tested candidate. These observations qualify the
transport budget only: rendering and browser resource or performance budgets
require their own measurements. The request budget is qualified against the
memory ceiling: the decoder's value budget refuses a request whose decoded
JSON would outgrow the 64 MiB linear memory with a typed `RESOURCE_LIMIT`
before the allocation, and the transport test checks the instance keeps
answering afterwards (#163).
The checker also compares native wire results and rejects tampered receipts.
