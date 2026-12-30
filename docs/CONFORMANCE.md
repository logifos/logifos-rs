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
  viewBox is in CSS pixels, so ×4), MathJax's viewBox is 1000 units/em. No
  system font is loaded; a MathJax `<text>` element (a character its SVG
  font lacks: a mathvariant glyph, an unknown character) rasterizes with
  the pinned STIX Two Math face, the grading face, which carries the
  mathematical alphanumerics.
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
  viewBox, the 1000-element torture test), and a document whose MathJax SVG
  embeds HTML the rasterizer cannot parse (`<annotation-xml>` rendered in a
  `foreignObject` as `<mjx-html>`). These classes stay in the documents and
  refusal counts.
- **Ratios.** Byte-size ratio is the SVG artifact length (logifos /
  MathJax); width and height ratios are the rasters' pixel extents
  (logifos / MathJax).
- **Below-99 % by construct.** The receipt's `breakdown` (rs#317) attributes
  every compared document to the MathML element names its corpus source
  uses (a document can use several) and to its leading construct (the
  outermost first element after `<math>` and `<mrow>`), reporting the
  documents, how many fall below 99 % and 95 % agreement, and the below-99 %
  share; the Markdown lists the top constructs per variant.

## The 2026-12-30 logifos 0.1.12 receipt (darwin arm64, logifos 0.1.12, MathJax 4.1.3)

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.8522 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 2.358 | 1 | 1 | 2, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 2, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 2.017 | 0.9888 | 1.0154 | 2, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 2, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 0 | 314 | 0.8901 | 1.6872 | 0.9706 | 0.9306 | 10, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 17 | 0 | 296 | 0.874 | 2.178 | 1.0004 | 0.9714 | 10, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 1 | 313 | 0.7447 | 1.2708 | 0.9621 | 0.9894 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 76 | 3 | 234 | 0.6115 | 1.6169 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 0 | 314 | 0.8933 | 1.6998 | 1 | 0.9309 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 0 | 314 | 0.7791 | 1.3065 | 0.9702 | 0.9786 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2081 | 128 | 5 | 1 | 0 | 5 | 1942 | 0.8923 | 1.0976 | 0.9429 | 0.8056 | 45, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2085 | 129 | 5 | 1 | 306 | 15 | 1629 | 0.8792 | 1.418 | 0.9895 | 0.8274 | 45, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2081 | 128 | 5 | 1 | 4 | 4 | 1939 | 0.8204 | 1.0775 | 0.9286 | 0.9231 | 45, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2085 | 129 | 5 | 1 | 532 | 5 | 1413 | 0.7958 | 1.286 | 1 | 0.9953 | 45, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 2004 | 126 | 5 | 1 | 1 | 1 | 1870 | 0.9014 | 1.2278 | 0.9464 | 0.7693 | 147, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2029 | 126 | 5 | 1 | 1 | 3 | 1893 | 0.8203 | 1.0791 | 0.9189 | 0.9074 | 122, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 0 | 1692 | 0.7097 | 1.2762 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 287 | 14 | 1391 | 0.6239 | 1.6457 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 14 | 1678 | 0.622 | 1.2001 | 0.9514 | 0.9836 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 742 | 21 | 929 | 0.2786 | 1.608 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.7336 | 1.3186 | 0.9789 | 0.9898 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.6459 | 1.2436 | 0.9657 | 0.9663 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2771 | 99 | 0 | 0 | 0 | 8 | 2664 | 0.6798 | 1.1311 | 0.878 | 0.8125 | 318, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2946 | 102 | 0 | 0 | 562 | 58 | 2224 | 0.5393 | 1.2914 | 0.9844 | 1 | 318, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2771 | 99 | 0 | 0 | 2 | 14 | 2656 | 0.6629 | 1.2117 | 0.875 | 0.9306 | 318, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2946 | 102 | 0 | 0 | 884 | 67 | 1893 | 0.3461 | 1.3957 | 1 | 1 | 318, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2712 | 91 | 0 | 0 | 0 | 1 | 2620 | 0.6791 | 1.1621 | 0.8864 | 0.8889 | 379, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2714 | 91 | 0 | 0 | 2 | 4 | 2617 | 0.6602 | 1.219 | 0.8902 | 0.9412 | 377, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13821 | 690 | 10 | 2 | 1 | 15 | 13103 | 0.7733 | 1.2263 | 0.9326 | 0.9286 | 1152, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7160 | 354 | 5 | 1 | 1173 | 87 | 5540 | 0.692 | 1.489 | 1 | 1 | 489, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13848 | 690 | 10 | 2 | 9 | 40 | 13097 | 0.6865 | 1.1884 | 0.9268 | 0.9444 | 1125, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7160 | 354 | 5 | 1 | 2235 | 96 | 4469 | 0.4979 | 1.4719 | 1 | 1 | 489, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. Without the profile (`logifos profile: default`), 1,173 of the
7,160 compared documents reach 99 % ink agreement (87 more at 95 %), and the
medians of the width and height ratios are 1.000 and 1.000. The remaining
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
and the `getPQ`/`getRootDimens` clearances), the stretchy fences (rs#298),
the table geometry (rs#299), the accents and over/under script geometry
(rs#300), the menclose notation table and extenders (rs#301), SVG numbers
rounded to thousandths (rs#316), `<defs>`/`<use>` glyph reuse, a root
viewBox at the laid-out metrics box (rs#324), and the conversion boundary
on plurimath 0.1.9 (rs#326). They raise the STIX Two same-face bands from
1,173 to 2,235 at >= 99 % (the 95-99 % band stays at 96 documents; 4,469
below from 5,540), put the median width and height ratios at 1.000 and
1.000, and cut the median ink difference from 0.692 to 0.4979; per corpus
the >= 99 % band is 742 (plurimath-testsuite), 884 (webkit-mathml), 532
(mathjax), 76 (lasem) and 1 (jeuclid). The conversion boundary move
(rs#326) renders 79 more documents on the STIX Two rows (logifos refusals
fall from 568 to 489; the own-font rows from 1,310 to 1,152); a document
whose MathJax SVG embeds HTML the rasterizer cannot parse (an
`<annotation-xml>` rendered in a `foreignObject`) is counted as rendered,
not compared. MathJax's SVG output writes a character its SVG font lacks
(a mathvariant glyph, an unknown character) as a `<text>` element; the
harness rasterizes such a document with the pinned STIX Two Math face (no
system font is loaded), which moves the median ink difference from 0.5321
to 0.4979 under the profile (0.7709 to 0.692 without). The remaining
disagreements are the profile's other constructs — `mspace` and `mpadded`
relative lengths, `mstyle` sizes and attributes, `maction`, error recovery
(rs#315), line breaking (rs#286) — and the conversion's remaining drops
(`mspace`, `style`/`mathsize`, the `Int`/`Oint` limits form).

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): the median ink difference is 0.69
under the profile (0.77 without).

Logifos's SVGs are close in size: the median byte ratio is 1.19 on the
own-font rows and 1.47 on the STIX Two rows under the profile (1.23 and
1.49 without) — both emissions round coordinates to thousandths, and the
profile shares identical outlines under `<defs>`.

[The logifos 0.1.12 receipt](../benchmarks/sota/results/2026-12-30-conformance-6.md)
· [the logifos 0.1.11 receipt](../benchmarks/sota/results/2026-12-30-conformance-5.md)
· [the logifos 0.1.9 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-4.md)
· [the logifos 0.1.7 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-3.md)
· [the logifos 0.1.6 receipt](../benchmarks/sota/results/2026-12-29-conformance-2.md)
· [the logifos 0.1.5 receipt](../benchmarks/sota/results/2026-12-29-conformance.md)
· [`benchmarks/sota/README.md`](../benchmarks/sota/README.md)
