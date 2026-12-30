# Visual conformance receipt, 2026-12-30

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink; the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, or whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject) is counted as rendered and not compared. A MathJax <text> element (a character its SVG font lacks) is rasterized with the pinned STIX Two Math face. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.13 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 1 | 313 | 0.7447 | 1.2696 | 0.9615 | 0.9894 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 79 | 4 | 230 | 0.6033 | 1.6169 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 0 | 314 | 0.8933 | 1.6998 | 1 | 0.9309 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 0 | 0 | 314 | 0.7791 | 1.3058 | 0.9699 | 0.9786 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 0 | 5 | 1938 | 0.8917 | 1.0974 | 0.9429 | 0.8056 | 52, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 306 | 15 | 1625 | 0.8784 | 1.4167 | 0.9895 | 0.8274 | 52, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 4 | 4 | 1935 | 0.8204 | 1.073 | 0.9233 | 0.9231 | 52, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 540 | 5 | 1401 | 0.7894 | 1.286 | 1 | 1 | 52, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1996 | 122 | 5 | 1 | 1 | 1 | 1866 | 0.901 | 1.227 | 0.9464 | 0.7687 | 154, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2021 | 122 | 5 | 1 | 1 | 3 | 1889 | 0.8203 | 1.077 | 0.9189 | 0.9091 | 129, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 0 | 1692 | 0.7097 | 1.2762 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 287 | 14 | 1391 | 0.6239 | 1.6457 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 14 | 1678 | 0.622 | 1.2001 | 0.9514 | 0.9836 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 749 | 21 | 922 | 0.264 | 1.608 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.7336 | 1.3186 | 0.9789 | 0.9898 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.6459 | 1.2436 | 0.9657 | 0.9663 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 0 | 8 | 2693 | 0.6842 | 1.126 | 0.8769 | 0.8041 | 290, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 563 | 58 | 2252 | 0.5551 | 1.2857 | 0.982 | 0.9859 | 290, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 2 | 14 | 2685 | 0.6645 | 1.2064 | 0.871 | 0.9286 | 290, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 887 | 67 | 1919 | 0.3577 | 1.3957 | 1 | 1 | 290, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2740 | 90 | 0 | 0 | 0 | 1 | 2649 | 0.68 | 1.1505 | 0.8837 | 0.875 | 351, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2742 | 90 | 0 | 0 | 2 | 4 | 2646 | 0.6631 | 1.2091 | 0.8837 | 0.9399 | 349, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13861 | 680 | 10 | 2 | 1 | 15 | 13153 | 0.7747 | 1.2229 | 0.9315 | 0.9265 | 1110, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7180 | 349 | 5 | 1 | 1174 | 87 | 5564 | 0.6933 | 1.4873 | 0.998 | 1 | 468, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13888 | 680 | 10 | 2 | 9 | 40 | 13147 | 0.6885 | 1.1865 | 0.9263 | 0.9444 | 1083, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7180 | 349 | 5 | 1 | 2256 | 97 | 4472 | 0.4975 | 1.4698 | 1 | 1 | 468, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5657 | 5657 | 5657 | 1 |
| mo | 4707 | 4707 | 4700 | 1 |
| mtext | 4242 | 4241 | 4234 | 0.9998 |
| mn | 3384 | 3384 | 3383 | 1 |
| mspace | 2185 | 2185 | 2183 | 1 |
| mfenced | 1080 | 1080 | 1080 | 1 |
| mfrac | 992 | 992 | 992 | 1 |
| mtable | 974 | 974 | 974 | 1 |
| mtd | 962 | 962 | 962 | 1 |
| msup | 841 | 841 | 841 | 1 |
| mtr | 826 | 826 | 826 | 1 |
| mstyle | 783 | 782 | 780 | 0.9987 |
| mover | 691 | 691 | 691 | 1 |
| mmultiscripts | 604 | 604 | 604 | 1 |
| mphantom | 552 | 552 | 551 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3276 | 3276 | 3271 | 1 |
| mi | 1782 | 1782 | 1782 | 1 |
| mo | 1030 | 1030 | 1023 | 1 |
| mspace | 730 | 730 | 730 | 1 |
| mtable | 693 | 693 | 693 | 1 |
| mstyle | 623 | 622 | 620 | 0.9984 |
| mmultiscripts | 569 | 569 | 569 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 442 | 442 | 442 | 1 |
| mfrac | 412 | 412 | 412 | 1 |
| msup | 405 | 405 | 405 | 1 |
| mn | 370 | 370 | 370 | 1 |
| munder | 282 | 282 | 282 | 1 |
| mpadded | 276 | 276 | 276 | 1 |
| menclose | 274 | 274 | 273 | 1 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2851 | 2481 | 2467 | 0.8702 |
| mo | 2381 | 2173 | 2160 | 0.9126 |
| mtext | 2330 | 1689 | 1617 | 0.7249 |
| mn | 1697 | 1520 | 1518 | 0.8957 |
| mspace | 1096 | 1093 | 1093 | 0.9973 |
| mfenced | 541 | 540 | 539 | 0.9982 |
| mfrac | 496 | 496 | 496 | 1 |
| mtable | 498 | 495 | 495 | 0.994 |
| mtd | 492 | 492 | 492 | 1 |
| mtr | 424 | 424 | 424 | 1 |
| msup | 423 | 403 | 400 | 0.9527 |
| mover | 364 | 364 | 360 | 1 |
| mstyle | 395 | 341 | 340 | 0.8633 |
| mmultiscripts | 309 | 304 | 303 | 0.9838 |
| mphantom | 285 | 281 | 280 | 0.986 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1827 | 1237 | 1171 | 0.6771 |
| mi | 892 | 592 | 582 | 0.6637 |
| mo | 517 | 477 | 477 | 0.9226 |
| mspace | 367 | 366 | 366 | 0.9973 |
| mtable | 356 | 356 | 356 | 1 |
| mmultiscripts | 290 | 286 | 285 | 0.9862 |
| mstyle | 314 | 260 | 260 | 0.828 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mover | 239 | 239 | 235 | 1 |
| mfrac | 206 | 206 | 206 | 1 |
| msup | 204 | 185 | 182 | 0.9069 |
| munder | 144 | 142 | 142 | 0.9861 |
| mpadded | 138 | 137 | 137 | 0.9928 |
| menclose | 137 | 136 | 135 | 0.9927 |
| msqrt | 127 | 127 | 127 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5661 | 5661 | 5661 | 1 |
| mo | 4734 | 4734 | 4724 | 1 |
| mtext | 4267 | 4266 | 4243 | 0.9998 |
| mn | 3384 | 3380 | 3356 | 0.9988 |
| mspace | 2193 | 2193 | 2191 | 1 |
| mfenced | 1080 | 1080 | 1080 | 1 |
| mfrac | 992 | 990 | 986 | 0.998 |
| mtable | 974 | 974 | 973 | 1 |
| mtd | 962 | 962 | 961 | 1 |
| msup | 841 | 841 | 826 | 1 |
| mtr | 826 | 826 | 825 | 1 |
| mstyle | 785 | 784 | 782 | 0.9987 |
| mover | 716 | 716 | 716 | 1 |
| mmultiscripts | 604 | 604 | 601 | 1 |
| mphantom | 556 | 552 | 550 | 0.9928 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3276 | 3276 | 3269 | 1 |
| mi | 1782 | 1782 | 1782 | 1 |
| mo | 1032 | 1032 | 1023 | 1 |
| mspace | 730 | 730 | 730 | 1 |
| mtable | 693 | 693 | 692 | 1 |
| mstyle | 623 | 622 | 620 | 0.9984 |
| mmultiscripts | 569 | 569 | 566 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 467 | 467 | 467 | 1 |
| mfrac | 412 | 412 | 412 | 1 |
| msup | 405 | 405 | 390 | 1 |
| mn | 370 | 370 | 370 | 1 |
| munder | 282 | 282 | 282 | 1 |
| mpadded | 276 | 274 | 272 | 0.9928 |
| menclose | 274 | 268 | 268 | 0.9781 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2851 | 1820 | 1798 | 0.6384 |
| mo | 2381 | 1646 | 1628 | 0.6913 |
| mtext | 2330 | 1549 | 1473 | 0.6648 |
| mspace | 1096 | 1088 | 1088 | 0.9927 |
| mn | 1697 | 1054 | 1035 | 0.6211 |
| mfenced | 541 | 511 | 510 | 0.9445 |
| mtable | 498 | 426 | 418 | 0.8554 |
| mtd | 492 | 421 | 413 | 0.8557 |
| mfrac | 496 | 374 | 372 | 0.754 |
| mtr | 424 | 354 | 346 | 0.8349 |
| msup | 423 | 326 | 323 | 0.7707 |
| mover | 364 | 308 | 301 | 0.8462 |
| mstyle | 395 | 283 | 283 | 0.7165 |
| mphantom | 285 | 227 | 227 | 0.7965 |
| mpadded | 249 | 217 | 216 | 0.8715 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1827 | 1186 | 1118 | 0.6492 |
| mi | 892 | 454 | 451 | 0.509 |
| mspace | 367 | 366 | 366 | 0.9973 |
| mo | 517 | 318 | 311 | 0.6151 |
| mtable | 356 | 306 | 305 | 0.8596 |
| mfenced | 253 | 226 | 225 | 0.8933 |
| mstyle | 314 | 220 | 220 | 0.7006 |
| mover | 239 | 203 | 196 | 0.8494 |
| mmultiscripts | 290 | 158 | 158 | 0.5448 |
| mfrac | 206 | 137 | 137 | 0.665 |
| mpadded | 138 | 135 | 135 | 0.9783 |
| msup | 204 | 126 | 126 | 0.6176 |
| munder | 144 | 106 | 106 | 0.7361 |
| menclose | 137 | 106 | 105 | 0.7737 |
| msubsup | 123 | 96 | 96 | 0.7805 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
