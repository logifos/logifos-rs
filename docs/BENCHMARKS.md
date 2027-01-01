# Benchmarks

Head-to-head render timing of logifos against the reference renderers over
the shared reference corpora, and the pipeline's own criterion target. The
harness, its pins and every dated receipt live in
[`benchmarks/published/`](../benchmarks/published/); this page publishes the current
tables. Losses are published with the same prominence as wins: a table that
only shows victories is marketing, not measurement. Visual conformance —
pixel agreement of the rendered SVGs against MathJax 4 — has its own page,
[`docs/CONFORMANCE.md`](CONFORMANCE.md), from the same harness
(`benchmarks/published/conformance.mjs`).

## Methodology

- **Shared corpus.** Every engine renders byte-identical documents: the
  reference corpora's MathML cases, each file's hash checked against its
  manifest. KaTeX typesets LaTeX, so it runs on its own corpus's strings;
  logifos reads LaTeX through plurimath's conversion boundary (rs#211, the
  #94 workstream).
- **Native runners.** logifos through the Rust facade, MathJax 4.1.3 and
  KaTeX 0.19.1 in Node.
- **Full-consumption proof before timing.** A document is timed only after
  one full render succeeded; a refusal is counted, never dropped from the
  denominator.
- **min-of-N per document.** N = 15 for the native and MathJax timings, N = 3
  for the facade timings, because each facade request pays the font (below).
