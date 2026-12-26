# Visual conformance: pixel agreement against MathJax 4

Of the MathML documents both engines render, how many produce the same ink?
This page publishes the dated receipts of that measurement, per corpus per
grading font — the conformance number competitors do not publish. The harness
is [`benchmarks/sota/conformance.mjs`](../benchmarks/sota/conformance.mjs);
every dated receipt lives in
[`benchmarks/sota/results/`](../benchmarks/sota/results/) (`*-conformance.json`
and `.md`); this page carries the current tables. Refusals of either engine
stay in the denominator: losses as prominent as wins, like the timing
receipts in [`docs/BENCHMARKS.md`](BENCHMARKS.md).

## Methodology

- **Shared corpus.** The fetched reference corpora's MathML cases
  (`corpus/reference/<corpus>/manifest.json`, every input file's hash
  checked against its manifest). For each case, logifos's render is the
  canon artifact under `corpus/canon/logifos/<font>/` (the engine's native
  stages with that grading font) and MathJax's is
  `corpus/canon/mathjax/` (`scripts/render-canon-mathjax.mjs`, pinned
  MathJax 4.1.3; an `.error` sidecar is MathJax's refusal). logifos writes an
  artifact only for a case it rendered.
- **Two MathJax renders.** MathJax is rendered with its own fonts
  (`mathjax-newcm`) beside every logifos face — the engines as issued — and
  with the **STIX Two Math** font package (`mathjax-stix2`,
  `scripts/render-canon-mathjax.mjs --font mathjax-stix2` into
  `corpus/canon/mathjax-stix2/`) beside the `stix-two-math` rows: the same
  glyph outlines as logifos's STIX Two Math grading face, which isolates the
  layout from the glyph design. The own-font rows compare different outlines
  and advances, so their agreement is a floor, not a layout verdict.
- **One rasterizer, one scale.** Both SVGs are rasterized with the pinned
  `@resvg/resvg-js` at 72 px/em: logifos's corpus layout is 18 px/em (its
  viewBox is in CSS pixels, so ×4), MathJax's viewBox is 1000 units/em.
- **Aligned at the viewBox origin.** Each SVG is sized from its viewBox
  with the viewBox origin at the bitmap's (0, 0): the two bounding boxes are
  compared from their top-left corners.
- **Ink agreement.** Ink is an alpha above 8. A pixel of one mask with no
  ink in the other's 1 px dilation is a disagreement, so sub-pixel placement
  does not count. Agreement = 1 − disagreeing / union ink; the bands are
  documents at or above 99 % and 95 % agreement and below. The medians
  (ink difference, size ratio, width and height ratios) are over the
  compared documents of the corpus and font.
- **Not compared, counted.** A document MathJax lays out on several lines
  (one top-level `<svg>` per line when its line breaking fires) cannot be
  aligned against the engine's single SVG and is counted as rendered, not
  compared; likewise a document whose raster would exceed 64 million pixels
  (the corpora carry pathological cases: a crashtest with a 179-million-unit
  viewBox, the 1000-element torture test). Both classes stay in the
  documents and refusal counts.
- **Ratios.** Byte-size ratio is the SVG artifact length (logifos /
  MathJax); width and height ratios are the rasters' pixel extents
  (logifos / MathJax).

## The 2026-12-26 receipt (darwin arm64, logifos 0.1.2, MathJax 4.1.3)

| corpus | logifos font | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 4.4249 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 5.6333 | 1 | 1 | 3, 3 |
| jeuclid | cambria-math | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 3.7411 | 0.9888 | 1.0154 | 3, 3 |
| lasem | stix-two-math | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.895 | 3.0492 | 0.9692 | 0.9306 | 15, 38 |
| lasem | stix-two-math | STIX Two (same face) | 422 | 379 | 67 | 0 | 17 | 0 | 295 | 0.8773 | 3.9206 | 1.0016 | 0.9656 | 15, 39 |
| lasem | cambria-math | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8932 | 3.2424 | 1 | 0.9313 | 19, 38 |
| mathjax | stix-two-math | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.9033 | 2.0017 | 0.9309 | 0.7975 | 89, 154 |
| mathjax | stix-two-math | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 283 | 13 | 1643 | 0.8915 | 2.4251 | 0.97 | 0.8171 | 89, 150 |
| mathjax | cambria-math | own (NewCM) | 2254 | 2017 | 126 | 5 | 0 | 0 | 1886 | 0.9074 | 2.2883 | 0.9343 | 0.7647 | 166, 154 |
| plurimath-testsuite | stix-two-math | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 1692 | 0.7164 | 2.3342 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 287 | 14 | 1391 | 0.6191 | 3.065 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.7339 | 2.4372 | 0.9758 | 0.9904 | 121, 322 |
| webkit-mathml | stix-two-math | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 8 | 2679 | 0.9252 | 2.0507 | 0.8776 | 0.8198 | 347, 1099 |
| webkit-mathml | stix-two-math | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 557 | 58 | 2244 | 0.6904 | 2.3357 | 0.9836 | 1 | 347, 814 |
| webkit-mathml | cambria-math | own (NewCM) | 4029 | 2727 | 91 | 0 | 0 | 1 | 2635 | 0.9055 | 2.0734 | 0.8837 | 0.8889 | 408, 1099 |
| **total, MathJax own fonts** | | | 17642 | 13850 | 690 | 10 | 0 | 13 | 13137 | 0.8424 | 2.2363 | 0.9302 | 0.9266 | 1285, 3232 |
| **total, MathJax STIX Two** | | | 8821 | 7162 | 354 | 5 | 1145 | 85 | 5573 | 0.7903 | 2.6394 | 0.9917 | 1 | 568, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. 1,145 of the 7,162 compared documents reach 99 % ink agreement
(85 more 95 %), and the medians of the width and height ratios are 0.992 and
1.000 — the two engines size the same formula almost identically. The
remaining documents disagree because the engines place the same glyphs
differently: spacing and padding defaults differ (a display-style fraction of
two digits is 0.93 em wide in MathJax against 0.5 em in logifos at 72 px/em;
MathJax's canon render converts the `<math>` element in inline mode while
logifos lays out the same source in display style). A 1 px disagreement
cascades: one misplaced operator shifts every glyph after it. The bands are
therefore a strict pixel reading, not a typographic verdict; agreement is
highest on the WebKit and MathJax corpora (557 and 283 documents at ≥ 99 %)
and on single-structure documents (the one JEuclid pair agrees exactly).

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): no document reaches 99 % agreement
and the median ink difference is 0.84 — what the engines-as-issued differ by.

logifos's SVGs are larger: the median byte ratio is 2.2 on the own-font rows
and 2.6 on the STIX Two rows (up to 4–6 on the smallest corpora) — one
`<path>` per glyph against MathJax's glyph cache of `<defs>` and `<use>`.

[The receipt](../benchmarks/sota/results/2026-12-26-conformance.md) ·
[`benchmarks/sota/README.md`](../benchmarks/sota/README.md)

