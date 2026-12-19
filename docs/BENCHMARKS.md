# Benchmarks

Head-to-head render timing of logifos against the reference renderers over
the shared reference corpora, and the pipeline's own criterion target. The
harness, its pins and every dated receipt live in
[`benchmarks/sota/`](../benchmarks/sota/); this page publishes the current
tables. Losses are published with the same prominence as wins: a table that
only shows victories is marketing, not measurement.

## Methodology

- **Shared corpus.** Every engine renders byte-identical documents: the
  reference corpora's MathML cases, each file's hash checked against its
  manifest. KaTeX typesets LaTeX, so it runs on its own corpus's strings;
  logifos reads LaTeX through plurimath's conversion boundary (rs#211, the
  #94 workstream — landed after this receipt).
- **Native runners.** logifos through the Rust facade, MathJax 4.1.3 and
  KaTeX 0.19.1 in Node.
- **Full-consumption proof before timing.** A document is timed only after
  one full render succeeded; a refusal is counted, never dropped from the
  denominator.
- **min-of-N per document.** N = 15 for the native and MathJax timings, N = 3
  for the facade timings, because each facade request pays the font (below).
- **logifos is measured twice.** *Facade*: a `parse` request plus a `render`
  request, the shape a runtime pays, which decodes and hashes the font on
  every request (the receipt predates the content-addressed face cache,
  rs#153, which removed the per-request face parse). *Native*: the same
  render through the native stages with the font loaded once beforehand.
  MathJax loads its fonts at startup.
- **Receipts are dated and immutable.** New hardware or engine versions
  produce new receipts; old ones are never overwritten.

## Render timing, MathML corpora (2026-12-07, darwin arm64)

Min-of-15, after one full render proved consumption. Mean / median µs per
document on the shared set (the cases every engine rendered).
[The receipt](../benchmarks/sota/results/2026-12-07-render.md). The receipt
is dated: measured at logifos 0.1.1, before the conversion boundary
(rs#211) and the face cache (rs#153).

| corpus | shared | logifos native | MathJax | logifos / MathJax, mean | logifos / MathJax, median |
| --- | --- | --- | --- | --- | --- |
| lasem | 179 | 302 / 165 µs | 260 / 185 µs | 1.16 | 0.89 |
| mathjax-test | 764 | 157 / 59 µs | 125 / 85 µs | 1.26 | 0.70 |
| plurimath-testsuite | 1,657 | 142 / 102 µs | 149 / 117 µs | 0.95 | 0.87 |
| webkit-mathml | 2,047 | 46 / 26 µs | 56 / 36 µs | 0.83 | 0.73 |

With the font kept loaded, logifos's median is below MathJax's on every
shared corpus (0.70 to 0.89 of it). Its mean is above MathJax's on lasem and
mathjax-test (1.16 and 1.26): logifos's slowest shared documents are slower
(a 13.9 ms maximum against MathJax's 3.7 ms on mathjax-test; 4.6 ms against
1.5 ms on lasem), which is where the native render's tail lives. JEuclid's
four corpus files were refused by logifos, so it has no shared row.

**Refusals, published with the timings.** Of each corpus's documents, logifos
refused: lasem 229 of 422, mathjax-test 1,328 of 2,254, plurimath-testsuite
212 of 2,112, webkit-mathml 1,271 of 4,029, and all 4 of JEuclid's files;
MathJax refused 38, 154, 322, 1,099 and 3. The refusals are typed (the
scoreboard in `corpus/reference/report.json` names each category). At the
last regrade (2026-12-19, engine `9390d0ce`) the scoreboard stands at 16,550
pass, 1,604 typed refusals and 0 failures: 678 grading-face `MISSING_GLYPH`
and 926 plurimath conversion refusals (492 parse errors, 298 incomplete XML
translations, 16 incomplete text translations and 4 invalid UTF-8 documents
at the parse stage; 84 conversion parse errors and 32 incomplete text
translations over the pre-converted export).

## LaTeX: KaTeX alone (2026-12-07)

KaTeX 0.19.1 typesets 121 of its corpus's 128 LaTeX strings: mean 114.6 µs,
median 79.5 µs per document (2026-12-07). The plurimath conversion boundary
has since landed (rs#211, the #94 workstream): over the LaTeX corpus logifos
converts and renders 28 of the 128 strings end to end (91 source parse
errors, 8 incomplete text translations and 1 grading-face missing glyph are
the refusals), and over the pre-converted wire export (`katex-wire`: 70 of
128 converted, 58 refused at conversion) it renders 68 on Cambria Math and
69 on STIX Two Math. A receipt with a logifos LaTeX timing column is the
next measured run.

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
per-request decode and hash the wire's shape requires).

## The pipeline bench

`cargo bench -p logifos-facade --bench pipeline` times each stage over six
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
cargo bench -p logifos-facade --bench pipeline            # the stage timings
node benchmarks/sota/bench.mjs                            # a dated head-to-head receipt
```

The head-to-head run needs the fetched corpora and fonts, MathJax's canon
environment (`scripts/fetch-canon-mathjax.sh`) and the driver's dependencies
(`cd benchmarks/sota && npm ci`); see the harness README.
