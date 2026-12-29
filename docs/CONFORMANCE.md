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
- **The mathjax-profile canon.** `logifos-corpus --canon mathjax --profile
  mathjax` renders the same cases under `design.profile: "mathjax"` into
  `corpus/canon/logifos-mathjax/<font>/`, laying each document out in
  MathJax's display convention — inline unless the root asks for
  `display="block"` / `displaystyle="true"` or wraps its content in a
  top-level `mstyle displaystyle="true"` — with the profile's TeX spacing,
  fraction parameters, MathJax's STIX Two italic corrections and
  `<defs>`/`<use>` glyph reuse. The harness adds a
  `mathjax` row beside the default row wherever that directory exists.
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
- **Below-99 % by construct.** The receipt's `breakdown` (rs#317) attributes
  every compared document to the MathML element names its corpus source
  uses (a document can use several) and to its leading construct (the
  outermost first element after `<math>` and `<mrow>`), reporting the
  documents, how many fall below 99 % and 95 % agreement, and the below-99 %
  share; the Markdown lists the top constructs per variant.

## The 2026-12-29 logifos 0.1.9 receipt (darwin arm64, logifos 0.1.9, MathJax 4.1.3)

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 4.4249 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 5.6333 | 1 | 1 | 3, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 2.8954 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 3.6862 | 1 | 1 | 3, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 3.7411 | 0.9888 | 1.0154 | 3, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 3.057 | 0.9888 | 1.0154 | 3, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8923 | 3.0492 | 0.9722 | 0.9306 | 15, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 379 | 67 | 0 | 17 | 0 | 295 | 0.8759 | 3.9206 | 1.0018 | 0.9686 | 15, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8065 | 2.3529 | 0.9667 | 0.9306 | 15, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 379 | 67 | 0 | 52 | 1 | 259 | 0.7835 | 3.0228 | 1 | 0.9855 | 15, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8931 | 3.2471 | 1 | 0.9313 | 19, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8414 | 2.4434 | 0.9707 | 0.9171 | 19, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.9003 | 2.0017 | 0.943 | 0.8007 | 89, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 283 | 15 | 1641 | 0.8886 | 2.4251 | 0.9885 | 0.8171 | 89, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2069 | 128 | 5 | 2 | 4 | 1930 | 0.8733 | 1.8514 | 0.9429 | 0.8283 | 89, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 403 | 8 | 1528 | 0.8497 | 2.2197 | 1 | 0.8481 | 89, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1992 | 126 | 5 | 0 | 0 | 1861 | 0.9075 | 2.2727 | 0.9464 | 0.7647 | 191, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2017 | 126 | 5 | 0 | 2 | 1884 | 0.8692 | 1.7871 | 0.9268 | 0.8 | 166, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 1692 | 0.7098 | 2.3281 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 287 | 14 | 1391 | 0.6115 | 3.065 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 14 | 1678 | 0.6389 | 2.2834 | 0.9527 | 0.9833 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 574 | 14 | 1104 | 0.4201 | 3.002 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.7274 | 2.4237 | 0.9789 | 0.9894 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.6793 | 2.3211 | 0.9657 | 0.9444 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 8 | 2679 | 0.9252 | 2.0515 | 0.8769 | 0.8105 | 347, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 559 | 58 | 2242 | 0.6837 | 2.3336 | 0.982 | 0.9855 | 347, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 14 | 2673 | 0.917 | 2.2029 | 0.8776 | 0.8767 | 347, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 810 | 61 | 1988 | 0.4217 | 2.4631 | 1 | 1 | 347, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2727 | 91 | 0 | 0 | 1 | 2635 | 0.9046 | 2.0816 | 0.8837 | 0.8889 | 408, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2729 | 91 | 0 | 0 | 4 | 2634 | 0.9098 | 2.1807 | 0.8909 | 0.9118 | 406, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13825 | 690 | 10 | 0 | 13 | 13112 | 0.8364 | 2.2321 | 0.9314 | 0.9265 | 1310, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7162 | 354 | 5 | 1147 | 87 | 5569 | 0.7724 | 2.6394 | 0.9948 | 1 | 568, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13852 | 690 | 10 | 2 | 38 | 13112 | 0.7909 | 2.1734 | 0.9278 | 0.9304 | 1283, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7162 | 354 | 5 | 1840 | 84 | 4879 | 0.6223 | 2.6391 | 1 | 1 | 568, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. Without the profile (`logifos profile: default`), 1,147 of the
7,162 compared documents reach 99 % ink agreement (87 more at 95 %), and the
medians of the width and height ratios are 0.995 and 1.000. The remaining
documents disagree because the engines place the same glyphs differently:
spacing and padding defaults differ, and MathJax renders a plain `<math>`
inline in its TeX style while the conversion carries MathML Core's
`displaystyle: true`. A 1 px disagreement cascades: one misplaced operator
shifts every glyph after it.

The **`mathjax` profile rows** are the same documents rendered with
`profile: "mathjax"` and the source's display convention: the TeXBook
atom-class row spacing with MathJax's classes, MathJax's TeX fraction
parameters (the rule inset by `nulldelimiterspace` on each side), the
0.05 em script space, MathJax's STIX Two per-glyph italic corrections
carried inside each token's width (the integral family's face advance
already contains its ic), MathJax's script geometry (rs#295) and
`texprimestyle`, the large operators centred on the math axis and the
munder/mover/munderover limit gaps with the 0.75 ic skew (rs#296), the
radical geometry (rs#297: the surd stretch, MathJax's assembled surd
above the face's largest fixed variant with its `fullExt` height steps,
and the `getPQ`/`getRootDimens` clearances), and `<defs>`/`<use>` glyph
reuse. They raise the STIX Two same-face bands from 1,147 to 1,840 at
>= 99 % (the 95-99 % band narrows from 128 to 84 documents; 4,879 below),
put the median width and height ratios at 1.000 and 1.000, and cut the
median ink difference from 0.7724 to 0.6223; per corpus the >= 99 % band
moves 287 to 574 (plurimath-testsuite), 559 to 810 (webkit-mathml), 283 to
403 (mathjax), 17 to 52 (lasem) and 1 to 1 (jeuclid). The remaining
disagreements are the profile's other constructs — stretchy fences
(rs#298), tables (rs#299), accents (rs#300), enclosures and spacing
(rs#301) — and constructs outside the profile (`Int` limits, `mpadded`
relative lengths, `mstyle` sizes, error recovery, line breaking rs#286).

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): the median ink difference is 0.79
under the profile (0.84 without).

logifos's SVGs are larger: the median byte ratio is 2.17 on the own-font
rows and 2.64 on the STIX Two rows under the profile (2.23 and 2.64
without) — the 1/sqrt(2) script scale makes outline coordinates
non-terminating decimals the emitter writes in full precision; glyph reuse
shares identical outlines, while MathJax rounds its coordinates.

[The logifos 0.1.9 receipt](../benchmarks/sota/results/2026-12-29-conformance-4.md)
· [the logifos 0.1.7 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-3.md)
· [the logifos 0.1.6 receipt](../benchmarks/sota/results/2026-12-29-conformance-2.md)
· [the logifos 0.1.5 receipt](../benchmarks/sota/results/2026-12-29-conformance.md)
· [`benchmarks/sota/README.md`](../benchmarks/sota/README.md)
