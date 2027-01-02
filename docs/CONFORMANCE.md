# Visual conformance: pixel agreement against MathJax 4

Of the MathML documents both engines render, how many produce the same ink?
This page publishes the dated receipts of that measurement, per corpus per
grading font — the conformance number competitors do not publish. The harness
is [`benchmarks/published/conformance.mjs`](../benchmarks/published/conformance.mjs);
every dated receipt lives in
[`benchmarks/published/results/`](../benchmarks/published/results/) (`*-conformance.json`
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
  artifact only for a case it rendered. MathJax's SVG artifacts rely on
  MathJax's SVG stylesheet for table frame and rule strokes;
  `scripts/render-canon-mathjax.mjs` writes it beside the artifacts as
  `mjx-stylesheet.css`, and the harness injects it into the MathJax SVG for
  rasterization only, so the byte-size ratio stays on the emitted artifacts.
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

## The 2027-01-02 logifos 0.1.28 receipt-23 (darwin arm64, logifos 0.1.28, MathJax 4.1.3)

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | text fallback, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.8522 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 2.358 | 1 | 1 | 2, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 2, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 2.017 | 0.9888 | 1.0154 | 2, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 2, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.8875 | 1.6193 | 0.9756 | 0.9543 | 10, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 20 | 0 | 241 | 0.8703 | 2.1218 | 1.0079 | 1 | 10, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 2 | 261 | 0.7004 | 1.272 | 0.9732 | 1 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 146 | 3 | 112 | 0 | 1.6379 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.8918 | 1.6927 | 1.0251 | 0.9636 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.701 | 1.3156 | 0.9947 | 1 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2082 | 128 | 5 | 1 | 109 | 184 | 29 | 1626 | 0.6697 | 1.1368 | 0.9831 | 1.0049 | 43, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2086 | 129 | 5 | 1 | 125 | 470 | 20 | 1336 | 0.7126 | 1.3941 | 1 | 0.9636 | 43, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2082 | 128 | 5 | 1 | 109 | 106 | 31 | 1702 | 0.5331 | 1.1684 | 0.9808 | 1.0263 | 43, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2086 | 129 | 5 | 1 | 125 | 1481 | 3 | 342 | 0 | 1.3862 | 1 | 1 | 43, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 2003 | 126 | 5 | 1 | 87 | 186 | 32 | 1566 | 0.677 | 1.2393 | 0.9916 | 1 | 149, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2029 | 125 | 5 | 1 | 87 | 108 | 31 | 1672 | 0.5776 | 1.1585 | 0.9863 | 1.0161 | 116, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.6962 | 1.3024 | 0.9505 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.5836 | 1.6645 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.5124 | 1.2153 | 0.9699 | 0.9848 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 1456 | 7 | 140 | 0 | 1.6299 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.715 | 1.3088 | 0.9889 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.5619 | 1.2437 | 0.9947 | 0.974 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2800 | 99 | 0 | 0 | 1018 | 142 | 31 | 1510 | 0.3793 | 1.0229 | 0.963 | 0.9864 | 289, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2975 | 102 | 0 | 0 | 844 | 1058 | 99 | 872 | 0.0048 | 1.1537 | 1 | 1 | 289, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2824 | 99 | 0 | 0 | 1042 | 105 | 32 | 1546 | 0.3282 | 1.0922 | 0.9766 | 1.0175 | 265, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2999 | 102 | 0 | 0 | 868 | 1893 | 7 | 129 | 0 | 1.2607 | 1 | 1 | 265, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2746 | 91 | 0 | 0 | 995 | 138 | 25 | 1497 | 0.4724 | 0.9677 | 0.9841 | 0.9881 | 345, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2775 | 91 | 0 | 0 | 1021 | 98 | 26 | 1539 | 0.3939 | 1.063 | 1 | 1 | 316, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13884 | 690 | 10 | 2 | 2457 | 654 | 119 | 9952 | 0.6321 | 1.1605 | 0.975 | 1 | 1089, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7190 | 354 | 5 | 1 | 1110 | 1836 | 133 | 3751 | 0.3962 | 1.424 | 1 | 1 | 458, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13963 | 689 | 10 | 2 | 2507 | 421 | 137 | 10197 | 0.483 | 1.1644 | 0.9808 | 1 | 1003, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7214 | 354 | 5 | 1 | 1134 | 4977 | 20 | 723 | 0 | 1.4438 | 1 | 1 | 434, 1328 |

### Reading the receipt

The **STIX Two rows** are the layout comparison: the same glyph outlines on
both sides. Without the profile (`logifos profile: default`), 1,836 of the
5,720 compared documents reach 99 % ink agreement (133 more at 95 %; 3,751
below), and the medians of the width and height ratios are 1.000 and 1.000.
The remaining documents disagree because the engines place the same glyphs
differently: spacing and padding defaults differ, and MathJax renders a
plain `<math>` inline in its TeX style while the conversion carries MathML
Core's `displaystyle: true`. A 1 px disagreement cascades: one misplaced
operator shifts every glyph after it.

The **`mathjax` profile rows** are the same documents rendered with
`profile: "mathjax"` and the source's display convention: the TeXBook
atom-class row spacing with MathJax's classes and operator dictionary
(rs#359), MathJax's TeX fraction parameters (the rule inset by
`nulldelimiterspace` on each side), the 0.05 em script space, MathJax's
STIX Two per-glyph italic corrections carried inside each token's width
(the integral family's face advance already contains its ic; an inline
`Int`/`Oint` token is the plain single-character identifier atom, rs#357),
MathJax's script geometry (rs#295) and `texprimestyle`, the large operators
centred on the math axis and the munder/mover/munderover limit gaps with
the 0.75 ic skew (rs#296), the accent, limit and stretchy-delimiter
placement rules (rs#300, rs#360: the raised base bbox and its background
panel, stretchy delimiter variants), the radical geometry (rs#297), the
stretchy fences and the fenced-row Inner class (rs#298, rs#359), the table
geometry and the mtable attributes with row-relative cell boxes (rs#299,
rs#358), the menclose notation table, extenders and filled arrows (rs#301,
rs#361), the mpadded extent resolution and placement (rs#301: MathJax's
`dimen` rules — pseudo-units, percentages of the content, the leading-sign
additions, signed `lspace` and `voffset` — and the mpadded/mphantom
residuals of rs#361), the `<mspace>` extents under MathJax's `length2em`
grammar (rs#354: the named mathspace lengths and em/ex/px/pt/pc/in/cm/mm/mu),
the style presentation hints — `visibility`, `mathsize` (rs#314: MathJax's
`length2em` grammar and its named sizes), `mathcolor`/`mathbackground` —
literal-text `mtext` as its own node (rs#334), SVG numbers rounded to
thousandths (rs#316), `<defs>`/`<use>` glyph reuse, a root viewBox at the
laid-out metrics box (rs#324), the conversion boundary on plurimath 0.1.13
(rs#326; the MathML reader applies `mathvariant` to `<mtext>`, `<mn>` and
`<ms>` tokens and `mrow`, keeps `<mfenced>`'s default comma separator,
plurimath-rs#100, #101, keeps a plain `<mspace>` as `Math::Function::Mspace`
with the authored extents, plurimath-rs#106, and reads `mathcolor`,
`mathbackground` and CSS `style` declarations into the presentation hints,
plurimath-rs#108, #109), the CSS Color 4 named-colour table and MathJax's
zero extent for a non-length `<mspace>` spelling (rs#369), CSS `rgb()`/`rgba()` colours (rs#402), the
line-breaking and display-overflow options (rs#286, rs#362), the token
identity, authored spacing and variant residuals (rs#359), the `<mfenced>`
attribute defaults, fence classes and spacing (rs#393), and the
display convention reaching every nested row (rs#346: the conversion marks
each `Math::Formula` row with the inherited `displaystyle: true` default,
whose hint overrode the root's inline style; a nested `<mstyle
displaystyle>` is honored by the wire decode), and the row classes, fence
stretch limits and line boxes. They raise the STIX Two same-face bands
from 1,836 to 4,977 at >= 99 % (20 documents in the 95-99 % band; 723
below from 3,751), put the median width and height ratios at 1.000 and
1.000, and cut the median ink difference from 0.4247 to 0; per corpus the
>= 99 % band is 1,481 (mathjax), 1,893 (webkit-mathml), 1,456
(plurimath-testsuite), 146 (lasem) and 1 (jeuclid). The token `mathvariant`
fix moves 434 documents into the >= 99 % band and 32 into the 95-99 % band:
514 of the 515 MathJax path-rendered `<mtext mathvariant=…>` documents are
single-`<mtext>` documents (webkit `non-core/mathvariant/*`), whose variant
glyphs now reach the layout.

Receipt-10 counts MathJax's `<text>` fallback documents as rendered and not
compared (rs#338): 1,110 of the 7,211 both-rendered STIX Two documents
carry a `<text>` element, and 2,457 of the 13,951 own-font documents do.
MathJax writes a character its bundled SVG font lacks (a mathtext variant
the font package omits, an unknown character, an explicit-font `mtext`) as
`<text>` for the page's fonts to measure and draw, and the canon renderer's
DOM-less liteDOM adaptor has no text metrics: MathJax sizes the box from
its unknown-character defaults (0.6 em wide, 0.95 em high per character),
not from a glyph. On the STIX Two rows 1,104 of the 1,110 fell below 95 %
(21 against a blank logifos render) and 6 reached 99 %. With the class
excluded the compared set is 5,717 documents per STIX Two row (10,725
own-font default, 10,743 own-font profile). Receipt-11 (logifos 0.1.15,
rs#346) applied the profile's display convention to nested rows, moving
the profile rows from 2,871 to 2,911 at >= 99 %. Receipt-12 (logifos 0.1.16)
moved the conversion boundary to plurimath 0.1.11, whose MathML reader
keeps `<mfenced>`'s default comma separator (plurimath-rs#101): the
profile rows moved from 2,911 to 2,973 at >= 99 % (plurimath-testsuite 777
to 833, mathjax 638 to 640, lasem 97 to 99, webkit-mathml 1,398 to 1,400)
and from 2,676 to 2,614 below 95 %, the median ink difference fell from
0.0044 to 0, and the default STIX Two rows kept their bands (1,747 at
>= 99 %, 3,851 below 95 %; median ink difference 0.5928 to 0.5836).
Receipt-13 (logifos 0.1.17) moved the conversion boundary to plurimath
0.1.12, whose MathML reader keeps a plain `<mspace>` as
`Math::Function::Mspace` with the authored `width`, `height` and `depth`
(plurimath-rs#106): the profile rows moved from 2,973 to 3,434 at >= 99 %
(mathjax 640 to 954, webkit-mathml 1,400 to 1,546, lasem 99 to 100), from
128 to 138 in the 95-99 % band and from 2,614 to 2,139 below 95 %, the
median ink difference stayed at 0; the default STIX Two rows moved from
1,747 to 1,774 at >= 99 % and from 3,851 to 3,809 below 95 % (median ink
difference 0.5836 to 0.4247); the own-font default median ink difference
moved from 0.7176 to 0.6474 and the own-font profile median from 0.6335 to
0.5757. Receipt-14 (logifos 0.1.18) decoded the CSS Color 4 named colours
and MathJax's zero extent for a non-length mspace spelling (rs#369),
returning the logifos refusal count from 473 to 468, both rendered to
7,180 and the compared set to 5,715 (four of the recovered documents score
below 95 % and one is multi-line, not compared). Receipt-15 (logifos 0.1.19)
added the profile's style presentation hints (visibility, mathsize;
rs#314), the accent, limit and stretchy-delimiter placement rules (rs#360)
and the inline integral identifier class (rs#357): the profile rows moved
from 3,434 to 3,622 at >= 99 % (webkit-mathml 1,546 to 1,702,
plurimath-testsuite 833 to 861, mathjax 954 to 957, lasem 100 to 101),
from 138 to 60 in the 95-99 % band and from 2,143 to 2,033 below 95 %, the
median ink difference stayed at 0; the default rows stayed at 1,774 / 128 /
3,813 (median ink difference 0.4247) and the own-font profile median ink
difference moved from 0.5759 to 0.5651. Receipt-16 (logifos 0.1.20) added
the mtable attributes and row-relative cell boxes (rs#358) and the
menclose/mpadded/mphantom residuals (rs#361): the profile rows moved from
3,622 to 3,760 at >= 99 % (mathjax 957 to 1,070, lasem 101 to 109,
webkit-mathml 1,702 to 1,719), from 60 to 47 in the 95-99 % band and from
2,033 to 1,913 below 95 %, the median ink difference stayed at 0; the
default rows' below-95 % count moved from 3,813 to 3,818 (1,774 at >= 99 %
unchanged; median ink difference 0.4247); the own-font profile median ink
difference moved from 0.5651 to 0.5545 and the own-font default from
0.6474 to 0.6476; ten previously refused documents returned (refusals 468
to 458, both rendered 7,180 to 7,190, compared set 5,715 to 5,720).
Receipt-17 (logifos 0.1.21) adds the operator dictionary, the fenced-row
Inner class and the token spacing (rs#359): the profile rows move from
3,760 to 4,104 at >= 99 % (plurimath-testsuite 861 to 1,183, lasem 109 to
115, mathjax 1,070 to 1,083, webkit-mathml 1,719 to 1,722), from 47 to 41
in the 95-99 % band and from 1,913 to 1,575 below 95 %, the median ink
difference stays at 0; the default rows are unchanged (1,774 / 128 /
3,818; median ink difference 0.4247) and the own-font profile median ink
difference moves from 0.5545 to 0.5334. Receipt-18 (logifos 0.1.22) adds
the integral and sum script/limit placement from the source (rs#313) and
the malformed and empty MathML recovery into the merror box (rs#315): the
profile rows move from 4,104 to 4,110 at >= 99 % (mathjax 1,083 to 1,088,
lasem 115 to 116), from 1,575 to 1,569 below 95 %, the median ink difference
stays at 0; the merror recovery returns twenty-four previously refused
documents to the STIX Two rows (logifos refusals 458 to 434, both rendered
7,190 to 7,214), all of them in the not-compared classes, and seventy-five
on the own-font rows (refusals 1,060 to 1,012; both rendered 13,911 to
13,959); the default rows are unchanged (1,774 / 128 / 3,818; median ink
difference 0.4247) and the own-font profile median ink difference stays at
0.5334 (the own-font default at 0.6476); the speech narrator gains the
ClearSpeak rules and Euro Braille (rs#364, alt text only). Receipt-19
(logifos 0.1.23) moves the conversion boundary to plurimath 0.1.13, which
reads presentation attributes and CSS `style` declarations into the
presentation hints, skips the styled wrapper on structural rows and keeps
`mathvariant` on `mrow` (plurimath-rs#108, #109), and adds the line-breaking
and display-overflow options (rs#286, rs#362): the profile rows move from
4,110 to 4,236 at >= 99 % (mathjax 1,088 to 1,183, webkit-mathml 1,722 to
1,745, lasem 116 to 124), from 41 to 46 in the 95-99 % band and from 1,569
to 1,432 below 95 %, the median ink difference stays at 0; the default
rows move from 1,774 to 1,834 at >= 99 % and from 3,818 to 3,747 below
95 % (median ink difference 0.4247 to 0.3962); the own-font profile median
ink difference moves from 0.5334 to 0.5122 and the own-font default from
0.6476 to 0.6323. The new conversion also exposes seven mathjax-corpus
documents whose `style` colour spellings (`rgba(...)`, an unmapped name)
the wire decode refuses (refusals 434 to 441, both rendered 7,214 to
7,207, compared set 5,720 to 5,714); the decode fix — `rgb()`/`rgba()`
parsing and ignoring an unparsable colour as MathJax does — follows.
Receipt-20 (logifos 0.1.24) adds the token identity, authored spacing and
variant residuals (rs#359 follow-up) and decodes the CSS `rgb()`/`rgba()`
colour spellings and ignored unmapped colour names (rs#402): the profile
rows move from 4,236 to 4,451 at >= 99 % (plurimath-testsuite 1,183 to
1,288, webkit-mathml 1,745 to 1,820, mathjax 1,183 to 1,215, lasem 124 to
127), from 46 to 25 in the 95-99 % band and from 1,432 to 1,241 below
95 %, the median ink difference stays at 0; the default rows move from
1,834 to 1,836 at >= 99 % and from 3,747 to 3,751 below 95 % (median ink
difference 0.3962 unchanged); the own-font profile median ink difference
moves from 0.5122 to 0.5062 and the own-font default from 0.6323 to
0.6321. Seven rgb()/rgba() documents return (mathjax refusals 50 to 43);
six webkit-mathml documents the token residuals newly refuse with
`RESOURCE_LIMIT` (layout budget exceeded) — a stretchy `DoubleVerticalBar`
and the overflow-crash operator, filed as logifos-rs#408 (webkit-mathml
refusals 265 to 271; the STIX Two refusal count 441 to 440 net).
Receipt-21 (logifos 0.1.25) adds the `<mfenced>` attribute defaults, fence
classes and spacing (rs#393): the profile rows move from 4,451 to 4,650 at
>= 99 % (mathjax 1,215 to 1,400, plurimath-testsuite 1,288 to 1,295,
webkit-mathml 1,820 to 1,824, lasem 127 to 130), from 25 to 21 in the
95-99 % band and from 1,241 to 1,046 below 95 %, the median ink difference
stays at 0; the default rows are unchanged (1,836 / 133 / 3,751; median
ink difference 0.3962) and the own-font profile median ink difference
moves from 0.5062 to 0.5045; the refusal count is unchanged (440).

Receipt-22 (logifos 0.1.26) adds the MathJax profile's script and fraction
residuals (rs#360) and returns the six webkit-mathml documents the long
`<mo>` spellings refused (rs#408): the profile rows move from 4,650 to
4,839 at >= 99 % (mathjax 1,400 to 1,445, webkit-mathml 1,824 to 1,884,
plurimath-testsuite 1,295 to 1,365, lasem 130 to 144), from 21 to 20 in the
95-99 % band and from 1,046 to 861 below 95 %, the median ink difference
stays at 0; the default rows are unchanged (1,836 / 133 / 3,751; median
ink difference 0.3962; size ratio 1.424) and the own-font profile rows
move from 418 to 420 at >= 99 % and from 10,189 to 10,199 below 95 %
(median ink difference 0.5045 to 0.4963, size ratio 1.1631 to 1.1642);
the webkit-mathml profile refusals return from 271 to 265 (refusals 440
to 434, both rendered 7,211 to 7,214; the own-font profile refusals
1,015 to 1,003).

Receipt-23 (logifos 0.1.28) adds the MathJax profile's row classes, fence
stretch limits and line boxes: the profile rows move from 4,839 to 4,977
at >= 99 % (mathjax 1,445 to 1,481, webkit-mathml 1,884 to 1,893,
plurimath-testsuite 1,365 to 1,456, lasem 144 to 146), stay at 20 in the
95-99 % band and fall from 861 to 723 below 95 %, the median ink
difference stays at 0; the default rows are unchanged (1,836 / 133 /
3,751; median ink difference 0.3962; size ratio 1.424) and the own-font
profile rows move from 420 to 421 at >= 99 % and from 10,199 to 10,197
below 95 % (median ink difference 0.4963 to 0.483, size ratio 1.1642 to
1.1644); the profile refusals stay at 434 (both rendered 7,214; the
own-font profile refusals stay at 1,003).

The blank-document rule of receipt-8 (rs#337) still holds: a document where
neither raster draws ink has no disagreeing pixel and scores agreement 1
instead of 0 (mostly `mphantom`, `mspace`-only and empty rows where both
engines draw nothing); a blank logifos render against a document MathJax
inks (mostly `mspace` with a `mathbackground`) still scores below 95 %. A
document whose MathJax SVG embeds HTML the rasterizer cannot parse (an
`<annotation-xml>` rendered in a `foreignObject`) is counted as rendered,
not compared. The remaining disagreements are the profile's other
constructs — `mstyle` sizes and attributes, `maction`, error recovery
(rs#315), line breaking (rs#286) — and the conversion's remaining drops
(`style` and `mathsize`, the `Int`/`Oint` limits form).

The **own-font rows** compare different faces (MathJax New Computer Modern
against STIX Two Math or Cambria Math): the median ink difference is 0.48
under the profile (0.63 without).

Logifos's SVGs are close in size: the median byte ratio is 1.16 on the
own-font rows and 1.44 on the STIX Two rows under the profile (1.16 and
1.42 without) — both emissions round coordinates to thousandths, and the
profile shares identical outlines under `<defs>`.

[The logifos 0.1.28 receipt-23 (row classes, fence stretch limits and line boxes)](../benchmarks/published/results/2027-01-02-conformance-23.md)
· [the logifos 0.1.26 receipt-22 (script and fraction residuals, long-mo spelling fix, rs#360, rs#408)](../benchmarks/published/results/2027-01-01-conformance-22.md)
· [the logifos 0.1.25 receipt-21 (mfenced attribute defaults, fence classes and spacing, rs#393)](../benchmarks/published/results/2027-01-01-conformance-21.md)
· [the logifos 0.1.24 receipt-20 (token residuals, rgb()/rgba() colours, unmapped colour names ignored)](../benchmarks/published/results/2027-01-01-conformance-20.md)
· [the logifos 0.1.23 receipt-19 (presentation attributes, CSS style declarations, line breaking and overflow options)](../benchmarks/published/results/2027-01-01-conformance-19.md)
· [the logifos 0.1.22 receipt-18 (integral/sum script and limit placement, merror recovery, speech rules)](../benchmarks/published/results/2027-01-01-conformance-18.md)
· [the logifos 0.1.21 receipt-17 (operator dictionary, fenced-row Inner class and token spacing, rs#359)](../benchmarks/published/results/2027-01-01-conformance-17.md)
· [the logifos 0.1.20 receipt-16 (mtable attributes and row-relative cells, menclose/mpadded/mphantom residuals)](../benchmarks/published/results/2027-01-01-conformance-16.md)
· [the logifos 0.1.19 receipt-15 (style hints, accent/limit placement, inline integral class)](../benchmarks/published/results/2027-01-01-conformance-15.md)
· [the logifos 0.1.18 receipt-14 (CSS named colours and zero mspace extents, rs#369)](../benchmarks/published/results/2026-12-31-conformance-14.md)
· [the logifos 0.1.17 receipt-13 (mspace extents, plurimath 0.1.12)](../benchmarks/published/results/2026-12-31-conformance-13.md)
· [the logifos 0.1.16 receipt-12 (mfenced default comma separator)](../benchmarks/published/results/2026-12-31-conformance-12.md)
· [the logifos 0.1.15 receipt-11 (nested-row display convention, rs#346)](../benchmarks/published/results/2026-12-31-conformance-11.md)
· [the logifos 0.1.14 receipt-10 (the text-fallback class, rs#338)](../benchmarks/published/results/2026-12-31-conformance-10.md)
· [the logifos 0.1.14 receipt (token mathvariant)](../benchmarks/published/results/2026-12-31-conformance-9.md)
· [the logifos 0.1.13 receipt (receipt-8, blank-document rule)](../benchmarks/published/results/2026-12-30-conformance-8.md)
· [the first logifos 0.1.13 receipt (receipt-7)](../benchmarks/published/results/2026-12-30-conformance-7.md)
· [the logifos 0.1.12 receipt of the same UTC day](../benchmarks/published/results/2026-12-30-conformance-6.md)
· [the logifos 0.1.11 receipt](../benchmarks/published/results/2026-12-30-conformance-5.md)
· [the logifos 0.1.9 receipt of the same UTC day](../benchmarks/published/results/2026-12-29-conformance-4.md)
· [the logifos 0.1.7 receipt of the same UTC day](../benchmarks/published/results/2026-12-29-conformance-3.md)
· [the logifos 0.1.6 receipt](../benchmarks/published/results/2026-12-29-conformance-2.md)
· [the logifos 0.1.5 receipt](../benchmarks/published/results/2026-12-29-conformance.md)
· [`benchmarks/published/README.md`](../benchmarks/published/README.md)
