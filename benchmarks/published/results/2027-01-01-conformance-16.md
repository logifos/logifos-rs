# Visual conformance receipt, 2027-01-01

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject), or whose MathJax SVG carries a <text> element is counted as rendered and not compared: a character its bundled SVG font lacks (a mathtext variant, an unknown character, an explicit-font mtext) is written as <text> for the page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no text metrics, so MathJax sizes it as a placeholder box (0.6 em wide, 0.95 em high per character). No system font is loaded. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.20 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | text fallback, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.8522 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 2.358 | 1 | 1 | 2, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 2, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 2.017 | 0.9888 | 1.0154 | 2, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 2, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8888 | 1.6185 | 0.9756 | 0.95 | 10, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 19 | 0 | 242 | 0.8713 | 2.1197 | 1.0079 | 1 | 10, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.7399 | 1.2688 | 0.9709 | 0.9921 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 109 | 2 | 150 | 0.215 | 1.6198 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8926 | 1.6768 | 1.0217 | 0.9598 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.7396 | 1.3053 | 0.9865 | 1 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2082 | 128 | 5 | 1 | 109 | 180 | 18 | 1641 | 0.7098 | 1.1211 | 0.983 | 1 | 43, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2086 | 129 | 5 | 1 | 125 | 416 | 17 | 1393 | 0.7648 | 1.39 | 1 | 0.9583 | 43, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2082 | 128 | 5 | 1 | 109 | 100 | 4 | 1735 | 0.6289 | 1.0918 | 0.9767 | 1.0109 | 43, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2086 | 129 | 5 | 1 | 125 | 1070 | 4 | 752 | 0 | 1.2903 | 1 | 1 | 43, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 2003 | 126 | 5 | 1 | 87 | 181 | 12 | 1591 | 0.7103 | 1.2352 | 0.9913 | 1 | 149, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2030 | 126 | 5 | 1 | 87 | 97 | 3 | 1711 | 0.6485 | 1.1046 | 0.9829 | 1 | 120, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.7001 | 1.3024 | 0.9505 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.5836 | 1.6645 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.5869 | 1.2162 | 0.9615 | 0.9848 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 861 | 28 | 714 | 0 | 1.624 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.7202 | 1.3088 | 0.9889 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.6346 | 1.2472 | 0.9783 | 0.9701 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2800 | 99 | 0 | 0 | 1018 | 125 | 30 | 1528 | 0.392 | 1.0199 | 0.963 | 0.9844 | 289, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2975 | 102 | 0 | 0 | 844 | 1051 | 97 | 881 | 0.0054 | 1.1537 | 1 | 1 | 289, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2800 | 99 | 0 | 0 | 1018 | 92 | 34 | 1557 | 0.3581 | 1.0971 | 0.963 | 1 | 289, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2975 | 102 | 0 | 0 | 844 | 1719 | 13 | 297 | 0 | 1.2688 | 1 | 1 | 289, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2746 | 91 | 0 | 0 | 995 | 121 | 24 | 1515 | 0.4901 | 0.9642 | 0.9841 | 0.9881 | 345, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2746 | 91 | 0 | 0 | 995 | 90 | 25 | 1545 | 0.4285 | 1.0572 | 0.9852 | 1 | 345, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13884 | 690 | 10 | 2 | 2457 | 611 | 84 | 10030 | 0.6476 | 1.1585 | 0.9737 | 1 | 1089, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7190 | 354 | 5 | 1 | 1110 | 1774 | 128 | 3818 | 0.4247 | 1.4244 | 1 | 1 | 458, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13911 | 690 | 10 | 2 | 2457 | 383 | 81 | 10288 | 0.5545 | 1.149 | 0.9756 | 1 | 1060, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7190 | 354 | 5 | 1 | 1110 | 3760 | 47 | 1913 | 0 | 1.4396 | 1 | 1 | 458, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5300 | 5272 | 5272 | 0.9947 |
| mo | 4360 | 4342 | 4325 | 0.9959 |
| mn | 2786 | 2780 | 2771 | 0.9978 |
| mtext | 2644 | 2605 | 2591 | 0.9852 |
| mspace | 2116 | 1646 | 1580 | 0.7779 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 922 | 914 | 914 | 0.9913 |
| mtable | 918 | 854 | 838 | 0.9303 |
| mtd | 902 | 838 | 822 | 0.929 |
| msup | 778 | 774 | 774 | 0.9949 |
| mtr | 788 | 740 | 736 | 0.9391 |
| mstyle | 656 | 635 | 633 | 0.968 |
| mover | 628 | 624 | 612 | 0.9936 |
| mphantom | 542 | 472 | 471 | 0.8708 |
| munder | 435 | 431 | 427 | 0.9908 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1808 | 1 |
| mi | 1725 | 1715 | 1715 | 0.9942 |
| mo | 976 | 972 | 967 | 0.9959 |
| mtable | 640 | 596 | 582 | 0.9313 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 479 | 0.9582 |
| mspace | 728 | 474 | 462 | 0.6511 |
| mover | 396 | 392 | 380 | 0.9899 |
| mfrac | 392 | 390 | 390 | 0.9949 |
| msup | 380 | 380 | 380 | 1 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 294 | 1 |
| menclose | 276 | 270 | 261 | 0.9783 |
| msqrt | 256 | 256 | 256 | 1 |
| munder | 249 | 245 | 241 | 0.9839 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2637 | 2224 | 2211 | 0.8434 |
| mo | 2159 | 1942 | 1923 | 0.8995 |
| mn | 1387 | 1206 | 1205 | 0.8695 |
| mspace | 1051 | 913 | 902 | 0.8687 |
| mtext | 1694 | 641 | 538 | 0.3784 |
| mfenced | 528 | 526 | 525 | 0.9962 |
| mfrac | 452 | 448 | 448 | 0.9912 |
| mtable | 463 | 440 | 440 | 0.9503 |
| mtd | 455 | 435 | 435 | 0.956 |
| mtr | 398 | 378 | 378 | 0.9497 |
| msup | 391 | 369 | 366 | 0.9437 |
| mover | 297 | 295 | 289 | 0.9933 |
| mstyle | 328 | 264 | 263 | 0.8049 |
| mphantom | 276 | 236 | 235 | 0.8551 |
| munder | 208 | 204 | 204 | 0.9808 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 863 | 530 | 520 | 0.6141 |
| mo | 479 | 438 | 438 | 0.9144 |
| mspace | 365 | 347 | 345 | 0.9507 |
| mtable | 324 | 314 | 314 | 0.9691 |
| mtext | 1275 | 293 | 196 | 0.2298 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mfrac | 196 | 195 | 195 | 0.9949 |
| mover | 191 | 189 | 183 | 0.9895 |
| mstyle | 252 | 188 | 188 | 0.746 |
| msup | 191 | 172 | 169 | 0.9005 |
| mmultiscripts | 151 | 147 | 146 | 0.9735 |
| menclose | 138 | 136 | 132 | 0.9855 |
| msqrt | 127 | 127 | 127 | 1 |
| munder | 117 | 113 | 113 | 0.9658 |
| munderover | 106 | 106 | 102 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5304 | 5270 | 5270 | 0.9936 |
| mo | 4387 | 4369 | 4341 | 0.9959 |
| mn | 2786 | 2778 | 2754 | 0.9971 |
| mtext | 2671 | 2632 | 2602 | 0.9854 |
| mspace | 2126 | 1898 | 1862 | 0.8928 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 922 | 912 | 908 | 0.9892 |
| mtable | 916 | 872 | 871 | 0.952 |
| mtd | 900 | 856 | 855 | 0.9511 |
| msup | 778 | 774 | 759 | 0.9949 |
| mtr | 786 | 742 | 741 | 0.944 |
| mover | 655 | 651 | 647 | 0.9939 |
| mstyle | 658 | 635 | 633 | 0.965 |
| mphantom | 546 | 470 | 468 | 0.8608 |
| munder | 435 | 433 | 427 | 0.9954 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1804 | 1 |
| mi | 1725 | 1715 | 1715 | 0.9942 |
| mo | 978 | 974 | 965 | 0.9959 |
| mspace | 728 | 690 | 674 | 0.9478 |
| mtable | 638 | 616 | 615 | 0.9655 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 479 | 477 | 0.9542 |
| mover | 423 | 419 | 415 | 0.9905 |
| mfrac | 392 | 390 | 390 | 0.9949 |
| msup | 380 | 380 | 365 | 1 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 291 | 1 |
| menclose | 276 | 268 | 268 | 0.971 |
| msqrt | 256 | 256 | 256 | 1 |
| munder | 249 | 247 | 241 | 0.992 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2637 | 1267 | 1248 | 0.4805 |
| mo | 2159 | 1183 | 1152 | 0.5479 |
| mn | 1387 | 566 | 555 | 0.4081 |
| mfenced | 528 | 434 | 433 | 0.822 |
| mspace | 1051 | 345 | 340 | 0.3283 |
| mtext | 1694 | 312 | 292 | 0.1842 |
| mfrac | 452 | 252 | 252 | 0.5575 |
| mtable | 463 | 220 | 212 | 0.4752 |
| mtd | 455 | 213 | 205 | 0.4681 |
| mtr | 398 | 206 | 198 | 0.5176 |
| msup | 391 | 200 | 199 | 0.5115 |
| mstyle | 328 | 198 | 198 | 0.6037 |
| mover | 297 | 140 | 124 | 0.4714 |
| munder | 208 | 115 | 114 | 0.5529 |
| mpadded | 240 | 108 | 108 | 0.45 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 863 | 362 | 360 | 0.4195 |
| mo | 479 | 235 | 223 | 0.4906 |
| mfenced | 253 | 191 | 190 | 0.7549 |
| mtable | 324 | 146 | 145 | 0.4506 |
| mstyle | 252 | 142 | 142 | 0.5635 |
| msup | 191 | 113 | 113 | 0.5916 |
| mtext | 1275 | 100 | 87 | 0.0784 |
| mover | 191 | 99 | 83 | 0.5183 |
| mfrac | 196 | 84 | 84 | 0.4286 |
| msubsup | 104 | 76 | 76 | 0.7308 |
| mspace | 365 | 75 | 75 | 0.2055 |
| munder | 117 | 71 | 71 | 0.6068 |
| mpadded | 139 | 51 | 51 | 0.3669 |
| munderover | 106 | 51 | 51 | 0.4811 |
| mn | 165 | 38 | 38 | 0.2303 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
