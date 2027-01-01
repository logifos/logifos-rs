# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What logifos-rs is

A Rust workspace rendering math formulas to deterministic SVG. The central model is the Plurimath Formula model (the `{class, fields}` source contract of plurimath-rs), mirrored as a typed Rust tree in `logifos-model`. **The engine never handles math syntax (rs#211)**: parsing and writing MathML/LaTeX/AsciiMath belong to plurimath — `logifos` converts through `plurimath-facade` and consumes its Formula model. `logifos-layout` lowers Formula into a box tree; `logifos-svg` emits deterministic SVG. Fonts and the OpenType MATH table come through Fontisan; PNG is out of scope (a PNG request refuses UNSUPPORTED_OUTPUT). Clean-room: no Lasem code and no Lasem relation. Read `docs/PLAN.adoc` for the phased architecture and the recorded decisions; the workspace `../CLAUDE.md` carries the cross-repo lockstep rules.

## Commands

The machine is shared and memory-constrained: **one cargo at a time**, always `-j 1` and `CARGO_INCREMENTAL=0`, and no full local suite when CI runs it. CI is the gate.

```bash
cargo fmt --all && cargo fmt --all -- --check
typos --config typos.toml --hidden .
RUSTFLAGS="-D warnings" cargo clippy --all-targets -j 1        # plain cargo test does not lint test targets
cargo run --locked -j 1 -p logifos-cli -- render formula.mathml -o formula.svg --font corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf   # the CLI (docs/CLI.md): render, batch, verify, typed refusals, exit 3 on refusal
cargo run --locked -j 1 -p logifos-cli -- verify formula.svg formula.receipt.json   # recompute the digest against the receipt: 0 match, 4 mismatch, 1 usage/malformed
CARGO_INCREMENTAL=0 cargo test --locked -j 1 -p <crate>        # one crate
CARGO_INCREMENTAL=0 cargo test --locked -j 1 -p logifos --test render   # one integration test file
cargo test -p logifos-corpus --test coverage_audit -- --ignored --nocapture    # glyph audit probe (writes target/missing-glyph-audit.txt)
cargo run --release -p logifos --example path_consistency   # native stages against the facade, SVG per corpus case; ranks the tokens the wire changed (needs the corpora and STIX Two Math fetched)
cargo run --release -p logifos-corpus -- --reference > corpus/reference/report.json   # the scoreboard snapshot; refresh it in its own PR after a rendering change
python3 scripts/refusal-list.py   # docs/REFUSALS.json and the refusal table in docs/REFUSALS.md from the scoreboard; --check fails when stale
cargo run -p logifos-corpus -- --canon <renderer>   # the canon comparison (#27); then node scripts/build-canon-review.mjs for the review set under corpus/canon/review/
python3 scripts/export-formula-wire.py --facade <libplurimath_facade> --plurimath-rs <checkout> --out corpus/reference/katex-wire   # the plurimath export (#94), then logifos-corpus on its manifest and the wire_census example over it
cargo run --release -p logifos-corpus --example reference_census   # ranks the wire gaps over the fetched reference corpora's converted models (rs#214)
LOGIFOS_FUZZ_ITERATIONS=60000 CARGO_INCREMENTAL=0 cargo test --locked -j 1 -p logifos --test fuzz_gate    # a sustained fuzz run (CI keeps 512 mutations per seed family)
cargo bench --locked -j 1 -p logifos --bench pipeline   # the criterion target; CI keeps a baseline per commit
node benchmarks/published/bench.mjs   # the head-to-head timing receipt (docs/BENCHMARKS.md); needs the canon MathJax environment and benchmarks/published/node_modules
node benchmarks/published/conformance.mjs   # the visual conformance receipt (docs/CONFORMANCE.md); needs fresh canon artifacts: cargo run --release -p logifos-corpus -- --canon mathjax, node scripts/render-canon-mathjax.mjs, and benchmarks/published/node_modules
bash scripts/build-wasm.sh "$TMPDIR/logifos-wasm" && WASM_TEST_FONT="$PWD/corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf" bash scripts/check-wasm.sh "$TMPDIR/logifos-wasm"   # the WASM artifact, its receipt and its transport test: Rust 1.95.0 from rustup, wasm-bindgen 0.2.130, and CARGO_TARGET_DIR, WASM_CONTRACT_DIR and WASM_BINDGEN set (crates/logifos-wasm/README.md); here also RUSTC="$(rustup which --toolchain 1.95.0 rustc)" because Homebrew's rustc shadows rustup's
(cd bindings/go && LOGIFOS_LIBRARY_PATH=$PWD/../../target/debug/liblogifos_ffi.dylib go test ./...)   # the Go binding against a built logifos-ffi cdylib; rendering tests skip without LOGIFOS_TEST_FONT (docs/BINDINGS.md)
(cd bindings/dotnet && LOGIFOS_LIBRARY_PATH=$PWD/../../target/debug/liblogifos_ffi.dylib dotnet test Logifos.sln)   # the .NET binding; same environment, .NET 8 SDK
```

CI checks: `gh api repos/logifos/logifos-rs/commits/<sha>/check-runs`. "Spell Check" is a known `jwt:expired` infra flake; "Format and Lint" failures are real. The `WASM` workflow runs the two WASM scripts on pull requests that touch the WASM path and on main. The `Bindings` workflow builds `logifos-ffi --release`, fetches the pinned grading face and runs the Go and .NET suites on Linux and macOS.

## Crates

- `logifos-model`: the typed Formula tree, presentation hints (`PresentationStyle`), the speech narrator (`speech.rs`: one annotated reading rendered by `narrate` as plain words and by `ssml` with `<break>` at operator boundaries and `<mark>` per node path, rs#236/rs#265), and the wire model (`wire.rs`: encode/decode against `FORMULA_CONTRACT`; nothing is dropped silently, unsupported shapes refuse typed).
- `logifos-json`: bounded JSON decoding (depth and size bounds in one place).
- `logifos-layout`: Formula to a box tree (rows, scripts, fractions, radicals, tables, stacks, menclose, mpadded), with Fontisan metrics and the OpenType MATH table.
- `logifos-svg`: byte-stable SVG emission (fixed ordering, no timestamps).
- `logifos`: the single entry for every runtime: a JSON request boundary with ops `negotiate`, `parse`, `transform`, `render`, `batch` (`src/wire.rs`), versioned through `contracts/*.schema.json` and `contracts/pins.json`, and the typed Rust entry `logifos::api` (`src/api.rs`: `negotiate`, `parse`, `render`, `render_mathml`, `render_latex`, `batch`; serde-derived request/response types, the 21-code `ErrorCode`, `Stage`, `Failure`, `ApiError`, `Limits`, `Capabilities`, `BatchResult`/`BatchOutcome`). Every `render` result carries a `receipt` beside the `svg` (rs#267: `svg_sha256`, `engine_version`, the faces drawn on with their proven hashes, the contract identity), typed as `SvgResult::receipt`. `parse` and the alternative-text writers delegate to `plurimath-facade` (the conversion is plurimath's; rs#211). The boundary never panics; it refuses with typed errors (code, path, stage). The crate is `rlib` only (`crate-type = ["rlib"]`, rs#257); the real C ABI is `logifos-ffi`.
- `logifos-ffi`: the C ABI over the facade; `src/ruby.rs` is the magnus module (`Logifos::Native`) behind the `ruby` feature, consumed by logifos-ruby's MRI extension, and `src/python.rs` is the pyo3 module behind the `python` feature (`python-extension` adds `pyo3/extension-module`), consumed by logifos-py's native crate.
- `logifos-wasm`: the WASM entry.
- `logifos-corpus`: grading over the reference corpora (`corpus/reference/sources.json`, `report.json`) and the conformance snapshot `tests/conformance-report.json`. A case's `input_kind` selects its entry into the pipeline: `mathml` and `latex` convert through plurimath's facade and enter at the wire, `bootstrap-request` sends a facade envelope verbatim, `formula_wire` carries a pre-converted Formula wire model with its contract and enters at layout, `conversion_refused` records the converter's refusal at a `conversion` stage (`scripts/export-formula-wire.py` derives both from a fetched corpus through plurimath's native facade; the `wire_census` example counts the wire's gaps over the export, and `reference_census` ranks them over the fetched reference corpora's converted models).

`deny.toml` audits with `all-features = true`, so the `ruby` feature's magnus and rb-sys build chain (clang-sys, libloading, bindgen) is in the license and advisory graph even though it is build-only.

Go and .NET bindings over the C ABI: `bindings/go` (cgo `dlopen`) and `bindings/dotnet` (`NativeLibrary`) are typed clients of the same versioned facade (`docs/BINDINGS.md`); `.github/workflows/bindings.yml` builds `logifos-ffi --release`, fetches the pinned grading face and runs both suites on Linux and macOS.

## Conventions

- Every runtime enters through `logifos`'s JSON boundary; every request carries its options, and every refusal is typed with a code, a JSON path and a stage.
- The conversion boundary is plurimath's: a source converts through `plurimath-facade` into the Formula wire; the corpus pipeline grades the engine's own stages (parse → transform → layout → emit), not plurimath's writer.
- A rendering change supersedes the pinned outcomes: update the committed snapshots deliberately in the engine PR, and leave `logifos-testsuite`'s desired-render regeneration to the owner.
- Record user-visible changes under Unreleased in `CHANGELOG.md` (CONTRIBUTING asks for it).
- License MIT; authors Ribose Inc. PR bodies go through `--body-file`; never commit to or push main, never merge, never push tags.

`logifos-cli`: the `logifos` command line (`[[bin]] logifos`, `publish = false`) over `logifos::api` — `render`, `batch` and `verify` with the wire's fonts and options (`--explorer`, `--alt-text speech-ssml`), typed refusals on standard error, exit 3 on refusal, 4 on a document that does not match its receipt (`docs/CLI.md`; CI's `CLI Smoke` job).
