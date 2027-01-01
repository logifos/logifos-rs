# Visual conformance receipt, 2027-01-01

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject), or whose MathJax SVG carries a <text> element is counted as rendered and not compared: a character its bundled SVG font lacks (a mathtext variant, an unknown character, an explicit-font mtext) is written as <text> for the page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no text metrics, so MathJax sizes it as a placeholder box (0.6 em wide, 0.95 em high per character). No system font is loaded. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.23 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 2 | 261 | 0.7307 | 1.2717 | 0.9726 | 0.9982 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 124 | 3 | 134 | 0.0772 | 1.6246 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.8918 | 1.6927 | 1.0251 | 0.9636 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.7158 | 1.3139 | 0.9906 | 1 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2075 | 127 | 5 | 1 | 109 | 184 | 29 | 1620 | 0.6703 | 1.135 | 0.9832 | 1.005 | 50, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2079 | 128 | 5 | 1 | 125 | 468 | 20 | 1332 | 0.7155 | 1.3904 | 1 | 0.9651 | 50, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2075 | 127 | 5 | 1 | 109 | 106 | 31 | 1696 | 0.5759 | 1.1061 | 0.9784 | 1.0182 | 50, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2079 | 128 | 5 | 1 | 125 | 1183 | 9 | 628 | 0 | 1.3116 | 1 | 1 | 50, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1996 | 125 | 5 | 1 | 87 | 186 | 32 | 1560 | 0.6786 | 1.2368 | 0.9926 | 1 | 156, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2023 | 125 | 5 | 1 | 87 | 108 | 27 | 1670 | 0.5991 | 1.1165 | 0.9836 | 1.0068 | 127, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.7001 | 1.3024 | 0.9505 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.5836 | 1.6645 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.5481 | 1.2153 | 0.968 | 0.9848 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 1183 | 21 | 399 | 0 | 1.624 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.7202 | 1.3088 | 0.9889 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.6008 | 1.2443 | 0.9889 | 0.9713 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2800 | 99 | 0 | 0 | 1018 | 142 | 31 | 1510 | 0.3793 | 1.0229 | 0.963 | 0.9864 | 289, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2975 | 102 | 0 | 0 | 844 | 1058 | 99 | 872 | 0.0048 | 1.1537 | 1 | 1 | 289, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2824 | 99 | 0 | 0 | 1042 | 99 | 35 | 1549 | 0.342 | 1.0971 | 0.963 | 1 | 265, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2999 | 102 | 0 | 0 | 868 | 1745 | 13 | 271 | 0 | 1.2678 | 1 | 1 | 265, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2746 | 91 | 0 | 0 | 995 | 138 | 25 | 1497 | 0.4724 | 0.9677 | 0.9841 | 0.9881 | 345, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2770 | 91 | 0 | 0 | 1019 | 97 | 26 | 1537 | 0.4108 | 1.0564 | 0.9852 | 1 | 321, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13870 | 688 | 10 | 2 | 2457 | 654 | 119 | 9940 | 0.6323 | 1.1598 | 0.9752 | 1 | 1103, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7183 | 353 | 5 | 1 | 1110 | 1834 | 133 | 3747 | 0.3962 | 1.4224 | 1 | 1 | 465, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13945 | 688 | 10 | 2 | 2505 | 414 | 136 | 10190 | 0.5122 | 1.1524 | 0.9769 | 1 | 1026, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7207 | 353 | 5 | 1 | 1134 | 4236 | 46 | 1432 | 0 | 1.445 | 1 | 1 | 441, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5300 | 5262 | 5260 | 0.9928 |
| mo | 4360 | 4340 | 4323 | 0.9954 |
| mn | 2786 | 2778 | 2764 | 0.9971 |
| mtext | 2632 | 2593 | 2556 | 0.9852 |
| mspace | 2110 | 1621 | 1546 | 0.7682 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 922 | 912 | 912 | 0.9892 |
| mtable | 918 | 854 | 838 | 0.9303 |
| mtd | 902 | 838 | 822 | 0.929 |
| msup | 778 | 769 | 766 | 0.9884 |
| mtr | 788 | 740 | 736 | 0.9391 |
| mstyle | 656 | 635 | 631 | 0.968 |
| mover | 626 | 622 | 610 | 0.9936 |
| mphantom | 542 | 472 | 445 | 0.8708 |
| munder | 433 | 429 | 425 | 0.9908 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1816 | 1816 | 1806 | 1 |
| mi | 1725 | 1715 | 1713 | 0.9942 |
| mo | 976 | 970 | 965 | 0.9939 |
| mtable | 640 | 596 | 582 | 0.9313 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 477 | 0.9582 |
| mspace | 728 | 468 | 456 | 0.6429 |
| mover | 394 | 390 | 378 | 0.9898 |
| mfrac | 392 | 390 | 390 | 0.9949 |
| msup | 380 | 375 | 374 | 0.9868 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 294 | 1 |
| menclose | 276 | 270 | 261 | 0.9783 |
| msqrt | 256 | 252 | 252 | 0.9844 |
| munder | 247 | 243 | 239 | 0.9838 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2637 | 2210 | 2197 | 0.8381 |
| mo | 2159 | 1936 | 1918 | 0.8967 |
| mn | 1387 | 1198 | 1195 | 0.8637 |
| mspace | 1048 | 903 | 892 | 0.8616 |
| mtext | 1688 | 601 | 495 | 0.356 |
| mfenced | 528 | 526 | 525 | 0.9962 |
| mfrac | 452 | 447 | 447 | 0.9889 |
| mtable | 463 | 440 | 440 | 0.9503 |
| mtd | 455 | 435 | 435 | 0.956 |
| mtr | 398 | 378 | 378 | 0.9497 |
| msup | 391 | 367 | 362 | 0.9386 |
| mover | 296 | 294 | 286 | 0.9932 |
| mstyle | 328 | 262 | 261 | 0.7988 |
| mphantom | 276 | 207 | 202 | 0.75 |
| munder | 207 | 201 | 201 | 0.971 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 863 | 524 | 514 | 0.6072 |
| mo | 479 | 437 | 437 | 0.9123 |
| mspace | 365 | 344 | 342 | 0.9425 |
| mtable | 324 | 314 | 314 | 0.9691 |
| mtext | 1274 | 280 | 184 | 0.2198 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mfrac | 196 | 195 | 195 | 0.9949 |
| mover | 190 | 188 | 182 | 0.9895 |
| mstyle | 252 | 186 | 186 | 0.7381 |
| msup | 191 | 170 | 167 | 0.8901 |
| mmultiscripts | 151 | 147 | 146 | 0.9735 |
| menclose | 138 | 136 | 132 | 0.9855 |
| msqrt | 127 | 125 | 123 | 0.9843 |
| munder | 116 | 112 | 112 | 0.9655 |
| munderover | 103 | 103 | 99 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5304 | 5257 | 5245 | 0.9911 |
| mo | 4387 | 4365 | 4331 | 0.995 |
| mn | 2786 | 2776 | 2740 | 0.9964 |
| mtext | 2659 | 2612 | 2550 | 0.9823 |
| mspace | 2120 | 1882 | 1842 | 0.8877 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 922 | 910 | 892 | 0.987 |
| mtable | 916 | 867 | 860 | 0.9465 |
| mtd | 900 | 851 | 844 | 0.9456 |
| msup | 778 | 768 | 745 | 0.9871 |
| mtr | 786 | 737 | 730 | 0.9377 |
| mover | 653 | 649 | 645 | 0.9939 |
| mstyle | 658 | 635 | 630 | 0.965 |
| mphantom | 546 | 460 | 412 | 0.8425 |
| munder | 433 | 431 | 425 | 0.9954 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1816 | 1816 | 1802 | 1 |
| mi | 1725 | 1715 | 1713 | 0.9942 |
| mo | 978 | 972 | 963 | 0.9939 |
| mspace | 728 | 684 | 668 | 0.9396 |
| mtable | 638 | 615 | 612 | 0.9639 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 479 | 474 | 0.9542 |
| mover | 421 | 417 | 413 | 0.9905 |
| mfrac | 392 | 390 | 386 | 0.9949 |
| msup | 380 | 376 | 361 | 0.9895 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 291 | 1 |
| menclose | 276 | 268 | 268 | 0.971 |
| msqrt | 256 | 252 | 252 | 0.9844 |
| munder | 247 | 245 | 239 | 0.9919 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2637 | 924 | 900 | 0.3504 |
| mo | 2159 | 830 | 800 | 0.3844 |
| mn | 1387 | 403 | 392 | 0.2906 |
| mspace | 1048 | 318 | 311 | 0.3034 |
| mfenced | 528 | 273 | 271 | 0.517 |
| mfrac | 452 | 236 | 235 | 0.5221 |
| mtext | 1688 | 229 | 224 | 0.1357 |
| mtable | 463 | 205 | 200 | 0.4428 |
| mtd | 455 | 198 | 193 | 0.4352 |
| mtr | 398 | 191 | 186 | 0.4799 |
| mstyle | 328 | 186 | 185 | 0.5671 |
| msup | 391 | 179 | 171 | 0.4578 |
| mover | 296 | 134 | 118 | 0.4527 |
| msubsup | 157 | 101 | 101 | 0.6433 |
| munder | 207 | 97 | 96 | 0.4686 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mfenced | 253 | 189 | 187 | 0.747 |
| mo | 479 | 182 | 177 | 0.38 |
| mi | 863 | 162 | 153 | 0.1877 |
| mtable | 324 | 140 | 139 | 0.4321 |
| mstyle | 252 | 136 | 135 | 0.5397 |
| msup | 191 | 97 | 97 | 0.5079 |
| mover | 190 | 95 | 79 | 0.5 |
| mfrac | 196 | 79 | 79 | 0.4031 |
| msubsup | 104 | 76 | 76 | 0.7308 |
| mspace | 365 | 71 | 71 | 0.1945 |
| mtext | 1274 | 66 | 61 | 0.0518 |
| munder | 116 | 56 | 56 | 0.4828 |
| munderover | 103 | 24 | 24 | 0.233 |
| msub | 89 | 21 | 20 | 0.236 |
| mmultiscripts | 151 | 19 | 19 | 0.1258 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
