# Visual conformance receipt, 2027-01-01

Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at 72 px/em with @resvg/resvg-js 2.6.2: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > 8; a pixel of one mask without ink in the other's 1 px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed 64,000,000 pixels, whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject), or whose MathJax SVG carries a <text> element is counted as rendered and not compared: a character its bundled SVG font lacks (a mathtext variant, an unknown character, an explicit-font mtext) is written as <text> for the page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no text metrics, so MathJax sizes it as a placeholder box (0.6 em wide, 0.95 em high per character). No system font is loaded. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.

logifos 0.1.24 (the corpus layout at 18 px/em, STIX Two Math and Cambria Math), MathJax 4.1.3. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.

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
| lasem | stix-two-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 2 | 261 | 0.7253 | 1.2725 | 0.9732 | 0.9982 | 10, 38 |
| lasem | stix-two-math | mathjax | STIX Two (same face) | 422 | 380 | 67 | 0 | 0 | 52 | 127 | 3 | 131 | 0.0561 | 1.6304 | 1 | 1 | 10, 39 |
| lasem | cambria-math | default | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.8918 | 1.6927 | 1.0251 | 0.9636 | 14, 38 |
| lasem | cambria-math | mathjax | own (NewCM) | 422 | 381 | 67 | 0 | 0 | 49 | 2 | 1 | 262 | 0.715 | 1.3155 | 0.9917 | 1 | 14, 38 |
| mathjax | stix-two-math | default | own (NewCM) | 2254 | 2082 | 128 | 5 | 1 | 109 | 184 | 29 | 1626 | 0.6697 | 1.1368 | 0.9831 | 1.0049 | 43, 154 |
| mathjax | stix-two-math | default | STIX Two (same face) | 2254 | 2086 | 129 | 5 | 1 | 125 | 470 | 20 | 1336 | 0.7126 | 1.3941 | 1 | 0.9636 | 43, 150 |
| mathjax | stix-two-math | mathjax | own (NewCM) | 2254 | 2082 | 128 | 5 | 1 | 109 | 106 | 31 | 1702 | 0.5568 | 1.1078 | 0.9777 | 1.0115 | 43, 154 |
| mathjax | stix-two-math | mathjax | STIX Two (same face) | 2254 | 2086 | 129 | 5 | 1 | 125 | 1215 | 9 | 602 | 0 | 1.3142 | 1 | 1 | 43, 150 |
| mathjax | cambria-math | default | own (NewCM) | 2254 | 2003 | 126 | 5 | 1 | 87 | 186 | 32 | 1566 | 0.677 | 1.2393 | 0.9916 | 1 | 149, 154 |
| mathjax | cambria-math | mathjax | own (NewCM) | 2254 | 2029 | 125 | 5 | 1 | 87 | 108 | 27 | 1676 | 0.5943 | 1.1154 | 0.9836 | 1 | 116, 154 |
| plurimath-testsuite | stix-two-math | default | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 0 | 1617 | 0.6962 | 1.3024 | 0.9505 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | default | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 287 | 14 | 1302 | 0.5836 | 1.6645 | 1 | 1 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | own (NewCM) | 2112 | 1748 | 56 | 0 | 0 | 75 | 0 | 14 | 1603 | 0.5415 | 1.2153 | 0.9672 | 0.9841 | 114, 322 |
| plurimath-testsuite | stix-two-math | mathjax | STIX Two (same face) | 2112 | 1748 | 56 | 0 | 0 | 89 | 1288 | 7 | 308 | 0 | 1.624 | 1 | 1 | 114, 322 |
| plurimath-testsuite | cambria-math | default | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.715 | 1.3088 | 0.9889 | 0.9901 | 121, 322 |
| plurimath-testsuite | cambria-math | mathjax | own (NewCM) | 2112 | 1741 | 56 | 0 | 0 | 75 | 0 | 0 | 1610 | 0.5863 | 1.2437 | 0.99 | 0.9737 | 121, 322 |
| webkit-mathml | stix-two-math | default | own (NewCM) | 4029 | 2800 | 99 | 0 | 0 | 1018 | 142 | 31 | 1510 | 0.3793 | 1.0229 | 0.963 | 0.9864 | 289, 1099 |
| webkit-mathml | stix-two-math | default | STIX Two (same face) | 4029 | 2975 | 102 | 0 | 0 | 844 | 1058 | 99 | 872 | 0.0048 | 1.1537 | 1 | 1 | 289, 814 |
| webkit-mathml | stix-two-math | mathjax | own (NewCM) | 4029 | 2818 | 99 | 0 | 0 | 1042 | 103 | 31 | 1543 | 0.3377 | 1.0912 | 0.9657 | 1 | 271, 1099 |
| webkit-mathml | stix-two-math | mathjax | STIX Two (same face) | 4029 | 2996 | 102 | 0 | 0 | 868 | 1820 | 6 | 200 | 0 | 1.2605 | 1 | 1 | 271, 814 |
| webkit-mathml | cambria-math | default | own (NewCM) | 4029 | 2746 | 91 | 0 | 0 | 995 | 138 | 25 | 1497 | 0.4724 | 0.9677 | 0.9841 | 0.9881 | 345, 1099 |
| webkit-mathml | cambria-math | mathjax | own (NewCM) | 4029 | 2769 | 91 | 0 | 0 | 1021 | 97 | 26 | 1534 | 0.4073 | 1.0602 | 0.9858 | 1 | 322, 1099 |
| **total, MathJax own fonts** | | | | 17642 | 13884 | 690 | 10 | 2 | 2457 | 654 | 119 | 9952 | 0.6321 | 1.1605 | 0.975 | 1 | 1089, 3232 |
| **total, MathJax STIX Two** | | | | 8821 | 7190 | 354 | 5 | 1 | 1110 | 1836 | 133 | 3751 | 0.3962 | 1.424 | 1 | 1 | 458, 1328 |
| **total, MathJax own fonts, logifos mathjax profile** | | | | 17642 | 13951 | 689 | 10 | 2 | 2507 | 418 | 132 | 10193 | 0.5062 | 1.152 | 0.9767 | 1 | 1015, 3232 |
| **total, MathJax STIX Two, logifos mathjax profile** | | | | 8821 | 7211 | 354 | 5 | 1 | 1134 | 4451 | 25 | 1241 | 0 | 1.4406 | 1 | 1 | 440, 1328 |
## Below 99 % by construct

Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document's leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most 15.