- **logifos is measured twice.** *Facade*: a `parse` request plus a `render`
  request, the shape a runtime pays, which decodes and hashes the font on
  every request (the 2026-12-07 receipt predates the content-addressed face
  cache, rs#153, which removed the per-request face parse). *Native*: the
  same render through the native stages with the font loaded once
  beforehand. MathJax loads its fonts at startup.
- **The LaTeX column.** On the LaTeX corpus logifos's number is the
  plurimath conversion (`plurimath`, LaTeX) followed by the native
  stages with the font loaded once, the end-to-end path the corpus's LaTeX
  kind grades; the facade's `parse` op takes MathML, so that corpus has no
  facade boundary leg.
- **Receipts are dated and immutable.** New hardware or engine versions
  produce new receipts; old ones are never overwritten.

## Render timing, MathML corpora (2026-12-20, darwin arm64)

Min-of-15, after one full render proved consumption. Mean / median µs per
document on the shared set (the cases every engine rendered).
[The receipt](../benchmarks/published/results/2026-12-20-render.md). The run
shared a loaded host (load average about 40 to 120 on 10 cores) and is
measured after the conversion boundary (rs#211) and the face cache
(rs#153): every engine's absolute times run above the 2026-12-07 receipt's,
and the shared sets are larger because the boundary renders documents
logifos refused at that receipt. Read the ratios, not the absolutes.

| corpus | shared | logifos native | MathJax | logifos / MathJax, mean | logifos / MathJax, median |
| --- | --- | --- | --- | --- | --- |
| jeuclid | 1 | 370 / 370 µs | 179 / 179 µs | 2.07 | 2.07 |
| lasem | 374 | 760 / 332 µs | 494 / 291 µs | 1.54 | 1.14 |
| mathjax-test | 2,068 | 240 / 95 µs | 191 / 116 µs | 1.26 | 0.82 |
| plurimath-testsuite | 1,748 | 226 / 163 µs | 187 / 139 µs | 1.21 | 1.17 |
| webkit-mathml | 2,786 | 94 / 50 µs | 85 / 46 µs | 1.10 | 1.09 |

With the font kept loaded, logifos's median is below MathJax's on
mathjax-test (0.82 of it) and above on plurimath-testsuite (1.17), lasem
(1.14) and webkit-mathml (1.09), and 2.07 on JEuclid's single shared
document; its mean is above MathJax's on every corpus (1.10 to 1.54, 2.07
on JEuclid). logifos's slowest shared documents are slower (a 19.2 ms
maximum against 9.3 ms on lasem; 17.7 ms against 9.3 ms on mathjax-test),
which is where the native render's tail lives. The 2026-12-07 receipt on a
quieter host had logifos below MathJax's median on every shared corpus
(0.70 to 0.89): part of the shift is the larger shared set (the newly
rendered documents are the heavier ones) and part the loaded host.

**Refusals, published with the timings.** Of each corpus's documents, logifos
refused: lasem 21 of 422, mathjax-test 96 of 2,254, plurimath-testsuite
114 of 2,112, webkit-mathml 348 of 4,029, and 3 of JEuclid's 4; MathJax
refused 38, 154, 322, 1,099 and 3. The native stages refused no case after
the boundary rendered it (0, from 111 at 2026-12-07). The refusals are
typed (the scoreboard in `corpus/reference/report.json` names each
category). At the last regrade (2026-12-19, plurimath-rs 0.1.1) the
scoreboard stands at 16,837 pass, 1,317 typed refusals and 0 failures: 697
grading-face `MISSING_GLYPH` and 620 plurimath conversion refusals (314
parse errors, 298 incomplete XML translations and 4 invalid UTF-8 documents
at the parse stage; 4 conversion parse errors over the pre-converted
export). The ownership map for the refusal classes and the documented path
to closing each is [docs/REFUSALS.md](REFUSALS.md) (rs#237).

## LaTeX: logifos against KaTeX (2026-12-20)

KaTeX 0.19.1 typesets 121 of its corpus's 128 LaTeX strings: mean 132.7 µs,
median 92.0 µs per document (2026-12-07: 114.6 / 79.5 µs, the same corpus
on a quieter host). logifos converts the strings through plurimath's facade
(plurimath-rs 0.1.1) and renders them through the native stages with the
font loaded once: 125 of 128 rendered (2 source parse errors and the
Unicode case's missing glyph are the refusals), mean 124 ms, median 100 ms
— about 950 times KaTeX's mean on the 118-document shared set. The
conversion is the cost, not the engine: `x + 1` renders through the native
stages in 64 µs but converts in 75 ms. latexmath-rs 0.1.1's
`Parser::parse_legacy_with_decimal` ignores the parser it was called on and
builds a fresh `Parser` inside its big-stack worker on every parse,
re-reading its 7.7 MB grammar artifact (`artifacts/latex.json`) and
verifying its checksum each call; the fix is to reuse the loaded grammar
across calls. Over the pre-converted wire export (`katex-wire`, re-derived
at 0.1.1: 126 converted, 2 refused at conversion) logifos renders 115 on
Cambria Math and 125 on STIX Two Math.

## The facade's per-request font cost (2026-12-07)

Through the facade, every formula costs about 26 ms whatever the corpus
(mean 26.0 to 26.8 ms; the smallest minimum 24.8 ms), against a native render
of 41 to 421 µs: two orders of magnitude, and the render is not what is paid.
The facade builds a font provider from the request's bytes on every render -
the base64 decode of about 1.1 MB of text for STIX Two Math, the SHA-256 over
the 838 KB, then the face's table parse. The stateless boundary is a recorded
design property; the lever chosen since is a content-addressed face cache
inside the facade (rs#153), keyed by the
`(sha256, face_index)` the request already proved against its own bytes: the
face parse happens once per content, and the throughput example's boundary
render falls from 26.2-27.1 ms to 11.6-12.2 ms (the remainder is the
per-request decode and hash the wire's shape requires). The 2026-12-20
receipt measures the cached facade: 13.1 to 18.8 ms per document for the
parse and render requests together (shared means, on the loaded host).

## The batch op (rs#235)

The `batch` op runs many `parse` and `render` items in one request under one
shared options block: the font resources are decoded and hash-verified once
and the resolved faces serve every render item. The `throughput` example's
batch leg measures a 1-in-20 sample of the reference MathML corpora (442
documents, 411 boundary-rendered; chunks of at most 64 items, one font set
per chunk; loaded host, load average ~82): **4.95 ms per document** (parse
0.37 ms, render 4.58 ms) against **132.8 ms per document** for the
single-request parse and render legs of the same run — 26.8x lower. The
loaded host inflates both columns about tenfold against the 2026-12-20
receipt's 13.1-18.8 ms.

## The pipeline bench

`cargo bench -p logifos --bench pipeline` times each stage over six
construct families and the facade's boundary end to end; CI keeps a criterion
baseline per commit and the docs dashboard publishes the reports. One local
run (release, medians):

| shape | parse | transform | write | wire encode | wire decode | layout | emit | facade parse | facade render |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| row | 1.0 µs | 0.9 µs | 0.9 µs | 5.4 µs | 1.6 µs | 2.4 µs | 4.6 µs | 18.1 µs | 41.3 µs |
| fraction | 1.8 µs | 2.0 µs | 1.9 µs | 26.5 µs | 4.0 µs | 4.4 µs | 8.0 µs | 49.3 µs | 57.1 µs |
| scripts | 1.1 µs | 1.2 µs | 1.2 µs | 11.2 µs | 2.4 µs | 3.1 µs | 6.1 µs | 27.2 µs | 44.5 µs |
| radical | 1.3 µs | 1.4 µs | 1.3 µs | 17.0 µs | 3.0 µs | 4.1 µs | 8.9 µs | 34.6 µs | 50.0 µs |
| table 5x5 | 28.5 µs | 33.4 µs | 26.5 µs | 426.2 µs | 59.9 µs | 74.0 µs | 126.1 µs | 689.0 µs | 438.0 µs |
| stack | 2.2 µs | 1.5 µs | 2.3 µs | 37.6 µs | 11.2 µs | 4.7 µs | 11.1 µs | 66.9 µs | 69.1 µs |

The wire encode is the heaviest stage by far (426 µs for the table against
74 µs of layout and 126 µs of emission, seven times its own decode): it
builds `serde_json::Value` trees with fresh strings for every node.

## Running

```sh
cargo bench -p logifos --bench pipeline            # the stage timings
node benchmarks/published/bench.mjs                            # a dated head-to-head receipt
```

The head-to-head run needs the fetched corpora and fonts, MathJax's canon
environment (`scripts/fetch-canon-mathjax.sh`) and the driver's dependencies
(`cd benchmarks/published && npm ci`); see the harness README.
