# Visual conformance receipt, 2026-12-30

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink; the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, or whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject) is counted as rendered and not compared. A MathJax <text> element (a character its SVG font lacks) is rasterized with the pinned STIX Two Math face. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.12 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5661 | 5661 | 5661 | 1 |
| mo | 4709 | 4709 | 4702 | 1 |
| mtext | 4240 | 4239 | 4232 | 0.9998 |
| mn | 3390 | 3390 | 3389 | 1 |
| mspace | 2131 | 2131 | 2129 | 1 |
| mfenced | 1080 | 1080 | 1080 | 1 |
| mfrac | 996 | 996 | 996 | 1 |
| mtable | 974 | 974 | 974 | 1 |
| mtd | 962 | 962 | 962 | 1 |
| msup | 843 | 843 | 843 | 1 |
| mtr | 826 | 826 | 826 | 1 |
| mstyle | 785 | 784 | 782 | 0.9987 |
| mover | 691 | 691 | 691 | 1 |
| mmultiscripts | 604 | 604 | 604 | 1 |
| mphantom | 554 | 554 | 553 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3274 | 3274 | 3269 | 1 |
| mi | 1784 | 1784 | 1784 | 1 |
| mo | 1030 | 1030 | 1023 | 1 |
| mspace | 730 | 730 | 730 | 1 |
| mtable | 693 | 693 | 693 | 1 |
| mstyle | 623 | 622 | 620 | 0.9984 |
| mmultiscripts | 569 | 569 | 569 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 442 | 442 | 442 | 1 |
| mfrac | 416 | 416 | 416 | 1 |
| msup | 405 | 405 | 405 | 1 |
| mn | 370 | 370 | 370 | 1 |
| munder | 282 | 282 | 282 | 1 |
| menclose | 276 | 276 | 275 | 1 |
| msqrt | 256 | 256 | 256 | 1 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2853 | 2483 | 2469 | 0.8703 |
| mo | 2382 | 2174 | 2161 | 0.9127 |
| mtext | 2329 | 1689 | 1617 | 0.7252 |
| mn | 1700 | 1523 | 1521 | 0.8959 |
| mspace | 1069 | 1066 | 1066 | 0.9972 |
| mfenced | 541 | 540 | 539 | 0.9982 |
| mfrac | 498 | 498 | 498 | 1 |
| mtable | 498 | 495 | 495 | 0.994 |
| mtd | 492 | 492 | 492 | 1 |
| mtr | 424 | 424 | 424 | 1 |
| msup | 424 | 404 | 401 | 0.9528 |
| mover | 364 | 364 | 360 | 1 |
| mstyle | 396 | 343 | 342 | 0.8662 |
| mmultiscripts | 309 | 304 | 303 | 0.9838 |
| mphantom | 286 | 282 | 281 | 0.986 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1826 | 1236 | 1170 | 0.6769 |
| mi | 893 | 593 | 583 | 0.6641 |
| mo | 517 | 477 | 477 | 0.9226 |
| mspace | 367 | 366 | 366 | 0.9973 |
| mtable | 356 | 356 | 356 | 1 |
| mmultiscripts | 290 | 286 | 285 | 0.9862 |
| mstyle | 314 | 261 | 261 | 0.8312 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mover | 239 | 239 | 235 | 1 |
| mfrac | 208 | 208 | 208 | 1 |
| msup | 204 | 185 | 182 | 0.9069 |
| munder | 144 | 142 | 142 | 0.9861 |
| menclose | 138 | 137 | 136 | 0.9928 |
| msqrt | 127 | 127 | 127 | 1 |
| munderover | 124 | 124 | 124 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5665 | 5665 | 5665 | 1 |
| mo | 4736 | 4736 | 4726 | 1 |
| mtext | 4265 | 4264 | 4241 | 0.9998 |
| mn | 3390 | 3386 | 3362 | 0.9988 |
| mspace | 2139 | 2139 | 2137 | 1 |
| mfenced | 1080 | 1080 | 1080 | 1 |
| mfrac | 996 | 994 | 990 | 0.998 |
| mtable | 974 | 974 | 973 | 1 |
| mtd | 962 | 962 | 961 | 1 |
| msup | 843 | 843 | 828 | 1 |
| mtr | 826 | 826 | 825 | 1 |
| mstyle | 787 | 786 | 784 | 0.9987 |
| mover | 716 | 716 | 716 | 1 |
| mmultiscripts | 604 | 604 | 601 | 1 |
| mphantom | 558 | 554 | 552 | 0.9928 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3274 | 3274 | 3267 | 1 |
| mi | 1784 | 1784 | 1784 | 1 |
| mo | 1032 | 1032 | 1023 | 1 |
| mspace | 730 | 730 | 730 | 1 |
| mtable | 693 | 693 | 692 | 1 |
| mstyle | 623 | 622 | 620 | 0.9984 |
| mmultiscripts | 569 | 569 | 566 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 467 | 467 | 467 | 1 |
| mfrac | 416 | 416 | 416 | 1 |
| msup | 405 | 405 | 390 | 1 |
| mn | 370 | 370 | 370 | 1 |
| munder | 282 | 282 | 282 | 1 |
| menclose | 276 | 270 | 270 | 0.9783 |
| msqrt | 256 | 256 | 256 | 1 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2853 | 1838 | 1817 | 0.6442 |
| mo | 2382 | 1651 | 1633 | 0.6931 |
| mtext | 2329 | 1556 | 1480 | 0.6681 |
| mspace | 1069 | 1061 | 1061 | 0.9925 |
| mn | 1700 | 1059 | 1041 | 0.6229 |
| mfenced | 541 | 511 | 510 | 0.9445 |
| mtable | 498 | 426 | 418 | 0.8554 |
| mtd | 492 | 421 | 413 | 0.8557 |
| mfrac | 498 | 376 | 375 | 0.755 |
| mtr | 424 | 354 | 346 | 0.8349 |
| msup | 424 | 327 | 324 | 0.7712 |
| mover | 364 | 309 | 302 | 0.8489 |
| mstyle | 396 | 286 | 286 | 0.7222 |
| mphantom | 286 | 229 | 229 | 0.8007 |
| mpadded | 224 | 206 | 206 | 0.9196 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1826 | 1190 | 1122 | 0.6517 |
| mi | 893 | 465 | 463 | 0.5207 |
| mspace | 367 | 366 | 366 | 0.9973 |
| mo | 517 | 319 | 312 | 0.617 |
| mtable | 356 | 306 | 305 | 0.8596 |
| mfenced | 253 | 226 | 225 | 0.8933 |
| mstyle | 314 | 222 | 222 | 0.707 |
| mover | 239 | 204 | 197 | 0.8536 |
| mmultiscripts | 290 | 158 | 158 | 0.5448 |
| mfrac | 208 | 139 | 139 | 0.6683 |
| msup | 204 | 126 | 126 | 0.6176 |
| menclose | 138 | 107 | 106 | 0.7754 |
| mpadded | 110 | 107 | 107 | 0.9727 |
| munder | 144 | 106 | 106 | 0.7361 |
| msubsup | 123 | 96 | 96 | 0.7805 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
