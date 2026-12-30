# Visual conformance receipt, 2026-12-30

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, or whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject) is counted as rendered and not compared. A MathJax <text> element (a character its SVG font lacks) is rasterized with the pinned STIX Two Math face. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.13 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 92 | 5 | 1846 | 0.8528 | 1.0974 | 0.9429 | 0.8056 | 52, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 399 | 15 | 1532 | 0.8304 | 1.4167 | 0.9895 | 0.8274 | 52, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 98 | 4 | 1841 | 0.814 | 1.073 | 0.9233 | 0.9231 | 52, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 635 | 5 | 1306 | 0.7744 | 1.286 | 1 | 1 | 52, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1996 | 122 | 5 | 1 | 93 | 1 | 1774 | 0.8514 | 1.227 | 0.9464 | 0.7687 | 154, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2021 | 122 | 5 | 1 | 95 | 3 | 1795 | 0.8111 | 1.077 | 0.9189 | 0.9091 | 129, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 0 | 1692 | 0.7097 | 1.2762 | 0.9415 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 287 | 14 | 1391 | 0.6239 | 1.6457 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 0 | 14 | 1678 | 0.622 | 1.2001 | 0.9514 | 0.9836 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 756 | 21 | 915 | 0.2581 | 1.608 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.7336 | 1.3186 | 0.9789 | 0.9898 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 0 | 0 | 1685 | 0.6459 | 1.2436 | 0.9657 | 0.9663 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 84 | 8 | 2609 | 0.6589 | 1.126 | 0.8769 | 0.8041 | 290, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 647 | 58 | 2168 | 0.4457 | 1.2857 | 0.982 | 0.9859 | 290, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 85 | 14 | 2602 | 0.6434 | 1.2064 | 0.871 | 0.9286 | 290, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 970 | 67 | 1836 | 0.2848 | 1.3957 | 1 | 1 | 290, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2740 | 90 | 0 | 0 | 84 | 1 | 2565 | 0.6606 | 1.1505 | 0.8837 | 0.875 | 351, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2742 | 90 | 0 | 0 | 85 | 4 | 2563 | 0.6454 | 1.2091 | 0.8837 | 0.9399 | 349, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13861 | 680 | 10 | 2 | 357 | 15 | 12797 | 0.7489 | 1.2229 | 0.9315 | 0.9265 | 1110, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7180 | 349 | 5 | 1 | 1353 | 87 | 5385 | 0.661 | 1.4873 | 0.998 | 1 | 468, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13888 | 680 | 10 | 2 | 367 | 40 | 12789 | 0.6705 | 1.1865 | 0.9263 | 0.9444 | 1083, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7180 | 349 | 5 | 1 | 2443 | 97 | 4285 | 0.4134 | 1.4698 | 1 | 1 | 468, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5657 | 5629 | 5629 | 0.9951 |
| mo | 4707 | 4691 | 4684 | 0.9966 |
| mtext | 4242 | 4203 | 4196 | 0.9908 |
| mn | 3384 | 3380 | 3379 | 0.9988 |
| mspace | 2185 | 1969 | 1967 | 0.9011 |
| mfenced | 1080 | 1078 | 1078 | 0.9981 |
| mfrac | 992 | 982 | 982 | 0.9899 |
| mtable | 974 | 934 | 934 | 0.9589 |
| mtd | 962 | 922 | 922 | 0.9584 |
| msup | 841 | 837 | 837 | 0.9952 |
| mtr | 826 | 786 | 786 | 0.9516 |
| mstyle | 783 | 762 | 760 | 0.9732 |
| mover | 691 | 687 | 687 | 0.9942 |
| mmultiscripts | 604 | 604 | 604 | 1 |
| mprescripts | 506 | 506 | 506 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3276 | 3276 | 3271 | 1 |
| mi | 1782 | 1772 | 1772 | 0.9944 |
| mo | 1030 | 1026 | 1019 | 0.9961 |
| mspace | 730 | 696 | 696 | 0.9534 |
| mtable | 693 | 673 | 673 | 0.9711 |
| mstyle | 623 | 602 | 600 | 0.9663 |
| mmultiscripts | 569 | 569 | 569 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 442 | 438 | 438 | 0.991 |
| mfrac | 412 | 408 | 408 | 0.9903 |
| msup | 405 | 405 | 405 | 1 |
| mn | 370 | 366 | 366 | 0.9892 |
| munder | 282 | 282 | 282 | 1 |
| menclose | 274 | 272 | 271 | 0.9927 |
| msqrt | 256 | 256 | 256 | 1 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2851 | 2467 | 2453 | 0.8653 |
| mo | 2381 | 2165 | 2152 | 0.9093 |
| mtext | 2330 | 1669 | 1597 | 0.7163 |
| mn | 1697 | 1518 | 1516 | 0.8945 |
| mspace | 1096 | 985 | 985 | 0.8987 |
| mfenced | 541 | 539 | 538 | 0.9963 |
| mfrac | 496 | 491 | 491 | 0.9899 |
| mtable | 498 | 475 | 475 | 0.9538 |
| mtd | 492 | 472 | 472 | 0.9593 |
| mtr | 424 | 404 | 404 | 0.9528 |
| msup | 423 | 401 | 398 | 0.948 |
| mover | 364 | 362 | 358 | 0.9945 |
| mstyle | 395 | 331 | 330 | 0.838 |
| mmultiscripts | 309 | 304 | 303 | 0.9838 |
| mprescripts | 260 | 258 | 257 | 0.9923 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1827 | 1237 | 1171 | 0.6771 |
| mi | 892 | 587 | 577 | 0.6581 |
| mo | 517 | 475 | 475 | 0.9188 |
| mspace | 367 | 349 | 349 | 0.951 |
| mtable | 356 | 346 | 346 | 0.9719 |
| mmultiscripts | 290 | 286 | 285 | 0.9862 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mstyle | 314 | 250 | 250 | 0.7962 |
| mover | 239 | 237 | 233 | 0.9916 |
| mfrac | 206 | 204 | 204 | 0.9903 |
| msup | 204 | 185 | 182 | 0.9069 |
| munder | 144 | 142 | 142 | 0.9861 |
| menclose | 137 | 135 | 134 | 0.9854 |
| msqrt | 127 | 127 | 127 | 1 |
| munderover | 124 | 124 | 124 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5661 | 5629 | 5629 | 0.9943 |
| mo | 4734 | 4718 | 4708 | 0.9966 |
| mtext | 4267 | 4228 | 4205 | 0.9909 |
| mn | 3384 | 3376 | 3352 | 0.9976 |
| mspace | 2193 | 1979 | 1977 | 0.9024 |
| mfenced | 1080 | 1078 | 1078 | 0.9981 |
| mfrac | 992 | 982 | 978 | 0.9899 |
| mtable | 974 | 934 | 933 | 0.9589 |
| mtd | 962 | 922 | 921 | 0.9584 |
| msup | 841 | 837 | 822 | 0.9952 |
| mtr | 826 | 786 | 785 | 0.9516 |
| mstyle | 785 | 764 | 762 | 0.9732 |
| mover | 716 | 712 | 712 | 0.9944 |
| mmultiscripts | 604 | 604 | 601 | 1 |
| mprescripts | 506 | 506 | 506 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 3276 | 3276 | 3269 | 1 |
| mi | 1782 | 1772 | 1772 | 0.9944 |
| mo | 1032 | 1028 | 1019 | 0.9961 |
| mspace | 730 | 696 | 696 | 0.9534 |
| mtable | 693 | 673 | 672 | 0.9711 |
| mstyle | 623 | 602 | 600 | 0.9663 |
| mmultiscripts | 569 | 569 | 566 | 1 |
| mfenced | 504 | 504 | 504 | 1 |
| mover | 467 | 463 | 463 | 0.9914 |
| mfrac | 412 | 410 | 410 | 0.9951 |
| msup | 405 | 405 | 390 | 1 |
| mn | 370 | 366 | 366 | 0.9892 |
| munder | 282 | 282 | 282 | 1 |
| menclose | 274 | 266 | 266 | 0.9708 |
| msqrt | 256 | 256 | 256 | 1 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2851 | 1804 | 1782 | 0.6328 |
| mo | 2381 | 1631 | 1613 | 0.685 |
| mtext | 2330 | 1529 | 1453 | 0.6562 |
| mn | 1697 | 1052 | 1033 | 0.6199 |
| mspace | 1096 | 981 | 981 | 0.8951 |
| mfenced | 541 | 510 | 509 | 0.9427 |
| mtable | 498 | 406 | 398 | 0.8153 |
| mtd | 492 | 401 | 393 | 0.815 |
| mfrac | 496 | 370 | 368 | 0.746 |
| mtr | 424 | 334 | 326 | 0.7877 |
| msup | 423 | 324 | 321 | 0.766 |
| mover | 364 | 306 | 299 | 0.8407 |
| mstyle | 395 | 273 | 273 | 0.6911 |
| munder | 242 | 193 | 193 | 0.7975 |
| mphantom | 285 | 191 | 191 | 0.6702 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1827 | 1186 | 1118 | 0.6492 |
| mi | 892 | 449 | 446 | 0.5034 |
| mspace | 367 | 349 | 349 | 0.951 |
| mo | 517 | 309 | 302 | 0.5977 |
| mtable | 356 | 296 | 295 | 0.8315 |
| mfenced | 253 | 226 | 225 | 0.8933 |
| mstyle | 314 | 210 | 210 | 0.6688 |
| mover | 239 | 201 | 194 | 0.841 |
| mmultiscripts | 290 | 158 | 158 | 0.5448 |
| mfrac | 206 | 136 | 136 | 0.6602 |
| msup | 204 | 126 | 126 | 0.6176 |
| munder | 144 | 106 | 106 | 0.7361 |
| menclose | 137 | 105 | 104 | 0.7664 |
| msubsup | 123 | 96 | 96 | 0.7805 |
| munderover | 124 | 80 | 80 | 0.6452 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
