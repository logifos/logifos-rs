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
  does not count. Agreement = 1 − disagreeing / union ink (a document where
  neither raster draws ink has no disagreeing pixel and agrees, rs#337); the
  bands are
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

## The 2026-12-31 logifos 0.1.14 receipt (darwin arm64, logifos 0.1.14, MathJax 4.1.3)

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.8522 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 2.358 | 1 | 1 | 2, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 2, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 2.017 | 0.9888 | 1.0154 | 2, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 2, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 2 | 0 | 312 | 0.8897 | 1.6872 | 0.9706 | 0.9306 | 10, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 19 | 0 | 294 | 0.8733 | 2.178 | 1.0004 | 0.9714 | 10, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 2 | 1 | 311 | 0.7426 | 1.2696 | 0.9615 | 0.9894 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 81 | 4 | 228 | 0.59 | 1.6169 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 2 | 0 | 312 | 0.8927 | 1.6998 | 1 | 0.9309 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 2 | 0 | 312 | 0.7749 | 1.3058 | 0.9699 | 0.9786 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 92 | 5 | 1846 | 0.8528 | 1.0974 | 0.9431 | 0.8056 | 52, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 403 | 14 | 1529 | 0.8304 | 1.4155 | 0.9904 | 0.8274 | 52, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 98 | 4 | 1841 | 0.814 | 1.073 | 0.9233 | 0.9231 | 52, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 639 | 4 | 1303 | 0.7744 | 1.286 | 1 | 1 | 52, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1996 | 122 | 5 | 1 | 93 | 1 | 1774 | 0.8514 | 1.227 | 0.9464 | 0.7687 | 154, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2021 | 122 | 5 | 1 | 95 | 3 | 1795 | 0.8111 | 1.077 | 0.9189 | 0.9091 | 129, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 0 | 1692 | 0.7097 | 1.2762 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 287 | 14 | 1391 | 0.6239 | 1.6457 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 14 | 1678 | 0.622 | 1.2001 | 0.9514 | 0.9836 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 756 | 21 | 915 | 0.2581 | 1.608 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.7336 | 1.3186 | 0.9789 | 0.9898 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.6459 | 1.2436 | 0.9657 | 0.9663 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 84 | 12 | 2605 | 0.5923 | 1.0949 | 0.907 | 0.85 | 290, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 1037 | 89 | 1747 | 0.3612 | 1.2463 | 1 | 1 | 290, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 85 | 18 | 2598 | 0.5687 | 1.1671 | 0.9 | 0.9306 | 290, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 1400 | 100 | 1373 | 0.0173 | 1.3469 | 1 | 1 | 290, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2745 | 90 | 0 | 0 | 84 | 2 | 2569 | 0.6378 | 1.0959 | 0.9302 | 0.9028 | 346, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2747 | 90 | 0 | 0 | 85 | 7 | 2565 | 0.6299 | 1.1481 | 0.9302 | 0.9412 | 344, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13866 | 680 | 10 | 2 | 357 | 20 | 12797 | 0.7361 | 1.1962 | 0.9429 | 0.9286 | 1105, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7180 | 349 | 5 | 1 | 1747 | 117 | 4961 | 0.6349 | 1.4699 | 1 | 1 | 468, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13893 | 680 | 10 | 2 | 367 | 47 | 12787 | 0.6568 | 1.1718 | 0.9302 | 0.9444 | 1078, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7180 | 349 | 5 | 1 | 2877 | 129 | 3819 | 0.3774 | 1.4601 | 1 | 1 | 468, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. Without the profile (`logifos profile: default`), 1,747 of the
7,180 compared documents reach 99 % ink agreement (117 more at 95 %), the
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
radical geometry (rs#297), the stretchy fences (rs#298), the table
geometry (rs#299), the accents and over/under script geometry (rs#300),
the menclose notation table and extenders (rs#301), the mpadded extent
resolution and placement (rs#301: MathJax's `dimen` rules — pseudo-units,
percentages of the content, the leading-sign additions, signed `lspace`
and `voffset`), literal-text `mtext` as its own node (rs#334), SVG numbers
rounded to thousandths (rs#316), `<defs>`/`<use>` glyph reuse, a root
viewBox at the laid-out metrics box (rs#324), and the conversion boundary
on plurimath 0.1.10 (rs#326; the MathML reader applies `mathvariant` to
`<mtext>`, `<mn>` and `<ms>` tokens, plurimath-rs#100). They raise the
STIX Two same-face bands from 1,747 to 2,877 at >= 99 % (129 documents in
the 95-99 % band; 3,819 below from 4,961), put the median width and height
ratios at 1.000 and 1.000, and cut the median ink difference from 0.6349
to 0.3774; per corpus the >= 99 % band is 756 (plurimath-testsuite), 1,400
(webkit-mathml), 639 (mathjax), 81 (lasem) and 1 (jeuclid). The token
`mathvariant` fix moves 434 more documents into the >= 99 % band and 32
into the 95-99 % band: 514 of the 515 MathJax path-rendered
`<mtext mathvariant=…>` documents are single-`<mtext>` documents (webkit
`non-core/mathvariant/*`), whose variant glyphs now reach the layout.

The blank-document rule of receipt-8 (rs#337) still holds: a document where
neither raster draws ink has no disagreeing pixel and scores agreement 1
instead of 0 (187 documents on the STIX Two profile rows, mostly
`mphantom`, `mspace`-only and empty rows); a blank logifos render against
a document MathJax inks (274 rows, mostly `mspace` with a `mathbackground`)
still scores below 95 %. The token `mathvariant` fix also renders 5 more
documents on the own-font rows (logifos refusals fall from 1,110 to 1,105;
the STIX Two row refusals are unchanged at 468).
A document whose MathJax SVG embeds HTML the rasterizer cannot parse (an
`<annotation-xml>` rendered in a `foreignObject`) is counted as rendered,
not compared; a MathJax `<text>` element (a character its SVG font lacks)
is rasterized with the pinned STIX Two Math face. The remaining
disagreements are the profile's other constructs — `mspace` and `mstyle`
sizes and attributes, `maction`, error recovery (rs#315), line breaking
(rs#286) — and the conversion's remaining drops (`mspace`, `style` and
`mathsize`, the `<mfenced>` default comma separator, plurimath-rs#101, the
`Int`/`Oint` limits form); MathJax's `<text>` fallback for variants its
STIX2 font package lacks (rs#338) caps the other half of the `<mtext
mathvariant>` rows.

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): the median ink difference is 0.66
under the profile (0.74 without).

Logifos's SVGs are close in size: the median byte ratio is 1.17 on the
own-font rows and 1.46 on the STIX Two rows under the profile (1.22 and
1.47 without) — both emissions round coordinates to thousandths, and the
profile shares identical outlines under `<defs>`.

[The logifos 0.1.14 receipt](../benchmarks/sota/results/2026-12-31-conformance-9.md)
· [the logifos 0.1.13 receipt (receipt-8, blank-document rule)](../benchmarks/sota/results/2026-12-30-conformance-8.md)
· [the first logifos 0.1.13 receipt (receipt-7)](../benchmarks/sota/results/2026-12-30-conformance-7.md)
· [the logifos 0.1.12 receipt of the same UTC day](../benchmarks/sota/results/2026-12-30-conformance-6.md)
· [the logifos 0.1.11 receipt](../benchmarks/sota/results/2026-12-30-conformance-5.md)
· [the logifos 0.1.9 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-4.md)
· [the logifos 0.1.7 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-3.md)
· [the logifos 0.1.6 receipt](../benchmarks/sota/results/2026-12-29-conformance-2.md)
· [the logifos 0.1.5 receipt](../benchmarks/sota/results/2026-12-29-conformance.md)
· [`benchmarks/sota/README.md`](../benchmarks/sota/README.md)
