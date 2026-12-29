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

## The 2026-12-29 logifos 0.1.6 receipt (darwin arm64, logifos 0.1.6, MathJax 4.1.3)

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 4.4249 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 5.6333 | 1 | 1 | 3, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 2.8954 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 3.6862 | 1 | 1 | 3, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 3.7411 | 0.9888 | 1.0154 | 3, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 3.057 | 0.9888 | 1.0154 | 3, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.895 | 3.0492 | 0.9692 | 0.9306 | 15, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 379 | 67 | 0 | 17 | 0 | 295 | 0.8773 | 3.9206 | 1.0016 | 0.9656 | 15, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8295 | 2.356 | 0.9667 | 0.92 | 15, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 379 | 67 | 0 | 30 | 5 | 277 | 0.8044 | 3.0248 | 1 | 0.9517 | 15, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8932 | 3.2424 | 1 | 0.9313 | 19, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8441 | 2.4399 | 0.9753 | 0.9027 | 19, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.9033 | 2.0017 | 0.9309 | 0.7975 | 89, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 283 | 13 | 1643 | 0.8915 | 2.4251 | 0.97 | 0.8171 | 89, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.874 | 1.8514 | 0.9332 | 0.7917 | 89, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 344 | 19 | 1576 | 0.8579 | 2.241 | 1 | 0.7961 | 89, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 2017 | 126 | 5 | 0 | 0 | 1886 | 0.9074 | 2.2883 | 0.9343 | 0.7647 | 166, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2017 | 126 | 5 | 0 | 0 | 1886 | 0.8784 | 1.7913 | 0.9189 | 0.76 | 166, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 1692 | 0.7164 | 2.3342 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 287 | 14 | 1391 | 0.6191 | 3.065 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 14 | 1678 | 0.6562 | 2.291 | 0.9514 | 0.9808 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 476 | 35 | 1181 | 0.479 | 3.0048 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.7339 | 2.4372 | 0.9758 | 0.9904 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.6793 | 2.3218 | 0.9677 | 0.9452 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 8 | 2679 | 0.9252 | 2.0507 | 0.8776 | 0.8198 | 347, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 557 | 58 | 2244 | 0.6904 | 2.3357 | 0.9836 | 1 | 347, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 13 | 2674 | 0.9182 | 2.2104 | 0.8776 | 0.8454 | 347, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 683 | 60 | 2116 | 0.6674 | 2.4628 | 1 | 1 | 347, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2727 | 91 | 0 | 0 | 1 | 2635 | 0.9055 | 2.0734 | 0.8837 | 0.8889 | 408, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2729 | 91 | 0 | 0 | 3 | 2635 | 0.9098 | 2.184 | 0.8864 | 0.8854 | 406, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13850 | 690 | 10 | 0 | 13 | 13137 | 0.8424 | 2.2363 | 0.9302 | 0.9266 | 1285, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7162 | 354 | 5 | 1145 | 85 | 5573 | 0.7903 | 2.6394 | 0.9917 | 1 | 568, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13852 | 690 | 10 | 0 | 34 | 13118 | 0.7981 | 2.1763 | 0.9268 | 0.9167 | 1283, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7162 | 354 | 5 | 1534 | 119 | 5150 | 0.6739 | 2.6453 | 1 | 1 | 568, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. Without the profile (`logifos profile: default`), 1,145 of the
7,162 compared documents reach 99 % ink agreement (85 more at 95 %), and the
medians of the width and height ratios are 0.992 and 1.000. The remaining
documents disagree because the engines place the same glyphs differently:
spacing and padding defaults differ, and MathJax renders a plain `<math>`
inline in its TeX style while the conversion carries MathML Core's
`displaystyle: true`. A 1 px disagreement cascades: one misplaced operator
shifts every glyph after it.

The **`mathjax` profile rows** are the same documents rendered with
`profile: "mathjax"` and the source's display convention: the TeXBook
atom-class row spacing with MathJax's classes, MathJax's TeX fraction
parameters, the 0.05 em script space, MathJax's STIX Two per-glyph italic
corrections carried inside each token's width (the integral family's face
advance already contains its ic), MathJax's script geometry — the `sup1`/
`sup2`/`sup3`, `sub1`/`sub2`, `sup_drop`/`sub_drop` shifts, the sub/sup
pair's three-rule separation, `extra_ic` and the adjusted italic
correction, the 1/sqrt(2) script scale capped at scriptlevel 2, the `prime`
style of a subscript's superscripts and MathJax's mmultiscripts placement
(rs#295) — and `<defs>`/`<use>` glyph reuse. They raise the STIX Two
same-face bands from 1,145 to 1,534 at >= 99 % and from 85 to 119 more at
>= 95 % (5,150 below), put the median width and height ratios at 1.000 and
1.000 (from 0.9917 and 1.000), and cut the median ink difference from
0.7903 to 0.6739; per corpus the >= 99 % band moves 287 to 476
(plurimath-testsuite), 563 to 683 (webkit-mathml), 299 to 344 (mathjax) and
19 to 30 (lasem). The remaining disagreements are the profile's other
constructs — display large operators and limit gaps (rs#296), radicals
(rs#297), stretchy fences (rs#298), tables (rs#299), accents (rs#300),
enclosures and spacing (rs#301) — and the inline operator axis centring
MathJax applies to `mo` (a fence like `(` sits 0.02 em lower in MathJax).

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): the median ink difference is 0.80
under the profile (0.84 without).

logifos's SVGs are larger: the median byte ratio is 2.18 on the own-font
rows and 2.65 on the STIX Two rows under the profile (2.24 and 2.64
without) — the 1/sqrt(2) script scale makes outline coordinates
non-terminating decimals the emitter writes in full precision; glyph reuse
shares identical outlines, while MathJax rounds its coordinates.

[The logifos 0.1.6 receipt](../benchmarks/sota/results/2026-12-29-conformance-2.md)
· [the logifos 0.1.5 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance.md)
· [`benchmarks/sota/README.md`](../benchmarks/sota/README.md)

