# Visual conformance receipt, 2026-12-31

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject), or whose MathJax SVG carries a <text> element is counted as rendered and not compared: a character its bundled SVG font lacks (a mathtext variant, an unknown character, an explicit-font mtext) is written as <text> for the page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no text metrics, so MathJax sizes it as a placeholder box (0.6 em wide, 0.95 em high per character). No system font is loaded. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.17 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.7426 | 1.2703 | 0.9688 | 0.989 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 100 | 3 | 158 | 0.4545 | 1.6198 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.8926 | 1.6768 | 1.0217 | 0.9598 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 0 | 263 | 0.7483 | 1.3055 | 0.9863 | 0.9972 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2069 | 124 | 5 | 1 | 109 | 180 | 18 | 1632 | 0.7062 | 1.1208 | 0.983 | 1 | 56, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2073 | 125 | 5 | 1 | 125 | 416 | 17 | 1384 | 0.7631 | 1.391 | 1 | 0.9583 | 56, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2069 | 124 | 5 | 1 | 109 | 103 | 4 | 1723 | 0.6414 | 1.0916 | 0.9756 | 1.0146 | 56, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2073 | 125 | 5 | 1 | 125 | 954 | 9 | 854 | 0 | 1.292 | 1 | 1 | 56, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 1990 | 122 | 5 | 1 | 87 | 181 | 12 | 1582 | 0.7088 | 1.2359 | 0.9913 | 1 | 162, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2017 | 122 | 5 | 1 | 87 | 100 | 3 | 1699 | 0.6633 | 1.1037 | 0.9624 | 1.0098 | 133, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.7001 | 1.3024 | 0.9505 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.5836 | 1.6645 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.5872 | 1.2162 | 0.9612 | 0.9833 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 833 | 21 | 749 | 0 | 1.624 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.7202 | 1.3088 | 0.9889 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.6401 | 1.2452 | 0.979 | 0.9646 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2798 | 97 | 0 | 0 | 1018 | 125 | 30 | 1528 | 0.392 | 1.0199 | 0.963 | 0.9844 | 291, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2973 | 100 | 0 | 0 | 844 | 1051 | 97 | 881 | 0.0054 | 1.1537 | 1 | 1 | 291, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2798 | 97 | 0 | 0 | 1018 | 87 | 34 | 1562 | 0.3927 | 1.0971 | 0.9667 | 1 | 291, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2973 | 100 | 0 | 0 | 844 | 1546 | 105 | 378 | 0 | 1.269 | 1 | 1 | 291, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2744 | 89 | 0 | 0 | 995 | 121 | 24 | 1515 | 0.4901 | 0.9642 | 0.9841 | 0.9881 | 347, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2746 | 89 | 0 | 0 | 995 | 85 | 25 | 1552 | 0.4504 | 1.0572 | 0.9926 | 1 | 345, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13854 | 678 | 10 | 2 | 2457 | 611 | 84 | 10012 | 0.6474 | 1.1585 | 0.9737 | 1 | 1119, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7175 | 348 | 5 | 1 | 1110 | 1774 | 128 | 3809 | 0.4247 | 1.4246 | 1 | 1 | 473, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13883 | 678 | 10 | 2 | 2457 | 379 | 81 | 10276 | 0.5757 | 1.1475 | 0.9726 | 1 | 1088, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7175 | 348 | 5 | 1 | 1110 | 3434 | 138 | 2139 | 0 | 1.4398 | 1 | 1 | 473, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5296 | 5268 | 5268 | 0.9947 |
| mo | 4356 | 4338 | 4321 | 0.9959 |
| mn | 2780 | 2774 | 2765 | 0.9978 |
| mtext | 2644 | 2605 | 2591 | 0.9852 |
| mspace | 2106 | 1636 | 1570 | 0.7768 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 918 | 910 | 910 | 0.9913 |
| mtable | 914 | 850 | 834 | 0.93 |
| mtd | 898 | 834 | 818 | 0.9287 |
| msup | 776 | 772 | 772 | 0.9948 |
| mtr | 784 | 736 | 732 | 0.9388 |
| mstyle | 654 | 633 | 631 | 0.9679 |
| mover | 628 | 624 | 612 | 0.9936 |
| mphantom | 538 | 468 | 467 | 0.8699 |
| munder | 435 | 431 | 427 | 0.9908 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1808 | 1 |
| mi | 1723 | 1713 | 1713 | 0.9942 |
| mo | 976 | 972 | 967 | 0.9959 |
| mtable | 636 | 592 | 578 | 0.9308 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 479 | 0.9582 |
| mspace | 724 | 470 | 458 | 0.6492 |
| mover | 396 | 392 | 380 | 0.9899 |
| mfrac | 388 | 386 | 386 | 0.9948 |
| msup | 380 | 380 | 380 | 1 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 294 | 1 |
| menclose | 274 | 268 | 259 | 0.9781 |
| msqrt | 256 | 256 | 256 | 1 |
| munder | 249 | 245 | 241 | 0.9839 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2635 | 2222 | 2209 | 0.8433 |
| mo | 2157 | 1940 | 1921 | 0.8994 |
| mn | 1384 | 1203 | 1202 | 0.8692 |
| mspace | 1046 | 908 | 897 | 0.8681 |
| mtext | 1694 | 641 | 538 | 0.3784 |
| mfenced | 528 | 526 | 525 | 0.9962 |
| mfrac | 450 | 446 | 446 | 0.9911 |
| mtable | 461 | 438 | 438 | 0.9501 |
| mtd | 453 | 433 | 433 | 0.9558 |
| mtr | 396 | 376 | 376 | 0.9495 |
| msup | 390 | 368 | 365 | 0.9436 |
| mover | 297 | 295 | 289 | 0.9933 |
| mstyle | 327 | 263 | 262 | 0.8043 |
| mphantom | 274 | 234 | 233 | 0.854 |
| munder | 208 | 204 | 204 | 0.9808 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 862 | 529 | 519 | 0.6137 |
| mo | 479 | 438 | 438 | 0.9144 |
| mspace | 363 | 345 | 343 | 0.9504 |
| mtable | 322 | 312 | 312 | 0.9689 |
| mtext | 1275 | 293 | 196 | 0.2298 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mfrac | 194 | 193 | 193 | 0.9948 |
| mover | 191 | 189 | 183 | 0.9895 |
| mstyle | 252 | 188 | 188 | 0.746 |
| msup | 191 | 172 | 169 | 0.9005 |
| mmultiscripts | 151 | 147 | 146 | 0.9735 |
| menclose | 137 | 135 | 131 | 0.9854 |
| msqrt | 127 | 127 | 127 | 1 |
| munder | 117 | 113 | 113 | 0.9658 |
| munderover | 106 | 106 | 102 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5300 | 5268 | 5268 | 0.994 |
| mo | 4385 | 4367 | 4339 | 0.9959 |
| mn | 2780 | 2772 | 2748 | 0.9971 |
| mtext | 2671 | 2632 | 2602 | 0.9854 |
| mspace | 2116 | 1890 | 1854 | 0.8932 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 918 | 908 | 904 | 0.9891 |
| mtable | 914 | 874 | 873 | 0.9562 |
| mtd | 898 | 858 | 857 | 0.9555 |
| msup | 776 | 772 | 757 | 0.9948 |
| mtr | 784 | 744 | 743 | 0.949 |
| mover | 655 | 651 | 647 | 0.9939 |
| mstyle | 656 | 635 | 633 | 0.968 |
| mphantom | 542 | 468 | 466 | 0.8635 |
| munder | 435 | 433 | 427 | 0.9954 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1804 | 1 |
| mi | 1723 | 1713 | 1713 | 0.9942 |
| mo | 978 | 974 | 965 | 0.9959 |
| mspace | 724 | 686 | 670 | 0.9475 |
| mtable | 636 | 616 | 615 | 0.9686 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 479 | 0.9582 |
| mover | 423 | 419 | 415 | 0.9905 |
| mfrac | 388 | 386 | 386 | 0.9948 |
| msup | 380 | 380 | 365 | 1 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 291 | 1 |
| menclose | 274 | 266 | 266 | 0.9708 |
| msqrt | 256 | 256 | 256 | 1 |
| munder | 249 | 247 | 241 | 0.992 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2635 | 1349 | 1329 | 0.512 |
| mo | 2157 | 1305 | 1282 | 0.605 |
| mn | 1384 | 591 | 574 | 0.427 |
| mspace | 1046 | 470 | 460 | 0.4493 |
| mtext | 1694 | 442 | 333 | 0.2609 |
| mfenced | 528 | 435 | 434 | 0.8239 |
| mtable | 461 | 351 | 337 | 0.7614 |
| mtd | 453 | 344 | 330 | 0.7594 |
| mtr | 396 | 299 | 288 | 0.7551 |
| mfrac | 450 | 269 | 267 | 0.5978 |
| msup | 390 | 214 | 211 | 0.5487 |
| mstyle | 327 | 202 | 202 | 0.6177 |
| mover | 297 | 196 | 187 | 0.6599 |
| munder | 208 | 117 | 117 | 0.5625 |
| mphantom | 274 | 116 | 116 | 0.4234 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 862 | 385 | 383 | 0.4466 |
| mo | 479 | 250 | 240 | 0.5219 |
| mtable | 322 | 247 | 243 | 0.7671 |
| mtext | 1275 | 202 | 101 | 0.1584 |
| mfenced | 253 | 192 | 191 | 0.7589 |
| mover | 191 | 147 | 138 | 0.7696 |
| mstyle | 252 | 145 | 145 | 0.5754 |
| msup | 191 | 113 | 113 | 0.5916 |
| mfrac | 194 | 86 | 86 | 0.4433 |
| msubsup | 104 | 76 | 76 | 0.7308 |
| mspace | 363 | 74 | 74 | 0.2039 |
| munder | 117 | 73 | 73 | 0.6239 |
| mpadded | 138 | 55 | 53 | 0.3986 |
| munderover | 106 | 51 | 51 | 0.4811 |
| mn | 165 | 38 | 38 | 0.2303 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
