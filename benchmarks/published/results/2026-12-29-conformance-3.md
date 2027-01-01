# Visual conformance receipt, 2026-12-29

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink; the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line) or whose raster would exceed 64,000,000 pixels is counted as rendered and not compared. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.7 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8073 | 2.3536 | 0.9664 | 0.9276 | 15, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 379 | 67 | 0 | 34 | 5 | 273 | 0.7902 | 3.0228 | 1 | 0.9814 | 15, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8931 | 3.2471 | 1 | 0.9313 | 19, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8414 | 2.4399 | 0.9719 | 0.9123 | 19, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.9003 | 2.0017 | 0.943 | 0.8007 | 89, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 283 | 15 | 1641 | 0.8886 | 2.4251 | 0.9885 | 0.8171 | 89, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.8716 | 1.8514 | 0.9429 | 0.8171 | 89, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 360 | 21 | 1558 | 0.8475 | 2.2197 | 1 | 0.8408 | 89, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1992 | 126 | 5 | 0 | 0 | 1861 | 0.9075 | 2.2727 | 0.9464 | 0.7647 | 191, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2017 | 126 | 5 | 0 | 0 | 1886 | 0.8693 | 1.781 | 0.9268 | 0.8 | 166, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 1692 | 0.7098 | 2.3281 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 287 | 14 | 1391 | 0.6115 | 3.065 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 14 | 1678 | 0.6482 | 2.2834 | 0.9514 | 0.9833 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 497 | 42 | 1153 | 0.4465 | 3.0028 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.7274 | 2.4237 | 0.9789 | 0.9894 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.6793 | 2.3218 | 0.9657 | 0.9444 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 8 | 2679 | 0.9252 | 2.0515 | 0.8769 | 0.8105 | 347, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 559 | 58 | 2242 | 0.6837 | 2.3336 | 0.982 | 0.9855 | 347, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 13 | 2674 | 0.9161 | 2.2095 | 0.8776 | 0.8767 | 347, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 697 | 60 | 2102 | 0.6518 | 2.4676 | 1 | 1 | 347, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2727 | 91 | 0 | 0 | 1 | 2635 | 0.9046 | 2.0816 | 0.8837 | 0.8889 | 408, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2729 | 91 | 0 | 0 | 3 | 2635 | 0.9098 | 2.1807 | 0.8865 | 0.9118 | 406, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13825 | 690 | 10 | 0 | 13 | 13112 | 0.8364 | 2.2321 | 0.9314 | 0.9265 | 1310, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7162 | 354 | 5 | 1147 | 87 | 5569 | 0.7724 | 2.6394 | 0.9948 | 1 | 568, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13852 | 690 | 10 | 0 | 34 | 13118 | 0.7924 | 2.1734 | 0.9276 | 0.9302 | 1283, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7162 | 354 | 5 | 1589 | 128 | 5086 | 0.661 | 2.6437 | 1 | 1 | 568, 1328 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
