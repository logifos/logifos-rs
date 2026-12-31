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
  font is loaded (no system font scan): a compared MathJax SVG carries no
  `<text>` element.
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
  viewBox, the 1000-element torture test), a document whose MathJax SVG
  embeds HTML the rasterizer cannot parse (`<annotation-xml>` rendered in a
  `foreignObject` as `<mjx-html>`), and a document whose MathJax SVG carries
  a `<text>` element (rs#338): MathJax writes a character its bundled SVG
  font lacks — a mathtext variant the font package omits, an unknown
  character, an explicit-font `mtext` — as `<text>` for the page's fonts to
  measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no
  text metrics, so MathJax sizes the box from its unknown-character defaults
  (0.6 em wide, 0.95 em high per character) rather than from a glyph. These
  classes stay in the documents and refusal counts.
- **Ratios.** Byte-size ratio is the SVG artifact length (logifos /
  MathJax); width and height ratios are the rasters' pixel extents
  (logifos / MathJax).
- **Below-99 % by construct.** The receipt's `breakdown` (rs#317) attributes
  every compared document to the MathML element names its corpus source
  uses (a document can use several) and to its leading construct (the
  outermost first element after `<math>` and `<mrow>`), reporting the
  documents, how many fall below 99 % and 95 % agreement, and the below-99 %
  share; the Markdown lists the top constructs per variant.

## The 2026-12-31 logifos 0.1.16 receipt-12 (darwin arm64, logifos 0.1.16, MathJax 4.1.3)

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | text fallback, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.8522 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 2.358 | 1 | 1 | 2, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 2, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 2.017 | 0.9888 | 1.0154 | 2, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 2, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8888 | 1.6185 | 0.9722 | 0.9474 | 10, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 19 | 0 | 242 | 0.8713 | 2.1197 | 1.0079 | 1 | 10, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.7426 | 1.2703 | 0.9667 | 0.9882 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 99 | 3 | 159 | 0.5072 | 1.6198 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8926 | 1.6756 | 1.0167 | 0.954 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.7483 | 1.3055 | 0.9861 | 0.993 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 109 | 92 | 5 | 1737 | 0.8373 | 1.0971 | 0.9481 | 0.8333 | 52, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 125 | 403 | 14 | 1404 | 0.8213 | 1.3754 | 0.9931 | 0.853 | 52, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 109 | 98 | 4 | 1732 | 0.8109 | 1.0716 | 0.9288 | 0.93 | 52, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 125 | 640 | 4 | 1177 | 0.7523 | 1.2807 | 1 | 1 | 52, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1996 | 122 | 5 | 1 | 87 | 93 | 1 | 1687 | 0.843 | 1.2192 | 0.9524 | 0.816 | 154, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2021 | 122 | 5 | 1 | 87 | 95 | 3 | 1708 | 0.8106 | 1.0757 | 0.9209 | 0.9286 | 129, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.7001 | 1.3024 | 0.9505 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.5836 | 1.6645 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.5872 | 1.2162 | 0.9612 | 0.9833 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 833 | 21 | 749 | 0 | 1.624 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.7202 | 1.3088 | 0.9889 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.6401 | 1.2452 | 0.979 | 0.9646 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 1018 | 84 | 12 | 1587 | 0.4897 | 0.9944 | 0.9091 | 0.9592 | 290, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 844 | 1037 | 89 | 903 | 0.0071 | 1.1422 | 1 | 1 | 290, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 1018 | 85 | 18 | 1580 | 0.4679 | 1.0681 | 0.9 | 0.9647 | 290, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 844 | 1400 | 100 | 529 | 0 | 1.2528 | 1 | 1 | 290, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2745 | 90 | 0 | 0 | 995 | 84 | 2 | 1574 | 0.5783 | 0.9485 | 0.9107 | 0.9796 | 346, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2747 | 90 | 0 | 0 | 995 | 85 | 7 | 1570 | 0.5617 | 1.0309 | 0.9268 | 0.9796 | 344, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13866 | 680 | 10 | 2 | 2457 | 357 | 20 | 10340 | 0.7176 | 1.1422 | 0.9531 | 0.9592 | 1105, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7180 | 349 | 5 | 1 | 1110 | 1747 | 117 | 3851 | 0.5836 | 1.4188 | 1 | 1 | 468, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13893 | 680 | 10 | 2 | 2457 | 367 | 47 | 10330 | 0.6335 | 1.1373 | 0.9419 | 0.9718 | 1078, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7180 | 349 | 5 | 1 | 1110 | 2973 | 128 | 2614 | 0 | 1.4371 | 1 | 1 | 468, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. Without the profile (`logifos profile: default`), 1,747 of the
5,715 compared documents reach 99 % ink agreement (117 more at 95 %; 3,851
below), and the medians of the width and height ratios are 1.000 and 1.000.
The remaining documents disagree because the engines place the same glyphs
differently: spacing and padding defaults differ, and MathJax renders a
plain `<math>` inline in its TeX style while the conversion carries MathML
Core's `displaystyle: true`. A 1 px disagreement cascades: one misplaced
operator shifts every glyph after it.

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
viewBox at the laid-out metrics box (rs#324), the conversion boundary
on plurimath 0.1.11 (rs#326; the MathML reader applies `mathvariant` to
`<mtext>`, `<mn>` and `<ms>` tokens and keeps `<mfenced>`'s default comma
separator, plurimath-rs#100, #101), and the display convention reaching
every nested row (rs#346: the conversion marks each `Math::Formula` row
with the inherited `displaystyle: true` default, whose hint overrode the
root's inline style; a nested `<mstyle displaystyle>` is honored by the
wire decode). They raise the STIX Two same-face bands from 1,747 to 2,973
at >= 99 % (128 documents in the 95-99 % band; 2,614 below from 3,851),
put the median width and height ratios at 1.000 and 1.000, and cut the
median ink difference from 0.5836 to 0; per corpus the >= 99 % band is 833
(plurimath-testsuite), 1,400 (webkit-mathml), 640 (mathjax), 99 (lasem)
and 1 (jeuclid). The token `mathvariant` fix moves 434 documents into the
>= 99 % band and 32 into the 95-99 % band: 514 of the 515 MathJax
path-rendered `<mtext mathvariant=…>` documents are single-`<mtext>`
documents (webkit `non-core/mathvariant/*`), whose variant glyphs now
reach the layout.

Receipt-10 counts MathJax's `<text>` fallback documents as rendered and not
compared (rs#338): 1,110 of the 7,180 both-rendered STIX Two documents
carry a `<text>` element, and 2,457 of the 13,866 own-font documents do.
MathJax writes a character its bundled SVG font lacks (a mathtext variant
the font package omits, an unknown character, an explicit-font `mtext`) as
`<text>` for the page's fonts to measure and draw, and the canon renderer's
DOM-less liteDOM adaptor has no text metrics: MathJax sizes the box from
its unknown-character defaults (0.6 em wide, 0.95 em high per character),
not from a glyph. On the STIX Two rows 1,104 of the 1,110 fell below 95 %
(21 against a blank logifos render) and 6 reached 99 %. With the class
excluded the compared set is 5,715 documents per STIX Two row (10,717
own-font default, 10,744 own-font profile). The default STIX Two rows
keep their 1,747 at >= 99 % and 3,851 below 95 %. Receipt-11 (logifos
0.1.15, rs#346) applied the profile's display convention to nested rows,
moving the profile rows from 2,871 to 2,911 at >= 99 % (below 95 % from
2,715 to 2,676). Receipt-12 (logifos 0.1.16) moves the conversion boundary
to plurimath 0.1.11, whose MathML reader keeps `<mfenced>`'s default comma
separator (plurimath-rs#101): the profile rows move from 2,911 to 2,973 at
>= 99 % (plurimath-testsuite 777 to 833, mathjax 638 to 640, lasem 97 to
99, webkit-mathml 1,398 to 1,400) and from 2,676 to 2,614 below 95 %, and
the median ink difference falls from 0.0044 to 0; the default STIX Two
rows keep their bands (median ink difference 0.5928 to 0.5836) and the
own-font profile median ink difference moves from 0.6370 to 0.6335.

The blank-document rule of receipt-8 (rs#337) still holds: a document where
neither raster draws ink has no disagreeing pixel and scores agreement 1
instead of 0 (187 documents on the STIX Two profile rows, mostly
`mphantom`, `mspace`-only and empty rows); a blank logifos render against
a document MathJax inks (mostly `mspace` with a `mathbackground`) still
scores below 95 %. A document whose MathJax SVG embeds HTML the rasterizer
cannot parse (an `<annotation-xml>` rendered in a `foreignObject`) is
counted as rendered, not compared. The remaining disagreements are the
profile's other constructs — `mspace` and `mstyle` sizes and attributes,
`maction`, error recovery (rs#315), line breaking (rs#286) — and the
conversion's remaining drops (`mspace`, `style` and `mathsize`, the
`Int`/`Oint` limits form).

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): the median ink difference is 0.63
under the profile (0.72 without).

Logifos's SVGs are close in size: the median byte ratio is 1.14 on the
own-font rows and 1.44 on the STIX Two rows under the profile (1.14 and
1.42 without) — both emissions round coordinates to thousandths, and the
profile shares identical outlines under `<defs>`.

[The logifos 0.1.16 receipt-12 (mfenced default comma separator)](../benchmarks/sota/results/2026-12-31-conformance-12.md)
· [the logifos 0.1.15 receipt-11 (nested-row display convention, rs#346)](../benchmarks/sota/results/2026-12-31-conformance-11.md)
· [the logifos 0.1.14 receipt-10 (the text-fallback class, rs#338)](../benchmarks/sota/results/2026-12-31-conformance-10.md)
· [the logifos 0.1.14 receipt (token mathvariant)](../benchmarks/sota/results/2026-12-31-conformance-9.md)
· [the logifos 0.1.13 receipt (receipt-8, blank-document rule)](../benchmarks/sota/results/2026-12-30-conformance-8.md)
· [the first logifos 0.1.13 receipt (receipt-7)](../benchmarks/sota/results/2026-12-30-conformance-7.md)
· [the logifos 0.1.12 receipt of the same UTC day](../benchmarks/sota/results/2026-12-30-conformance-6.md)
· [the logifos 0.1.11 receipt](../benchmarks/sota/results/2026-12-30-conformance-5.md)
· [the logifos 0.1.9 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-4.md)
· [the logifos 0.1.7 receipt of the same UTC day](../benchmarks/sota/results/2026-12-29-conformance-3.md)
· [the logifos 0.1.6 receipt](../benchmarks/sota/results/2026-12-29-conformance-2.md)
· [the logifos 0.1.5 receipt](../benchmarks/sota/results/2026-12-29-conformance.md)
· [`benchmarks/sota/README.md`](../benchmarks/sota/README.md)
