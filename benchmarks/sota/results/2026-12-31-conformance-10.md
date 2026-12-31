# Visual conformance receipt, 2026-12-31

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject), or whose MathJax SVG carries a <text> element is counted as rendered and not compared: a character its bundled SVG font lacks (a mathtext variant, an unknown character, an explicit-font mtext) is written as <text> for the page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no text metrics, so MathJax sizes it as a placeholder box (0.6 em wide, 0.95 em high per character). No system font is loaded. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.14 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | text fallback, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| jeuclid | stix-two-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.8522 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | default | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 2.358 | 1 | 1 | 2, 3 |
| jeuclid | stix-two-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5172 | 1.485 | 0.9709 | 1.0462 | 2, 3 |
| jeuclid | stix-two-math | mathjax | STIX Two (same face) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 1.8906 | 1 | 1 | 2, 3 |
| jeuclid | cambria-math | default | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5578 | 2.017 | 0.9888 | 1.0154 | 2, 3 |
| jeuclid | cambria-math | mathjax | own (NewCM) | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0.5577 | 1.6626 | 0.9888 | 1.0154 | 2, 3 |
| lasem | stix-two-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8878 | 1.6163 | 0.9706 | 0.9333 | 10, 38 |
| lasem | stix-two-math | default | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 19 | 0 | 242 | 0.8713 | 2.1144 | 1.0044 | 1 | 10, 39 |
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.7399 | 1.2683 | 0.9688 | 0.9982 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 81 | 4 | 176 | 0.5307 | 1.6114 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8926 | 1.6823 | 1.0159 | 0.9529 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.7477 | 1.3041 | 0.9851 | 1 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 109 | 92 | 5 | 1737 | 0.8396 | 1.0971 | 0.9479 | 0.8333 | 52, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 125 | 403 | 14 | 1404 | 0.8213 | 1.3747 | 0.9918 | 0.8507 | 52, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2073 | 124 | 5 | 1 | 109 | 98 | 4 | 1732 | 0.8109 | 1.0716 | 0.9286 | 0.9257 | 52, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2077 | 125 | 5 | 1 | 125 | 637 | 4 | 1180 | 0.7585 | 1.2807 | 1 | 1 | 52, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1996 | 122 | 5 | 1 | 87 | 93 | 1 | 1687 | 0.843 | 1.2183 | 0.95 | 0.8056 | 154, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2021 | 122 | 5 | 1 | 87 | 95 | 3 | 1708 | 0.8111 | 1.0747 | 0.9202 | 0.9267 | 129, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.7048 | 1.266 | 0.9398 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.6111 | 1.6301 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.6021 | 1.1884 | 0.9556 | 0.9848 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 756 | 21 | 826 | 0.2056 | 1.5986 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.7228 | 1.2769 | 0.9778 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.6435 | 1.2265 | 0.9649 | 0.9675 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 1018 | 84 | 12 | 1587 | 0.4903 | 0.9941 | 0.9091 | 0.9592 | 290, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 844 | 1037 | 89 | 903 | 0.0071 | 1.1422 | 1 | 1 | 290, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2799 | 98 | 0 | 0 | 1018 | 85 | 18 | 1580 | 0.4682 | 1.0666 | 0.9 | 0.9647 | 290, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2974 | 101 | 0 | 0 | 844 | 1396 | 100 | 533 | 0 | 1.2528 | 1 | 1 | 290, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2745 | 90 | 0 | 0 | 995 | 84 | 2 | 1574 | 0.5783 | 0.9479 | 0.9091 | 0.9796 | 346, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2747 | 90 | 0 | 0 | 995 | 85 | 7 | 1570 | 0.5617 | 1.0309 | 0.9268 | 0.9796 | 344, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13866 | 680 | 10 | 2 | 2457 | 357 | 20 | 10340 | 0.7228 | 1.1376 | 0.9459 | 0.9592 | 1105, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7180 | 349 | 5 | 1 | 1110 | 1747 | 117 | 3851 | 0.5928 | 1.4188 | 1 | 1 | 468, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13893 | 680 | 10 | 2 | 2457 | 367 | 47 | 10330 | 0.6376 | 1.1334 | 0.934 | 0.9737 | 1078, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7180 | 349 | 5 | 1 | 1110 | 2871 | 129 | 2715 | 0.0076 | 1.4287 | 1 | 1 | 468, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5296 | 5268 | 5268 | 0.9947 |
| mo | 4358 | 4342 | 4335 | 0.9963 |
| mn | 2780 | 2776 | 2775 | 0.9986 |
| mtext | 2646 | 2607 | 2595 | 0.9853 |
| mspace | 2116 | 1900 | 1898 | 0.8979 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 918 | 908 | 908 | 0.9891 |
| mtable | 918 | 878 | 878 | 0.9564 |
| mtd | 902 | 862 | 862 | 0.9557 |
| msup | 776 | 772 | 772 | 0.9948 |
| mtr | 788 | 748 | 748 | 0.9492 |
| mstyle | 654 | 633 | 631 | 0.9679 |
| mover | 630 | 626 | 626 | 0.9937 |
| mphantom | 538 | 468 | 467 | 0.8699 |
| munder | 435 | 435 | 435 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1808 | 1 |
| mi | 1723 | 1713 | 1713 | 0.9942 |
| mo | 976 | 972 | 965 | 0.9959 |
| mspace | 728 | 694 | 694 | 0.9533 |
| mtable | 640 | 620 | 620 | 0.9688 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 479 | 0.9582 |
| mover | 398 | 394 | 394 | 0.9899 |
| mfrac | 388 | 384 | 384 | 0.9897 |
| msup | 380 | 380 | 380 | 1 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 294 | 1 |
| menclose | 274 | 272 | 271 | 0.9927 |
| msqrt | 256 | 256 | 256 | 1 |
| munder | 249 | 249 | 249 | 1 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2635 | 2250 | 2237 | 0.8539 |
| mo | 2157 | 1941 | 1928 | 0.8999 |
| mn | 1384 | 1203 | 1202 | 0.8692 |
| mspace | 1050 | 939 | 939 | 0.8943 |
| mtext | 1694 | 641 | 538 | 0.3784 |
| mfenced | 528 | 526 | 525 | 0.9962 |
| mfrac | 450 | 445 | 445 | 0.9889 |
| mtable | 463 | 440 | 440 | 0.9503 |
| mtd | 455 | 435 | 435 | 0.956 |
| mtr | 398 | 378 | 378 | 0.9497 |
| msup | 390 | 368 | 365 | 0.9436 |
| mover | 297 | 295 | 291 | 0.9933 |
| mstyle | 327 | 263 | 262 | 0.8043 |
| mphantom | 274 | 234 | 233 | 0.854 |
| munder | 208 | 206 | 206 | 0.9904 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 862 | 557 | 547 | 0.6462 |
| mo | 479 | 437 | 437 | 0.9123 |
| mspace | 365 | 347 | 347 | 0.9507 |
| mtable | 324 | 314 | 314 | 0.9691 |
| mtext | 1275 | 293 | 196 | 0.2298 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mfrac | 194 | 192 | 192 | 0.9897 |
| mover | 191 | 189 | 185 | 0.9895 |
| mstyle | 252 | 188 | 188 | 0.746 |
| msup | 191 | 172 | 169 | 0.9005 |
| mmultiscripts | 151 | 147 | 146 | 0.9735 |
| menclose | 137 | 135 | 134 | 0.9854 |
| msqrt | 127 | 127 | 127 | 1 |
| munder | 117 | 115 | 115 | 0.9829 |
| munderover | 106 | 106 | 106 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5300 | 5268 | 5268 | 0.994 |
| mo | 4385 | 4369 | 4359 | 0.9964 |
| mn | 2780 | 2772 | 2748 | 0.9971 |
| mtext | 2671 | 2632 | 2602 | 0.9854 |
| mspace | 2124 | 1910 | 1908 | 0.8992 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 918 | 908 | 904 | 0.9891 |
| mtable | 918 | 878 | 877 | 0.9564 |
| mtd | 902 | 862 | 861 | 0.9557 |
| msup | 776 | 772 | 757 | 0.9948 |
| mtr | 788 | 748 | 747 | 0.9492 |
| mover | 655 | 651 | 651 | 0.9939 |
| mstyle | 656 | 635 | 633 | 0.968 |
| mphantom | 542 | 468 | 466 | 0.8635 |
| munder | 435 | 435 | 435 | 1 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1804 | 1 |
| mi | 1723 | 1713 | 1713 | 0.9942 |
| mo | 978 | 974 | 965 | 0.9959 |
| mspace | 728 | 694 | 694 | 0.9533 |
| mtable | 640 | 620 | 619 | 0.9688 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 479 | 0.9582 |
| mover | 423 | 419 | 419 | 0.9905 |
| mfrac | 388 | 386 | 386 | 0.9948 |
| msup | 380 | 380 | 365 | 1 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 291 | 1 |
| menclose | 274 | 266 | 266 | 0.9708 |
| msqrt | 256 | 256 | 256 | 1 |
| munder | 249 | 249 | 249 | 1 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2635 | 1593 | 1572 | 0.6046 |
| mo | 2157 | 1408 | 1390 | 0.6528 |
| mspace | 1050 | 935 | 935 | 0.8905 |
| mn | 1384 | 739 | 721 | 0.534 |
| mfenced | 528 | 497 | 496 | 0.9413 |
| mtext | 1694 | 462 | 353 | 0.2727 |
| mtable | 463 | 373 | 365 | 0.8056 |
| mtd | 455 | 366 | 358 | 0.8044 |
| mfrac | 450 | 324 | 322 | 0.72 |
| mtr | 398 | 310 | 302 | 0.7789 |
| msup | 390 | 291 | 288 | 0.7462 |
| mover | 297 | 241 | 234 | 0.8114 |
| mstyle | 327 | 205 | 205 | 0.6269 |
| mphantom | 274 | 180 | 180 | 0.6569 |
| munder | 208 | 160 | 160 | 0.7692 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 862 | 419 | 416 | 0.4861 |
| mspace | 365 | 347 | 347 | 0.9507 |
| mo | 479 | 271 | 264 | 0.5658 |
| mtable | 324 | 266 | 265 | 0.821 |
| mfenced | 253 | 226 | 225 | 0.8933 |
| mtext | 1275 | 203 | 102 | 0.1592 |
| mover | 191 | 154 | 147 | 0.8063 |
| mstyle | 252 | 148 | 148 | 0.5873 |
| mfrac | 194 | 124 | 124 | 0.6392 |
| msup | 191 | 113 | 113 | 0.5916 |
| menclose | 137 | 105 | 104 | 0.7664 |
| munder | 117 | 79 | 79 | 0.6752 |
| msubsup | 104 | 77 | 77 | 0.7404 |
| mpadded | 138 | 63 | 63 | 0.4565 |
| munderover | 106 | 62 | 62 | 0.5849 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
