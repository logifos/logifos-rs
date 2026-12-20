# Render timing, head to head

Dated receipts of logifos's render time against the reference renderers,
over the fetched reference corpora, with one methodology. The receipts
publish losses with the same prominence as wins: a table that only shows
victories is marketing, not measurement. `docs/BENCHMARKS.md` carries the
current tables; `results/` carries every receipt.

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

## Layout

- `bench.mjs` - the driver: selects the cases, builds and runs the logifos
  timer, runs MathJax and KaTeX, writes the receipt.
- `receipt.mjs` - the receipt's Markdown from its JSON (the driver uses it;
  `node benchmarks/sota/receipt.mjs results/<name>.json` renders a kept
  receipt again).
- `package.json` - the driver's own pins (`katex`, `yaml`); MathJax comes
  from the canon environment `corpus/canon/mathjax-env` at the version
  `corpus/canon/mathjax.json` pins.
- `../../crates/logifos-facade/examples/throughput.rs` - the logifos timer:
  one JSON line per case, a refusal where the boundary refuses one.
- `results/` - dated receipts, JSON and Markdown.

## Running

```sh
# once: the corpora, the fonts and MathJax's environment
./scripts/fetch-reference-corpus.sh
./scripts/fetch-canon-mathjax.sh
# once: the driver's dependencies
(cd benchmarks/sota && npm ci)

# every corpus, MathJax and KaTeX, a dated receipt
node benchmarks/sota/bench.mjs

# one corpus, fewer runs, a named receipt
node benchmarks/sota/bench.mjs --only lasem --runs 5 --out results/trial
```

The logifos timer builds in release (`cargo build --release -p logifos-facade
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
