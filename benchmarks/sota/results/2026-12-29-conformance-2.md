# Visual conformance receipt, 2026-12-29

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink; the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line) or whose raster would exceed 64,000,000 pixels is counted as rendered and not compared. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.6 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
