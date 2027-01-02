# Render timing and visual conformance, head to head

Dated receipts of logifos's render time against the reference renderers,
over the fetched reference corpora, with one methodology, and of its
pixel-agreement against MathJax 4. The receipts publish losses with the same
prominence as wins: a table that only shows victories is marketing, not
measurement. `docs/BENCHMARKS.md` carries the current timing tables,
`docs/CONFORMANCE.md` the conformance tables; `results/` carries every
receipt.

## Methodology

- **Shared corpus.** Every engine renders byte-identical documents: the
  reference corpora's MathML cases (`corpus/reference/<corpus>/manifest.json`,
  each file's hash checked against its manifest). KaTeX typesets LaTeX, so it
  runs on its own corpus's LaTeX strings; logifos converts the same strings
  through plurimath's facade and renders them through the native stages.
- **Native runners.** Each engine runs from its canonical binding: logifos
  through the Rust facade, MathJax 4 and KaTeX in Node. No cross-language
  handicaps.
- **Full-consumption proof before timing.** A document is timed only after
  one full render succeeded: logifos's boundary must answer `ok` to both the
  parse and the render request, MathJax's `convert` and KaTeX's
  `renderToString` must return without throwing. A refusal is counted and
  listed, never dropped from the denominator.
- **min-of-N per document.** N = 15 for the native and MathJax timings, N = 3
  for the facade timings, because each facade request pays the font (below).
  The receipt names both counts.
- **logifos is measured twice.** The *facade* number is a `parse` request plus
  a `render` request over the facade: MathML in, the SVG document out, the
  shape a runtime pays. The facade decodes, hashes and parses the font on
  every request, so that cost is in the number. The *native* number is the
  same render through the native stages with the font loaded once beforehand,
  the way a host that keeps its fonts loaded pays it. MathJax loads its fonts
  at startup.
- **The LaTeX column.** On the LaTeX corpus logifos's number is the plurimath
  conversion (`plurimath-facade`, LaTeX) followed by the native stages with
  the font loaded once, the end-to-end path the corpus's LaTeX kind grades.
  The facade's `parse` op takes MathML, so that corpus has no facade boundary
  leg.
- **The shared set.** The engine columns are means and medians over the
  documents every engine rendered; refusals are counted per corpus.
- **Receipts are dated and immutable.** New hardware or engine versions
  produce new receipts; old ones are never overwritten.

## Visual conformance

`conformance.mjs` publishes the pixel-agreement receipt against MathJax 4: of
the MathML documents both engines rendered, how many produce the same ink
(rs#263). It pairs the canon artifacts the structural comparison uses —
logifos's renders under `corpus/canon/logifos/<font>/`, MathJax's under
`corpus/canon/mathjax/` (`render-canon-mathjax.mjs`; an `.error` file is
MathJax's refusal) — with each case's input hash checked against its
manifest. MathJax's SVG artifacts rely on its SVG stylesheet for table
frame and rule strokes; the canon script writes it beside each font's
artifacts as `mjx-stylesheet.css`, and the driver injects it into the
MathJax SVG for rasterization only (the byte-size ratio stays on the
emitted artifacts).

- **One rasterizer, one scale.** Both SVGs are rasterized with the pinned
  `@resvg/resvg-js` at 72 px/em: logifos's corpus layout is 18 px/em (its
  viewBox is in CSS pixels), MathJax's viewBox is 1000 units/em.
- **Aligned at the viewBox origin.** Each SVG is sized from its viewBox with
  the viewBox origin at the bitmap's (0, 0), so the two bounding boxes are
  compared from their top-left corners.
- **Ink agreement.** Ink is an alpha above 8. A pixel of one mask with no ink
  in the other's 1 px dilation is a disagreement, so sub-pixel placement
  does not count; agreement = 1 − disagreeing / union ink. The bands are
  documents at or above 99 % and 95 % agreement and below.
- **Both engines' refusals stay in the denominator**, and the byte-size,
  width and height ratios (logifos / MathJax) are reported beside the
  agreement.
- **Two MathJax renders.** MathJax is rendered with its own fonts
  (`mathjax-newcm`, `corpus/canon/mathjax/`) beside every logifos face, and
  with the STIX Two Math font package (`--font mathjax-stix2`,
  `corpus/canon/mathjax-stix2/`) beside the `stix-two-math` face — the same
  outlines as logifos's face, which isolates the layout from the glyph
  design. The own-font rows compare different faces, so their agreement is a
  floor.
- **The mathjax-profile rows.** `logifos-corpus --canon mathjax --profile
  mathjax` renders the same cases under `design.profile: "mathjax"` in
  MathJax's display convention into `corpus/canon/logifos-mathjax/<font>/`;
  the driver adds a `mathjax` profile row beside the default one wherever
  that directory exists (rs#284).
- **Below-99 % by construct.** The receipt's `breakdown` (rs#317) tallies
  the compared documents of each variant by the MathML elements their corpus
  sources use and by their leading construct (documents, below 99 %, below
  95 %, share below 99 %); the Markdown ranks the top constructs per
  variant.

`results/<date>-conformance.{json,md}` is the receipt; `docs/CONFORMANCE.md`
carries the current tables.

## Layout

- `bench.mjs` - the driver: selects the cases, builds and runs the logifos
  timer, runs MathJax and KaTeX, writes the receipt.
- `receipt.mjs` - the receipt's Markdown from its JSON (the driver uses it;
  `node benchmarks/published/receipt.mjs results/<name>.json` renders a kept
  receipt again).
- `conformance.mjs` - the visual conformance driver: pairs the canon
  artifacts, rasterizes both engines' SVGs, writes the receipt.
- `package.json` - the drivers' own pins (`@resvg/resvg-js`, `katex`,
  `yaml`); MathJax comes from the canon environment
  `corpus/canon/mathjax-env` at the version `corpus/canon/mathjax.json`
  pins.
- `../../crates/logifos/examples/throughput.rs` - the logifos timer:
  one JSON line per case, a refusal where the boundary refuses one.
- `results/` - dated receipts, JSON and Markdown.

## Running

```sh
# once: the corpora, the fonts and MathJax's environment
./scripts/fetch-reference-corpus.sh
./scripts/fetch-canon-mathjax.sh
# once: the drivers' dependencies
(cd benchmarks/published && npm ci)

# every corpus, MathJax and KaTeX, a dated receipt
node benchmarks/published/bench.mjs

# one corpus, fewer runs, a named receipt
node benchmarks/published/bench.mjs --only lasem --runs 5 --out results/trial

# the visual conformance receipt: the canon artifacts first
cargo run --release -p logifos-corpus -- --canon mathjax
node scripts/render-canon-mathjax.mjs
node scripts/render-canon-mathjax.mjs --font mathjax-stix2
node benchmarks/published/conformance.mjs
```

The logifos timer builds in release (`cargo build --release -p logifos
--example throughput`); the first run pays the build.

## Honesty clause

The first receipt (`results/2026-12-07-render.md`) shows two things at once.
With the font kept loaded, logifos renders the median shared document faster
than MathJax on every corpus (0.70 to 0.89 of MathJax's median time), and
carries a heavier tail (a 13.9 ms maximum against MathJax's 3.7 ms on
mathjax-test). Through the facade, a runtime that sends the font on every
request pays about 26 ms per formula for the font alone, two orders of
magnitude over the render itself. Both rows stand in the table; the second
is the workstream. The receipt also counts the documents the native stages
refuse after the facade rendered them.
