# Visual conformance receipt, 2026-12-30

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink; the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line) or whose raster would exceed 64,000,000 pixels is counted as rendered and not compared. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.11 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 4.4249 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 5.6333 | 1 | 1 | 3, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 3, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 3, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 3.7411 | 0.9888 | 1.0154 | 3, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 3, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8923 | 3.0492 | 0.9722 | 0.9306 | 15, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 379 | 67 | 0 | 17 | 0 | 295 | 0.8759 | 3.9206 | 1.0018 | 0.9686 | 15, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 1 | 312 | 0.7474 | 1.2776 | 0.9623 | 0.99 | 15, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 379 | 67 | 0 | 77 | 3 | 232 | 0.6005 | 1.6183 | 1 | 1 | 15, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.8931 | 3.2471 | 1 | 0.9313 | 19, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 380 | 67 | 0 | 0 | 0 | 313 | 0.7751 | 1.3166 | 0.9702 | 0.9796 | 19, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2069 | 128 | 5 | 0 | 4 | 1932 | 0.9003 | 2.0017 | 0.943 | 0.8007 | 89, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 283 | 15 | 1641 | 0.8886 | 2.4251 | 0.9885 | 0.8171 | 89, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2069 | 128 | 5 | 4 | 3 | 1929 | 0.8204 | 1.0744 | 0.9287 | 0.9203 | 89, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2073 | 129 | 5 | 509 | 5 | 1425 | 0.8053 | 1.2849 | 1 | 0.9894 | 89, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1992 | 126 | 5 | 0 | 0 | 1861 | 0.9075 | 2.2727 | 0.9464 | 0.7647 | 191, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2017 | 126 | 5 | 0 | 2 | 1884 | 0.8203 | 1.0759 | 0.9189 | 0.9048 | 166, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 1692 | 0.7098 | 2.3281 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 287 | 14 | 1391 | 0.6115 | 3.065 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 14 | 1678 | 0.6236 | 1.2001 | 0.9514 | 0.9836 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 742 | 21 | 929 | 0.2901 | 1.608 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.7274 | 2.4237 | 0.9789 | 0.9894 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 1685 | 0.6472 | 1.2436 | 0.9657 | 0.9663 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2786 | 99 | 0 | 0 | 8 | 2679 | 0.9252 | 2.0515 | 0.8769 | 0.8105 | 347, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 559 | 58 | 2242 | 0.6837 | 2.3336 | 0.982 | 0.9855 | 347, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2786 | 99 | 0 | 2 | 14 | 2671 | 0.912 | 1.207 | 0.871 | 0.9286 | 347, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2961 | 102 | 0 | 881 | 67 | 1911 | 0.3769 | 1.3957 | 1 | 1 | 347, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2727 | 91 | 0 | 0 | 1 | 2635 | 0.9046 | 2.0816 | 0.8837 | 0.8889 | 408, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2729 | 91 | 0 | 2 | 4 | 2632 | 0.9075 | 1.2093 | 0.8837 | 0.938 | 406, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13825 | 690 | 10 | 0 | 13 | 13112 | 0.8364 | 2.2321 | 0.9314 | 0.9265 | 1310, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7162 | 354 | 5 | 1147 | 87 | 5569 | 0.7724 | 2.6394 | 0.9948 | 1 | 568, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13852 | 690 | 10 | 8 | 38 | 13106 | 0.7514 | 1.1874 | 0.9268 | 0.9444 | 1283, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7162 | 354 | 5 | 2210 | 96 | 4497 | 0.5372 | 1.4698 | 1 | 1 | 568, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5651 | 5651 | 5651 | 1 |
| mo | 4705 | 4705 | 4698 | 1 |
| mtext | 4238 | 4238 | 4233 | 1 |
| mn | 3360 | 3360 | 3359 | 1 |
| mspace | 2187 | 2187 | 2185 | 1 |
| mfenced | 1076 | 1076 | 1076 | 1 |
| mfrac | 996 | 996 | 996 | 1 |
| mtable | 972 | 972 | 972 | 1 |
| mtd | 962 | 962 | 962 | 1 |
| msup | 843 | 843 | 843 | 1 |
| mtr | 826 | 826 | 826 | 1 |
| mstyle | 785 | 785 | 785 | 1 |
| mover | 689 | 689 | 689 | 1 |
| mmultiscripts | 604 | 604 | 604 | 1 |
| mphantom | 556 | 556 | 555 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3276 | 3276 | 3271 | 1 |
| mi | 1784 | 1784 | 1784 | 1 |
| mo | 1030 | 1030 | 1023 | 1 |
| mspace | 730 | 730 | 730 | 1 |
| mtable | 691 | 691 | 691 | 1 |
| mstyle | 623 | 623 | 623 | 1 |
| mmultiscripts | 569 | 569 | 569 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 440 | 440 | 440 | 1 |
| mfrac | 416 | 416 | 416 | 1 |
| msup | 405 | 405 | 405 | 1 |
| mn | 370 | 370 | 370 | 1 |
| munder | 282 | 282 | 282 | 1 |
| mpadded | 278 | 278 | 278 | 1 |
| menclose | 276 | 276 | 275 | 1 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2848 | 2481 | 2467 | 0.8711 |
| mo | 2380 | 2172 | 2159 | 0.9126 |
| mtext | 2328 | 1697 | 1625 | 0.729 |
| mn | 1685 | 1516 | 1514 | 0.8997 |
| mspace | 1097 | 1094 | 1094 | 0.9973 |
| mfenced | 539 | 538 | 537 | 0.9981 |
| mfrac | 498 | 498 | 498 | 1 |
| mtable | 497 | 494 | 494 | 0.994 |
| mtd | 492 | 492 | 492 | 1 |
| mtr | 424 | 424 | 424 | 1 |
| msup | 424 | 404 | 401 | 0.9528 |
| mover | 363 | 363 | 359 | 1 |
| mstyle | 396 | 353 | 352 | 0.8914 |
| mmultiscripts | 309 | 304 | 303 | 0.9838 |
| mphantom | 287 | 286 | 285 | 0.9965 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1827 | 1237 | 1171 | 0.6771 |
| mi | 893 | 595 | 585 | 0.6663 |
| mo | 517 | 477 | 477 | 0.9226 |
| mspace | 367 | 366 | 366 | 0.9973 |
| mtable | 355 | 355 | 355 | 1 |
| mmultiscripts | 290 | 286 | 285 | 0.9862 |
| mstyle | 314 | 271 | 271 | 0.8631 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mover | 238 | 238 | 234 | 1 |
| mfrac | 208 | 208 | 208 | 1 |
| msup | 204 | 185 | 182 | 0.9069 |
| munder | 144 | 142 | 142 | 0.9861 |
| mpadded | 139 | 138 | 138 | 0.9928 |
| menclose | 138 | 137 | 136 | 0.9928 |
| msqrt | 127 | 127 | 127 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5655 | 5655 | 5655 | 1 |
| mo | 4732 | 4732 | 4722 | 1 |
| mtext | 4263 | 4263 | 4242 | 1 |
| mn | 3360 | 3356 | 3332 | 0.9988 |
| mspace | 2195 | 2195 | 2193 | 1 |
| mfenced | 1076 | 1076 | 1076 | 1 |
| mfrac | 996 | 994 | 990 | 0.998 |
| mtable | 972 | 972 | 971 | 1 |
| mtd | 962 | 962 | 961 | 1 |
| msup | 843 | 843 | 828 | 1 |
| mtr | 826 | 826 | 825 | 1 |
| mstyle | 787 | 787 | 787 | 1 |
| mover | 714 | 714 | 714 | 1 |
| mmultiscripts | 604 | 604 | 601 | 1 |
| mphantom | 560 | 556 | 554 | 0.9929 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3276 | 3276 | 3269 | 1 |
| mi | 1784 | 1784 | 1784 | 1 |
| mo | 1032 | 1032 | 1023 | 1 |
| mspace | 730 | 730 | 730 | 1 |
| mtable | 691 | 691 | 690 | 1 |
| mstyle | 623 | 623 | 623 | 1 |
| mmultiscripts | 569 | 569 | 566 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 465 | 465 | 465 | 1 |
| mfrac | 416 | 416 | 416 | 1 |
| msup | 405 | 405 | 390 | 1 |
| mn | 370 | 370 | 370 | 1 |
| munder | 282 | 282 | 282 | 1 |
| mpadded | 278 | 276 | 274 | 0.9928 |
| menclose | 276 | 270 | 270 | 0.9783 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2848 | 1838 | 1817 | 0.6454 |
| mo | 2380 | 1647 | 1629 | 0.692 |
| mtext | 2328 | 1563 | 1487 | 0.6714 |
| mspace | 1097 | 1089 | 1089 | 0.9927 |
| mn | 1685 | 1050 | 1032 | 0.6231 |
| mfenced | 539 | 509 | 508 | 0.9443 |
| mtable | 497 | 422 | 414 | 0.8491 |
| mtd | 492 | 419 | 411 | 0.8516 |
| mfrac | 498 | 376 | 375 | 0.755 |
| mtr | 424 | 352 | 344 | 0.8302 |
| msup | 424 | 327 | 324 | 0.7712 |
| mover | 363 | 309 | 302 | 0.8512 |
| mstyle | 396 | 298 | 298 | 0.7525 |
| mpadded | 254 | 236 | 236 | 0.9291 |
| mphantom | 287 | 233 | 233 | 0.8118 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1827 | 1190 | 1122 | 0.6513 |
| mi | 893 | 468 | 466 | 0.5241 |
| mspace | 367 | 366 | 366 | 0.9973 |
| mo | 517 | 319 | 312 | 0.617 |
| mtable | 355 | 302 | 301 | 0.8507 |
| mstyle | 314 | 232 | 232 | 0.7389 |
| mfenced | 253 | 226 | 225 | 0.8933 |
| mover | 238 | 204 | 197 | 0.8571 |
| mmultiscripts | 290 | 159 | 159 | 0.5483 |
| mfrac | 208 | 139 | 139 | 0.6683 |
| mpadded | 139 | 136 | 136 | 0.9784 |
| msup | 204 | 126 | 126 | 0.6176 |
| menclose | 138 | 107 | 106 | 0.7754 |
| munder | 144 | 106 | 106 | 0.7361 |
| msubsup | 123 | 96 | 96 | 0.7805 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