### MathJax own fonts, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5300 | 5262 | 5260 | 0.9928 |
| mo | 4360 | 4340 | 4323 | 0.9954 |
| mn | 2786 | 2778 | 2764 | 0.9971 |
| mtext | 2644 | 2605 | 2568 | 0.9852 |
| mspace | 2116 | 1627 | 1552 | 0.7689 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 922 | 912 | 912 | 0.9892 |
| mtable | 918 | 854 | 838 | 0.9303 |
| mtd | 902 | 838 | 822 | 0.929 |
| msup | 778 | 769 | 766 | 0.9884 |
| mtr | 788 | 740 | 736 | 0.9391 |
| mstyle | 656 | 635 | 631 | 0.968 |
| mover | 628 | 624 | 612 | 0.9936 |
| mphantom | 542 | 472 | 445 | 0.8708 |
| munder | 435 | 431 | 427 | 0.9908 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1818 | 1818 | 1808 | 1 |
| mi | 1725 | 1715 | 1713 | 0.9942 |
| mo | 976 | 970 | 965 | 0.9939 |
| mtable | 640 | 596 | 582 | 0.9313 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 481 | 477 | 0.9582 |
| mspace | 728 | 468 | 456 | 0.6429 |
| mover | 396 | 392 | 380 | 0.9899 |
| mfrac | 392 | 390 | 390 | 0.9949 |
| msup | 380 | 375 | 374 | 0.9868 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 294 | 1 |
| menclose | 276 | 270 | 261 | 0.9783 |
| msqrt | 256 | 252 | 252 | 0.9844 |
| munder | 249 | 245 | 241 | 0.9839 |

### MathJax STIX Two, logifos default

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2637 | 2210 | 2197 | 0.8381 |
| mo | 2159 | 1936 | 1918 | 0.8967 |
| mn | 1387 | 1198 | 1195 | 0.8637 |
| mspace | 1051 | 906 | 895 | 0.862 |
| mtext | 1694 | 605 | 499 | 0.3571 |
| mfenced | 528 | 526 | 525 | 0.9962 |
| mfrac | 452 | 447 | 447 | 0.9889 |
| mtable | 463 | 440 | 440 | 0.9503 |
| mtd | 455 | 435 | 435 | 0.956 |
| mtr | 398 | 378 | 378 | 0.9497 |
| msup | 391 | 367 | 362 | 0.9386 |
| mover | 297 | 295 | 287 | 0.9933 |
| mstyle | 328 | 262 | 261 | 0.7988 |
| mphantom | 276 | 207 | 202 | 0.75 |
| munder | 208 | 201 | 201 | 0.9663 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 863 | 524 | 514 | 0.6072 |
| mo | 479 | 437 | 437 | 0.9123 |
| mspace | 365 | 344 | 342 | 0.9425 |
| mtable | 324 | 314 | 314 | 0.9691 |
| mtext | 1275 | 280 | 184 | 0.2196 |
| mfenced | 253 | 252 | 251 | 0.996 |
| mfrac | 196 | 195 | 195 | 0.9949 |
| mover | 191 | 189 | 183 | 0.9895 |
| mstyle | 252 | 186 | 186 | 0.7381 |
| msup | 191 | 170 | 167 | 0.8901 |
| mmultiscripts | 151 | 147 | 146 | 0.9735 |
| menclose | 138 | 136 | 132 | 0.9855 |
| msqrt | 127 | 125 | 123 | 0.9843 |
| munder | 117 | 112 | 112 | 0.9573 |
| munderover | 106 | 106 | 102 | 1 |

### MathJax own fonts, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 5304 | 5257 | 5245 | 0.9911 |
| mo | 4375 | 4349 | 4319 | 0.9941 |
| mn | 2786 | 2776 | 2740 | 0.9964 |
| mtext | 2674 | 2627 | 2565 | 0.9824 |
| mspace | 2118 | 1876 | 1840 | 0.8857 |
| mfenced | 1054 | 1052 | 1052 | 0.9981 |
| mfrac | 922 | 910 | 892 | 0.987 |
| mtable | 916 | 867 | 860 | 0.9465 |
| mtd | 900 | 851 | 844 | 0.9456 |
| msup | 778 | 768 | 745 | 0.9871 |
| mtr | 786 | 737 | 730 | 0.9377 |
| mover | 655 | 649 | 647 | 0.9908 |
| mstyle | 658 | 635 | 630 | 0.965 |
| mphantom | 546 | 460 | 412 | 0.8425 |
| munder | 435 | 431 | 427 | 0.9908 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mtext | 1821 | 1821 | 1807 | 1 |
| mi | 1725 | 1715 | 1713 | 0.9942 |
| mo | 968 | 962 | 953 | 0.9938 |
| mspace | 728 | 684 | 668 | 0.9396 |
| mtable | 638 | 615 | 612 | 0.9639 |
| mfenced | 504 | 504 | 504 | 1 |
| mstyle | 502 | 479 | 474 | 0.9542 |
| mover | 423 | 417 | 415 | 0.9858 |
| mfrac | 392 | 390 | 386 | 0.9949 |
| msup | 380 | 376 | 361 | 0.9895 |
| mn | 330 | 326 | 326 | 0.9879 |
| mmultiscripts | 294 | 294 | 291 | 1 |
| menclose | 276 | 268 | 268 | 0.971 |
| msqrt | 254 | 250 | 250 | 0.9843 |
| munder | 249 | 245 | 241 | 0.9839 |

### MathJax STIX Two, logifos mathjax profile

By element:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mi | 2637 | 842 | 825 | 0.3193 |
| mo | 2156 | 671 | 657 | 0.3112 |
| mn | 1387 | 325 | 321 | 0.2343 |
| mspace | 1050 | 312 | 307 | 0.2971 |
| mfenced | 528 | 231 | 229 | 0.4375 |
| mfrac | 452 | 228 | 227 | 0.5044 |
| mtable | 463 | 181 | 176 | 0.3909 |
| mstyle | 328 | 179 | 178 | 0.5457 |
| mtd | 455 | 174 | 169 | 0.3824 |
| mtr | 398 | 167 | 162 | 0.4196 |
| msup | 391 | 151 | 150 | 0.3862 |
| mtext | 1694 | 142 | 142 | 0.0838 |
| mover | 297 | 111 | 104 | 0.3737 |
| munder | 208 | 85 | 84 | 0.4087 |
| msubsup | 157 | 79 | 79 | 0.5032 |

By leading construct:

| construct | documents | below 99 % | below 95 % | share below 99 % |
| --- | ---: | ---: | ---: | ---: |
| mfenced | 253 | 189 | 187 | 0.747 |
| mi | 863 | 139 | 137 | 0.1611 |
| mtable | 324 | 138 | 137 | 0.4259 |
| mo | 476 | 133 | 128 | 0.2794 |
| mstyle | 252 | 129 | 128 | 0.5119 |
| mfrac | 196 | 78 | 78 | 0.398 |
| msup | 191 | 76 | 76 | 0.3979 |
| mover | 191 | 72 | 65 | 0.377 |
| mspace | 365 | 71 | 71 | 0.1945 |
| msubsup | 104 | 54 | 54 | 0.5192 |
| munder | 117 | 48 | 48 | 0.4103 |
| munderover | 106 | 24 | 24 | 0.2264 |
| msub | 89 | 20 | 19 | 0.2247 |
| mtext | 1275 | 19 | 19 | 0.0149 |
| mmultiscripts | 151 | 19 | 19 | 0.1258 |

Rasterizer: @resvg/resvg-js 2.6.2; platform darwin arm64; node v24.24.0.
