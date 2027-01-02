# Changelog

## Unreleased

Receipt-23 (`2027-01-02-conformance-23`, logifos 0.1.28) regenerates the
scoreboard with the MathJax profile's row classes, fence stretch limits
and line boxes: the profile STIX Two rows move from 4,839 to 4,977 at
>= 99 % ink agreement (95-99 % band stays at 20; below 95 % 861 to 723;
mathjax 1,445 to 1,481, webkit-mathml 1,884 to 1,893, plurimath-testsuite
1,365 to 1,456, lasem 144 to 146) — 87.0 % of the 5,720 compared documents;
the median ink difference stays at 0; the default rows are unchanged
(1,836 / 133 / 3,751; median ink 0.3962) and the own-font profile rows
move 420 to 421 at >= 99 % (below 95 % 10,199 to 10,197; median ink
0.4963 to 0.483); the profile refusals stay at 434.

Under the `mathjax` profile a batch of table residuals takes MathJax 4's
rule geometry and percentage widths:

- The `rowlines`/`columnlines` source pass reads MathML's line-style list
  like MathJax's `getAttributeArray` (`trim().split(/\s+/)`): a
  whitespace-only or unknown style token draws the default solid rule
  while an empty attribute keeps `none`, so `<mtable rowlines=" ">`
  renders its rule.
- A vertical column rule is drawn from the column slot's left edge
  (`MathJax`'s `handleColumnLines` / `makeVLine` centre the stroke at that
  edge plus half a stroke), not shifted half a stroke left.
- A percentage `width` on `<mtable>` resolves against MathJax's initial
  container width, 80 ex (80 × 0.479 em = 38.32 em at STIX Two Math's
  x-height), through the same column-width distribution as an absolute
  width.
- Dashed table rules take MathJax's geometry: dashes and gaps two strokes
  wide (the 140-unit `stroke-dasharray` on a 70-unit rule) spanning the
  rule's full length, with a vertical rule's dash phase starting at its
  bottom edge; a dashed frame is one closed stroked rectangle inset half a
  stroke so the pattern runs around the perimeter from the top-left corner
  (a new `BoxKind::DashedFrame`, emitted as a stroked `<rect>`).

The visual conformance harness now applies MathJax's SVG stylesheet when
rasterizing MathJax's renders: `scripts/render-canon-mathjax.mjs` writes
`mjx-stylesheet.css` beside each font's canon artifacts, and
`benchmarks/published/conformance.mjs` injects it into the MathJax SVG for
rasterization only. MathJax's table frames and rules take their stroke
width, fill and dash pattern from that stylesheet, which the standalone
rasterizer previously ignored (frames filled solid black, dashed rules
drew solid); the artifacts keep MathJax's emitted bytes for the byte-size
ratio. The default profile is unchanged apart from the dashed-rule
geometry in the shared emitter.

The conversion boundary moves to plurimath 0.1.14: the Typst math reader
(plurimath-rs#112) converts `format: "typst"` sources into the Formula model,
and the UnitsML stack moves to asciiunits 0.1.6, unitsml-rs 0.1.6 and
unitsdb-rs 0.1.4 (the UnitsDB v2.2.14 artifact, restoring the angle-prime
compatibility spellings). The pinned revision is plurimath-rs
`b1f9db1524f7adcf563345efdd278201ddabb471` (crates.io 0.1.14); the
`FORMULA_CONTRACT` digest of `plurimath/src/model.rs` is unchanged.

`parse` accepts `format: "typst"` for Typst math notation at the conversion
boundary (rs#363): the format enum, request schema and contract document carry
`typst` beside `mathml` and `latex`. Typst is syntax, so the conversion is
plurimath's (plurimath-rs#112); the notation converts once the pinned plurimath
revision carries the Typst reader, and until then the pinned converter refuses
it typed as `INVALID_SOURCE`.

Under the `mathjax` profile a batch of geometry residuals takes MathJax
4.1.3's row classes, fence stretch limits and line boxes:

- A plain `<mrow>` returns its last child's TeX class to the next sibling
  and receives the preceding class (`MmlMrow.setTeXclass`'s
  `updateTeXclass` thread), so nested rows, fences and operands keep
  MathJax's spacing; a row-final binary operator is demoted to Ord only
  when no atom follows the row (`<mphantom>` operands keep their Bin).
  The class context carries across explicit newlines and width breaks so
  a continuation line's first atom keeps its full-row class and takes no
  leading space.
- `<mstyle>`/`<math>` `maxsize` and `minsize` are inherited by `<mo>`
  tokens and by the delimiter pair of a row (the first and last `<mo>` of
  an `<mrow>`, beside the real `<mfenced>` hints). They ride the wire as
  the `maxsize`/`minsize` Symbol options (and a `minsize` styled hint,
  `PresentationStyle::min_size`); the fence layout reads the authored
  lengths in MathJax's `length2em` units, `maxsize` as a ceiling and
  `minsize` as a floor whose variant must reach the target without the
  delimiter factor or shortfall.
- Line boxes take MathJax's geometry: each line pads to a minimum 0.75
  em height and 0.25 em depth, display blocks centre their lines within
  the widest line, lines advance by the 0.2 em line leading (explicit
  inline newlines drop the leading between lines while the viewBox still
  carries it), and a display block's first line pads its top to the 0.75
  em strut.

The formula wire also gains the explicit `"symbol": true` Symbol option
(a large-operator spelling such as `<mi>∫</mi>` stays an identifier
Symbol instead of being promoted to an operator token, and a
large-operator Symbol encodes with the marker), the Symbol `maxsize`/
`minsize` options and `PresentationStyle::min_size`, and decodes
`Math::Function::Log` with its base and argument as the name's subscript
and superscript rather than a flat row.

Receipt-22 (`2027-01-01-conformance-22`, logifos 0.1.26) regenerates the
scoreboard with the MathJax profile's script and fraction residuals
(rs#360) and the long-`<mo>` spelling fix returning the six webkit-mathml
documents (rs#408): the profile STIX Two rows move from 4,650 to 4,839 at
>= 99 % ink agreement (95-99 % band 21 to 20; below 95 % 1,046 to 861;
mathjax 1,400 to 1,445, webkit-mathml 1,824 to 1,884, plurimath-testsuite
1,295 to 1,365, lasem 130 to 144) — 84.6 % of the 5,720 compared documents;
the median ink difference stays at 0; the default rows are unchanged
(1,836 / 133 / 3,751; median ink 0.3962) and the own-font profile median
moves 0.5045 to 0.4963; the profile refusals return from 440 to 434.

The `mathjax` profile's token pass no longer marks a long `<mo>` spelling
(over 16 bytes without whitespace) as an operator token (rs#408): the
layout's operator gate refuses such a spelling with `RESOURCE_LIMIT`, so
the source pass leaves it as the conversion's plain Symbol and it renders
as symbol text as it did before the pass. `<mo
stretchy="true">&DoubleVerticalBar;</mo>` and the `RenderMathMLOperator`
row render again, returning the six webkit-mathml documents receipt-20
newly refused.

Under the `mathjax` profile the script and fraction residuals take
MathJax 4.1.3's rules (rs#360):

- the absolute CSS lengths (`px`, `in`, `cm`, `mm`) of `mspace`, `mpadded`
  and `mtable` resolve at the call's root size rather than the
  script-scaled one (MathJax's `length2em` divides them by the root
  px-per-em, which the wrapper's `rscale` scales back to the root em);
  relative units (`em`, `ex`, `pt`, `pc`) and percentages keep the local
  size, and `q` reads unitless as in MathJax's grammar;
- a scripted `mi` token or operator base carries its TeX class and
  `autoOP` flag (`MmlMsubsup.setTeXclass`), so a scripted operator name
  (`sin^2 x`) is an operator atom and takes the thin space before the next
  operand, while a row or mstyle around an `mi` stays Ord;
- a pseudo-script operator (a prime, quote, degree or script figure) in
  the superscript or subscript position of `msup`, `msubsup` or
  `mmultiscripts` draws MathJax's `-tex-variant` glyph — the STIX Two
  Math face's `.var` companion glyphs (the large primes and quotes),
  measured by the face's `post` glyph names; every other `mo` keeps the
  normal glyph;
- an `<mfrac>`'s `numalign`, `denomalign` and `linethickness` are read
  from the source (the conversion drops the alignments and the wire
  decode ignores a nonzero rule): a source pass writes them as hints on
  the fraction, an unreadable authored spelling is ignored as MathML
  ignores an invalid attribute, and the mathjax fraction draws the
  authored rule thickness (named `thin`/`medium`/`thick`, a length, or a
  unitless multiple of the 0.06 em fallback) and its clearance;
- `<math mode="display">` (MathML 3) and `display="block"` beside
  `displaystyle="false"` follow MathJax's display convention;
- the token source pass walks inside a folded fence
  (`Math::Function::Fenced`), so the fence content's tokens are aligned and
  rewritten as the source reads (`<mn>-1</mn>` inside a fenced row draws
  the minus sign).

The default profile is unchanged.

Receipt-21 (`2027-01-01-conformance-21`, logifos 0.1.25) regenerates the
scoreboard with the `<mfenced>` attribute defaults, fence classes and
spacing (rs#393): the profile STIX Two rows move from 4,451 to 4,650 at
>= 99 % ink agreement (95-99 % band 25 to 21; below 95 % 1,241 to 1,046;
mathjax 1,215 to 1,400, plurimath-testsuite 1,288 to 1,295, webkit-mathml
1,820 to 1,824, lasem 127 to 130) — 81.3 % of the 5,717 compared documents;
the median ink difference stays at 0; the default rows are unchanged
(1,836 / 133 / 3,751; median ink 0.3962) and the own-font profile median
moves 0.5062 to 0.5045.

Receipt-20 (`2027-01-01-conformance-20`, logifos 0.1.24) regenerates the
scoreboard with the token identity, authored spacing and variant residuals
(rs#359) and the rgb()/rgba() colour decode (rs#402): the profile STIX Two
rows move from 4,236 to 4,451 at >= 99 % ink agreement (95-99 % band 46 to
25; below 95 % 1,432 to 1,241; plurimath-testsuite 1,183 to 1,288,
webkit-mathml 1,745 to 1,820, mathjax 1,183 to 1,215, lasem 124 to 127),
the median ink difference stays at 0; the default rows move from 1,834 to
1,836 at >= 99 % (below 95 % 3,747 to 3,751); the own-font profile median
moves 0.5122 to 0.5062; seven rgb()/rgba() documents return and six
webkit-mathml documents the token residuals newly refuse with RESOURCE_LIMIT
(layout budget exceeded, rs#408), the STIX Two refusal count 441 to 440 net.

Under the `mathjax` profile `<mfenced>` takes MathJax 4.1.3's attribute
defaults and delimiter spacing (rs#393): an absent `open`/`close` defaults
to `(`/`)` (the conversion read it as none whenever the other was
authored), an authored empty value is removed, `[ \t\n\r]` is stripped from
all three attributes, and a short `separators` list repeats its last
character to one separator per gap. A source pass writes MathJax's
effective delimiters and separators into each `Math::Function::Fenced`
node as upright fence-marked operators (a `Math::Formula::Styled`
`mathvariant: normal` and `fence: true` hint the wire decode and layout
read, with a Fenced `mathjax` option marking the separators upright). The
layout then applies MathJax's operator classes to them: a dictionary Rel
operator carrying `fence` is Open in prefix role and Close in postfix role
(`∥`, `∣`, `a`, `O`, `C`), so a `<mfenced>` row is the Inner atom
MathJax's `MmlMfenced` is even with non-stretchy delimiters; its open
delimiter takes the enclosing row's previous class (the row's own previous
atom, or the close class another `<mfenced>` returns) and the row returns
its close delimiter's class to the next sibling; a `<mspace>` has texClass
NONE and the class chain passes over it; and a MathJax table cell's width
includes its content's trailing italic correction. On the 254
mfenced-leading STIX Two profile cases staged from the reference corpora,
below-95 documents drop from 189 to 0, 252 agree at >= 99 % and 1 sits in
the 95-99 % band (the unchanged `stretch1`); the default profile is
unchanged.

The wire decode accepts CSS `rgb()`/`rgba()` colour spellings — a new
`MathColor::Rgba(rgb, alpha)` carried to the SVG fill as `rgba(r, g, b, a)` —
and an unmapped colour spelling on a `Color` wrapper or a `mathcolor`/
`mathbackground` hint is ignored (MathJax draws the default ink where CSS
ignores the invalid fill) instead of refusing the document (rs#402).

Receipt-19 (`2027-01-01-conformance-19`, logifos 0.1.23) regenerates the
scoreboard with the conversion boundary on plurimath 0.1.13 (presentation
attributes and CSS style declarations; plurimath-rs#108, #109) and the
line-breaking and display-overflow options (rs#286, rs#362): the profile
STIX Two rows move from 4,110 to 4,236 at >= 99 % ink agreement (95-99 %
band 41 to 46; below 95 % 1,569 to 1,432; mathjax 1,088 to 1,183,
webkit-mathml 1,722 to 1,745, lasem 116 to 124), the median ink difference
stays at 0; the default rows move from 1,774 to 1,834 at >= 99 % (below
95 % 3,818 to 3,747; median ink 0.4247 to 0.3962); the own-font default
median moves 0.6476 to 0.6323 and the own-font profile median 0.5334 to
0.5122; seven mathjax-corpus documents whose style colour spellings the
wire decode refuses move the refusals 434 to 441 and the compared set
5,720 to 5,714 (the rgb/rgba decode follows).

Under the `mathjax` profile a source pass restores the MathML token
identity, variants and spacing the conversion flattens (rs#359):

- An `<mo>` the conversion turned into a plain `Math::Symbols::Symbol`
  (`<mo>a</mo>`, `<mo>1</mo>`, `<mo>there exists</mo>`, the ascii arrows)
  becomes an operator-marked Symbol: it renders upright and takes the
  operator dictionary's class and spacing (a single-character `<mo>Δ</mo>`
  is the upright Delta, 667 units, not the italic 633; `a there exists b`
  takes thick space on both sides). An `<mo>` the conversion gave a symbol
  class keeps its class.
- An authored `lspace`/`rspace` on any `<mo>` is read from the source with
  MathJax's `length2em` grammar (the named math spaces, the
  em/ex/pt/pc/mu/px/in/mm/cm/% lengths, negative values clamped at zero)
  and rides the token as the wire's spacing hint; the conversion had
  dropped `lspace` and kept `rspace` only on a plain Symbol. `x <mo
  lspace="1em" rspace="2em">XXX</mo> y` now places the operator at 1 em and
  y after 2 em. An empty `<mo lspace="0em" rspace="0em"></mo>` keeps its
  hints and breaks the class chain — also through a nested collapsed
  function row — so `sin <mo lspace="0em" rspace="0em"></mo> x` takes no
  autoOP thin space.
- An `<mi>` the conversion gave a symbol class (`<mi>α</mi>`, `<mi>∂</mi>`,
  `<mi>⇀</mi>`, `<mi>∫</mi>`) becomes a plain Symbol carrying the source
  spelling: the single-character italic default applies, with MathJax's
  Greek symbol slots (partial differential U+2202 to U+1D715, nabla to
  U+1D6FB, the symbol variants of epsilon, theta, kappa, phi, rho and pi
  and the capital theta symbol to their slots). `<mi>∫</mi>` stays the
  natural identifier in display style too while `<mo>∫</mo>` is the
  operator token (thin space on each side inline, axis-centred); the
  layout's inline-integral identifier heuristic is replaced by this source
  identity. The bare arrow and accent operators the conversion wraps in
  accent functions (`→`, `^`, `_`, `~`, `..`, `¯`, `⏞`, `⏟`) are read as
  operators over no base, so `x → y` is MathJax's relation rather than an
  accent over an empty row.
- An `<mo>` made only of quote marks draws MathJax's remapped primes
  (`''` draws two U+2032 primes), a single hyphen-minus draws the minus
  sign, and U+2212 declares MathJax's STIX Two Math box (0.558 em high,
  0.04 em deep) while the glyph draws at its ink, so `x − y` has MathJax's
  viewBox.
- An `<mn>` takes MathJax's hyphen-to-minus remap (`<mn>-1</mn>` draws the
  minus sign) and a single letter the identifier italic would change takes
  the normal-variant hint (`<mn>b</mn>` upright).
- `<ms>` defaults to MathJax's curly quotes (`“…”`) unless the variant is
  monospace.
- `Math::Function::Mod` decodes in source order — left operand, `mod`,
  right operand — instead of putting the operator word first: `a mod b`
  now lays out as MathJax's 3311-unit row. An empty
  `Math::Symbols::Symbol` with options keeps its lspace/rspace hints
  instead of dropping them with the empty token; both corrections apply
  to the default profile too.
- Under the mathjax profile a `|` in the middle of a row is the
  dictionary's neutral Ord (not a stretchy fence); the row's first and
  last stretchy fences still stretch and centre on the axis.

The conversion boundary moves to plurimath 0.1.13: the MathML reader reads
presentation attributes (`mathcolor`, `mathbackground`, the legacy
`color`/`background`) and CSS `style` declarations (`color`, `background`,
`font-size`, `visibility`) into the Formula model's presentation hints, skips
the styled wrapper on structural table and stack rows, and keeps
`mathvariant` on `mrow` with a single background wrap (plurimath-rs#108,
#109); the engine's hint decode and layout already apply them (rs#314,
rs#326). The pinned revision is plurimath-rs
`28645469bfc851b041fb9cdd2b9b7e3a1a265833` (crates.io 0.1.13); the
`FORMULA_CONTRACT` digest of `plurimath/src/model.rs` is unchanged.

Under the `mathjax` profile a root row can break at MathJax 4.1.3's inline
break opportunities and an overflowing formula follows MathJax 4's
`displayOverflow` policy (rs#286, rs#362). The design gains `line_breaking`
(`width_px`, and `inline` — MathJax's `linebreaks.inline`, default `true`)
and `display_overflow`:

- a row wider than `line_breaking.width_px` breaks before its binary and
  relational operators — MathJax's default `linebreakstyle` (`before`), so
  the operator opens the continuation line as MathJax's own SVG output
  segments the canon documents — beside the explicit `mspace linebreak`
  breaks, which still split their row and further break under the width;
  the children between consecutive break opportunities pack greedily into
  lines of at most the width (a single wider segment takes its own line and
  overflows), each laid out as its own row, and the lines stack in the
  single emitted SVG with MathJax's 0.2 em line leading
  (`max(0.25 em, depth) + 0.2 em + max(0.75 em, next height)` baseline to
  baseline; the stack baseline rides the last line);
- `display_overflow`: `overflow` (default) keeps the natural width; `scale`
  shrinks the emitted document uniformly to the width through a `scale()`
  transform; `truncate` clips at the width with an explicit
  `<clipPath id="logifos-clip">`; `linebreak` breaks the row for inline and
  display math alike and regardless of `line_breaking.inline`. `scale` and
  `truncate` leave the layout untouched;
- the fields need the `mathjax` profile (an overflow policy other than
  `overflow` also needs `line_breaking.width_px`) and refuse
  `INVALID_REQUEST` at their paths otherwise; a row that fits the width, a
  design without the fields, and every non-`mathjax` render stay
  byte-identical to today;
- the CLI gains `--line-width-px` and `--display-overflow`.

`docs/CONFIG.adoc` records the break rules and the policies;
`docs/CONTRACT.md`, the request schema and the contract checker carry the
new design fields (the checker also accepts `design.profile`, which the
schema already allowed).

Receipt-18 (`2027-01-01-conformance-18`, logifos 0.1.22) regenerates the
scoreboard with the integral/sum script and limit placement (rs#313) and
the merror recovery box (rs#315): the profile STIX Two rows move from
4,104 to 4,110 at >= 99 % ink agreement (below 95 % 1,575 to 1,569;
mathjax 1,083 to 1,088, lasem 115 to 116), the median ink difference stays
at 0; the merror recovery returns twenty-four previously refused documents
to the STIX Two rows (logifos refusals 458 to 434, both rendered 7,190 to
7,214) and seventy-five to the own-font rows (refusals 1,060 to 1,012;
both rendered 13,911 to 13,959); the default rows are unchanged (1,774 /
128 / 3,818; median ink 0.4247) and the own-font profile median ink stays
at 0.5334.

Under the `mathjax` profile malformed and empty MathML recovers into the
`merror` box MathJax 4.1.3 renders (rs#315). A source pass reads the
MathML source and rewrites every element MathJax's verification replaces
by an error box — the element's kind name as the `mtext` label — and the
layout paints every `merror` as MathJax's error box: a yellow panel
behind the content, the content painted red, and an `mtext` child drawn
as MathJax's explicit-font text (the 0.6 em-per-character, 0.75 em high,
0.2 em deep placeholder box, the label at 0.958 em on the box baseline).
The pass recovers:

- the arity violations: `mfrac`, `mroot`, `msub`, `msup`, `msubsup`
  (three children), `munder`, `mover`, `munderover` (three children)
  with a wrong child count, and an empty `maction`, `mmultiscripts`,
  `mlabeledtr` or `semantics` (an empty `msqrt` stays MathJax's radical
  with an empty radicand);
- an explicit `mathvariant` outside MathJax's vocabulary (its 4.1.3 set,
  the `inital` spelling included; the value is not trimmed);
- an `mtr`/`mlabeledtr` outside an `mtable` and an `mtd` outside a row
  (`fixMtables` re-parents an `mtd` directly under an `mtable` into a
  synthetic row);
- an `mprescripts` or `none` outside an `mmultiscripts`, and an
  `mprescripts` repeated inside one;
- a `math` nested in another `math`.

An outer replacement hides the elements inside it, as MathJax's outer
`mError` detaches the subtree before its children verify, and the content
of `annotation`/`annotation-xml` is not verified. A replacement inside an
`mtable` or an `mtr`/`mlabeledtr` is wrapped in the synthetic row and cell
MathJax's `fixMtables` builds around a loose child, so the conversion
keeps the box as a cell. The rewrite runs before the conversion on the
wire's `parse` and in the corpus pipeline, so the model, the alternative
text and the layout all read the recovered document. The default profile
is unchanged.

Receipt-17 (`2027-01-01-conformance-17`, logifos 0.1.21) regenerates the
scoreboard with the operator dictionary, the fenced-row Inner class and the
token spacing (rs#359): the profile STIX Two rows move from 3,760 to 4,104
at >= 99 % ink agreement (95-99 % band 47 to 41; below 95 % from 1,913 to
1,575; plurimath-testsuite 861 to 1,183, lasem 109 to 115, mathjax 1,070 to
1,083, webkit-mathml 1,719 to 1,722), the median ink difference stays at 0;
the default rows are unchanged (1,774 / 128 / 3,818; median ink 0.4247) and
the own-font profile median ink difference moves from 0.5545 to 0.5334.

Under the `mathjax` profile integrals and sums/products take their
script-versus-limits placement from the source's MathML element
(rs#313): plurimath's conversion collapses `<munder>`, `<mover>` and
`<munderover>` over `∫`, `∮`, `∑` and `∏` and the `<msub>`, `<msup>` and
`<msubsup>` script forms into one node (`Int`, `Oint`, `Sum`, `Prod`), so
the wire laid every integral's limits out as scripts beside the sign and
every sum's scripts as limits. A source pass — the profile's model pass
beside the display-convention and `mtable` passes (rs#304, rs#358) —
rewrites each matched operator node into `Underover`, `Underset` or
`Overset` for an under/over source element or `PowerBase`, `Base` or
`Power` for a script form, over the bare
`Math::Symbols::{Int,Oint,Sum,Prod}` operator token; a collapsed node's
absorbed row body (`organize_row`'s `parameter_three`) stays the
construct's following sibling. A display `<munderover>` integral now
carries its limits above and below the large integral sign — at 18 px/em
with STIX Two Math it lays out 31.638 × 68.878 px, matching MathJax
4.1.3's box to the thousandth (the issue's 163 × 185 px scripted box at
72 px/em becomes 127 × 276, MathJax's 127 × 276; ink agreement 12.6 % to
97.8 %) —
and the corpus's `LaTeXToMathML/limits-1-ref`, `mover/mover3` and
`moAmovable15` documents reach 100 % ink agreement from 21 %, 23 % and
40 %. An authored `movablelimits` on the base rides a style hint, so an
inline `movablelimits="false"` sum keeps its limits and an inline
`movablelimits="true"` integral moves them beside the sign, MathJax's
`hasMovableLimits` rule in the element's own display style. The default
profile is unchanged.

The speech narrator follows MathJax 4.1.3's ClearSpeak rules (SRE 5)
for the constructs the typed model carries (rs#364):

- Fractions read "over" when both sides are simples (`x over y`) and
  "the fraction with numerator … and denominator …" otherwise, with
  small integer fractions read as words (`one half`, `two thirds`,
  `five halves`, `two oneths`; numerator 1–19, denominator 1–10); a
  mixed number reads "2 and one half".
- Roots read "the square root of", "the cube root of", "the fourth root
  of", "the n-th root of" (numbers worded to ten, numeric ordinals from
  eleven, letters as `n-th`, compound indices part by part); powers read
  "squared", "cubed", "to the n-th power", "to the negative 1 power",
  "to the 0 power", "to the 21st power" and "raised to the … power" for
  compound exponents; subscripts and combined scripts read "sub" with
  the same power phrase (`x sub i squared`).
- Function applications read ClearSpeak's function names and argument
  forms: `sine x`, `the sine of open paren x plus 1 close paren`,
  `sine squared x`, `the inverse sine of x`, `hyperbolic sine of x`,
  `l n x`/`l n of x`, `the log base 2 of x`, `exp x`, `f of x`,
  `f of open paren x plus 1 close paren`, `f inverse of x`,
  `f squared of x`, `f prime x`, `determinant A`, `the gcd of open
  paren a comma b close paren`, `max of open paren a comma b close
  paren`; a simple letter with a simple parenthesized argument reads
  "a of b", a complex one multiplies (`a times open paren b plus c
  close paren`).
- Operator names follow SRE's English symbol table: Greek letters by
  name (`theta`, `alpha`, `pi`, `triangle` for Δ, `partial
  differential`, `nabla`), `is a member of`, `is not a member of`,
  `subset of`, `subset of or equal to`, `superset of`, `union`,
  `intersection`, `set minus`, `almost equals`, `is identical to`,
  `right double arrow`, `left right double arrow`, `proportional to`,
  `empty set`, `infinity`; `*` reads `asterisk`, `,` `comma`, `:`
  `colon`, `!` `factorial`, and a leading `−` reads `negative`.
- Implicit multiplication reads with a space for adjacent identifiers
  (`a b`, `2 x`) and "times" when an operand is fenced (`2 times x`,
  `open paren x plus 1 close paren times y`); an invisible-apply glue
  makes a letter a function.
- Sets and intervals read `the set of all x such that …`, `the set of
  all x in R such that …`, `the set 1 comma 2 comma 3`, `the interval
  from a to b including a but not including b`, `the interval from 0
  to infinity not including 0`, and ordinary fences drop around simple
  content (`(x)` → `x`, `[x]` → `x`) and keep their bracket words
  otherwise.
- Integrals, sums, products, big unions and limit functions read their
  limits and body: `the integral from 0 to 1 of x d x`, `the double
  integral of f d x`, `the contour integral over C of f d z`, `the sum
  from i equals 1 to n of i`, `the sum over i of i`, `the sum under n
  of i`, `the product from i equals 1 to n of i`, `lim over x right
  arrow 0 of f of x`, `max over x of f`.
- Matrices read `the 2 by 2 matrix Row 1: a b Row 2: c d`, row and
  column vectors, `the 1 by 1 matrix with entry a`, column-labelled
  complex cells, `the determinant of the 2 by 2 matrix …`, and bare
  tables `2 lines Line 1: a b Line 2: c d`; overbrace/underbrace and
  accents read `x hat`, `x bar`, `x right arrow`, `x dot above`,
  `a plus b with bottom brace below`; absolute values, metrics, floors
  and ceilings read `the absolute value of x`, `the metric of x`,
  `floor of x`, `ceiling of x`; string literals read their text,
  enclosures read `enclosed with box …` and `crossed out …`.
- The SSML rendition (rs#265) wraps single-letter Latin identifiers in
  `<say-as interpret-as="character">` as SRE does, uses SRE's 250 ms
  short pause and 750 ms matrix-heading pause, and pauses after a big
  operator's limits and before a structured function argument. The
  `<mark>` paths, their node scheme and the plain `aria-label` are
  unchanged.
- `logifos_model::speech::braille` transcribes a formula into Euro
  Braille (SRE 5's `euro` braille code) from SRE's euro character
  tables and structural spelling, pinned against MathJax 4.1.3's
  TeX-sourced braille labels; the wire `alt_text` options are
  unchanged.

Receipt-16 (`2027-01-01-conformance-16`, logifos 0.1.20) regenerates the
scoreboard with the mtable attributes and row-relative cells (rs#358) and
the menclose/mpadded/mphantom residuals (rs#361): the profile STIX Two rows
move from 3,622 to 3,760 at >= 99 % ink agreement (95-99 % band 60 to 47;
below 95 % from 2,033 to 1,913; mathjax 957 to 1,070, lasem 101 to 109,
webkit-mathml 1,702 to 1,719), the median ink difference stays at 0; the
logifos refusal count falls from 468 to 458, both rendered rises from 7,180
to 7,190 and the compared set from 5,715 to 5,720; the default rows keep
1,774 at >= 99 % (below 95 % 3,818; median ink 0.4247) and the own-font
profile median moves 0.5651 to 0.5545.

Under the `mathjax` profile the token spacing follows MathJax 4.1.3's own
operator dictionary and TeX-class rules (rs#359). Operators class from
MathJax's `OPTABLE` (prefix, infix, postfix, with its form fallback order)
rather than the MathML Core categories: the relations the Core table
lacked (`∈`, `≤`, `⊂`, `⊆`, `≠`, `≡`, `≈`, …) are Rel (thick space both
sides), `|` infix is the neutral Ord (no space), `:` is Rel, and a
multi-letter `<mo>` (`mod`, `sin`, …) is an Op through MathJax's
`^[a-zA-Z]{2,}$` operator-name rule. A row whose first and last children
are stretchy fence operators is an Inner atom (`markMrows`), so `sin(x)`
and `max {…}` take the Op → Inner thin space. An operator with explicit
`lspace`/`rspace` breaks the class chain and takes MathJax's MathML
spacing (the authored side, and MathJax's `Zr` default for the other).
A pseudo-script operator (quotes, `*`, degree and script figures, primes)
takes MathJax's inherited zero spacing and breaks the class chain.
Unicode spaces inside token text (U+2009 thin, U+200A hair, U+00A0) are
measured from the face's own glyph under the profile (the STIX Two Math
thin space is 0.125 em, not 3/18); the default profile is unchanged.

Under the `mathjax` profile menclose, mpadded, mphantom and the radical
follow MathJax 4.1.3's residuals (rs#361):

- menclose ports the complete `SvgMenclose` notation table: the filled
  arrows (`uparrow`, `downarrow`, `leftarrow`, `rightarrow`,
  `updownarrow`, `leftrightarrow`, and the diagonal `updiagonalarrow`,
  `northeastarrow`, `southeastarrow`, `northwestarrow`,
  `southwestarrow`, `northeastsouthwestarrow`,
  `northwestsoutheastarrow`) with MathJax's arrowhead polygon and
  extenders, the stroked `phasorangle` polyline with round caps and
  mitre joins, and `radical` as an msqrt wrapper whose surd extenders
  combine with any sibling notation. Each notation's `remove` list is
  MathJax's (including its `downarrow` `verticakstrike` spelling, which
  removes nothing, and the order-dependent mutual removal of
  `updiagonalarrow`/`northeastarrow`), the strikes take MathJax's
  `lineData` offsets (`verticalstrike`/`horizontalstrike` centre through
  `getOffset`), and the content box width carries the content's trailing
  italic correction (a `box` around upright `f` spans 0.913 em, not
  0.841).
- mpadded resolves MathJax's `dimen` grammar for signed leading-dot
  extents (`-.25 height`, `-.5em`), includes the content's italic
  correction in the content box (`width="2width"` over upright `f`
  doubles 0.379 em), and its wrapper carries no italic correction into
  the row; its `mathbackground` panel covers the resolved box.
- mphantom keeps its content's extent and paints none of it — child
  glyphs, rules and `mathbackground` panels — while its own
  `mathbackground` panel paints behind the empty footprint; the
  mathjax-profile background panel spans the wrapper's outer width
  (trailing italic correction included).
- The mathjax-profile SVG viewBox clamps both axes to MathJax's
  `createSVG` minimum extent (0.016 em: 0.288 px at the corpus layout),
  so a zero-extent box (`<mpadded height="0" depth="0">`) still carries
  a nonzero viewport.
- The mathjax-profile radical's overbar and width include the
  radicand's trailing italic correction.

Receipt-15 (`2027-01-01-conformance-15`, logifos 0.1.19) regenerates the
scoreboard with the style presentation hints (visibility, mathsize; rs#314),
the accent/limit/stretchy placement rules (rs#360) and the inline integral
identifier class (rs#357): the profile STIX Two rows move from 3,434 to
3,622 at >= 99 % ink agreement (below 95 % from 2,143 to 2,033; webkit-mathml
1,546 to 1,702, plurimath-testsuite 833 to 861, mathjax 954 to 957, lasem
100 to 101), the median ink difference stays at 0; the default rows stay at
1,774 / 128 / 3,813 (median ink 0.4247) and the own-font profile median
moves 0.5759 to 0.5651.

Under the `mathjax` profile `mtable` geometry follows MathJax 4.1.3's
table vocabulary beyond the `frame`, `rowlines` and `columnlines` the
conversion carries (rs#358): a source pass reads the table's own
`rowspacing`, `columnspacing`, `columnalign`, `rowalign`, `width`,
`columnwidth` (auto, fit, length and percent), `equalrows`,
`equalcolumns`, `align` (top/bottom/center/baseline/axis, with an
optional 1-based or negative row), `framespacing`, `displaystyle`, `side`,
`minlabelspacing`, and the `indentalign`/`indentshift` inherited from
`<math>`/`<mstyle>`, into the model's table options; the inheritance
covers every table default attribute, while `displaystyle` and
`indentalign`/`indentshift` on the table element itself stay unread as in
MathJax. The conversion's separator cells for `solid` columnlines are
removed now that the layout draws the rules. A cell's own `columnalign`
or `rowalign` (or a row's) that differs from its column or row rides a
cell hint. A cell's box-tree content — a `mathbackground` panel, a
fraction bar, a rule — is now placed relative to its row in the stack
instead of at a table-absolute offset, so later rows no longer double
their row offset. Fixed widths distribute their leftover over `fit`
columns (or `auto` columns when no `fit` column exists), `columnwidth`
entries and equal rows/columns are honoured, a concrete `width`
attribute sets the canvas, and an authored `framespacing` replaces the
0.4 em / 0.5 ex default. `mlabeledtr` rows decode their label outside the
grid (`TableStyle.labels`) and lay it out on `side`, the widest label
plus `minlabelspacing` from the grid: inline tables pay the margin on the
label's side only, display-block tables centre the grid between two
margins and move it by `indentshift` inside that canvas. The default
profile's layout and output are unchanged.

Under the `mathjax` profile an inline integral sign is MathJax's
single-character `<mi>`: a bare `Math::Function::Int`/`Oint` token in
inline style is an ordinary identifier atom — no operator-class spacing
and no axis-centred large-operator box — so it advances at the face's
0.684 em `uni222B` advance; a scripted integral keeps the operator class
and display style keeps the large-operator token (rs#357). Rows pass the
TeX class of the next atom down to a nested row's trailing token the way
MathJax's `setTeXclass` threads the last node up the mrow chain, so an
operator name (`autoOP`) before a Bin or Rel becomes Ord across the row
boundary: plurimath-testsuite `000001/tokens/mathml-tokens-061`
(`<mrow><mrow><mi>∫</mi><mi>sin</mi></mrow><mo>=</mo><mi>cos</mi>
</mrow>`) lays out 4.5706 em (82.27 px at 18 px) at the MathJax canon's
glyph positions, where the inner row's trailing `sin` was not adjusted by
the outer `=`. The operator TeX class falls back to the other dictionary
forms where the position form has no entry (MathJax's `getOperatorDef`),
so a trailing `+` takes the infix Bin class. Multi-character
function-class names (`sin`, `cos`, `max`, `arcsin`, ...) lay out at
MathJax's upright mi widths — the face's glyph advances plus the last
character's italic correction — now pinned by the layout tests.

Under the `mathjax` design profile, accent and script placement follows
MathJax 4.1.3 more closely (rs#360):

- An accent over raises the base's outer bbox height to the x-height in
  MathJax (CommonMover/CommonMunderover mutate the base wrapper's cached
  bbox), and the base's `mathbackground` panel is painted over that bbox:
  a raised base's panel now covers the raised height, matching MathJax's
  background rectangles (e.g. a 2px `<mspace mathbackground>` under an
  accent paints the x-height).
- A stretchy dictionary accent with horizontal delimiter data (U+2192 and
  the arrow, harpoon, bracket and brace families) is sized and stretched
  from its source character's delimiter before the output remaps an
  accent: `stretchChildren` selects the delimiter variant and bypasses
  `defaultAccentMap`, so `→` stays U+2192 instead of being rewritten to
  U+20D7, and the `mathaccent` property keys on the source character
  before the remap (`→` is `mathaccentsWithWidth`: it keeps its width).
  Only a direct operator child of the mover/munder/munderover takes the
  property.
- An `mtext` token carries no italic correction into its width or into
  accent/script base geometry (MathJax adds a token's `ic` to the width
  for `mi` and `mo` only), so a mover over `<mtext>` aligns to the bare
  advance.

Receipt-14 (`2026-12-31-conformance-14`, logifos 0.1.18) regenerates the
scoreboard with the named-colour table and the zero mspace extent decode
(rs#369): the five documents receipt-13 refused render again, returning the
logifos refusal count from 473 to 468, both rendered from 7,175 to 7,180,
and the compared set from 5,711 to 5,715 (four of the recovered documents
score below 95 % and one is multi-line, not compared); the bands stay at
3,434 / 138 / 2,143 with median ink difference 0.

The wire decode's named-colour table now carries the CSS Color 4 colour
keywords (pink, burlywood, darksalmon, … — the corpus's mspace and mtable
`mathbackground` values), and an `<mspace>` extent spelling that is not a
length (a unitless number, an empty or whitespace-only value) decodes as
MathJax's zero extent instead of refusing the document (rs#369).

The MathJax profile's style presentation (logifos#314): the model's
`PresentationStyle` gains a `visibility` hint (the hint carrier's
`visibility` key; `hidden` keeps the layout space and removes the painted
output), and a `mathsize` hint now resolves under the `mathjax` profile in
MathJax's `length2em` grammar — em/ex (0.431 em)/pt (0.1 em)/pc/mu/px/in/
cm/mm at MathJax's values, a percentage of the inherited size, and a bare
number as that many times the inherited size — where the CSS pixel reading
used before; the named `normal`, `big` and `small` sizes decode to 1 em,
2 em and 1/sqrt(2) em through the hint carrier. The conversion itself
(plurimath-rs#108) reads the `mathcolor` / `mathbackground` attributes
(and the legacy `color` / `background` spellings) on any element, the CSS
`style` declarations `color`, `background-color`, `font-size`,
`visibility`, `font-weight` and `font-style`, and `mathsize` on tokens,
`mspace`, `mstyle` and the root `math`; its release and the boundary pin
follow.

Receipt-13 (`2026-12-31-conformance-13`, logifos 0.1.17) regenerates the
scoreboard with the `<mspace>` extents kept through plurimath 0.1.12: the
profile STIX Two rows move from 2,973 to 3,434 at >= 99 % ink agreement
(138 in the 95-99 % band; below 95 % from 2,614 to 2,139), the median ink
difference stays at 0; per corpus the >= 99 % band is 954 (mathjax), 1,546
(webkit-mathml), 833 (plurimath-testsuite), 100 (lasem) and 1 (jeuclid);
the default rows move from 1,747 to 1,774 at >= 99 % (median ink 0.5836 to
0.4247), the own-font default median moves 0.7176 to 0.6474 and the
own-font profile median 0.6335 to 0.5757; five documents whose mspace
extents or CSS named colours the wire decode refuses move the logifos
refusal count from 468 to 473.

The conversion boundary moves to plurimath 0.1.12: the MathML reader keeps
a plain `<mspace>` as `Math::Function::Mspace` with the authored `width`,
`height` and `depth` (null when absent, an authored empty attribute kept as
written) and wraps an authored `mathbackground` in the `Color` background
panel (plurimath-rs#106, plurimath#837, plurimath-ts#271); the engine's
`Formula::Space` box and the mathjax-profile `length2em` extent resolution
already exist (rs#161, #354). The pinned revision is plurimath-rs
`08e819ca878a63a15f5ac5bc673c5c6b401a1e8f` (crates.io 0.1.12); the
`FORMULA_CONTRACT` digest of `plurimath/src/model.rs` is unchanged.

Receipt-12 (`2026-12-31-conformance-12`, logifos 0.1.16) regenerates the
scoreboard with the `<mfenced>` default comma separator (plurimath 0.1.11):
the profile STIX Two rows move from 2,911 to 2,973 at >= 99 % ink agreement
(128 in the 95-99 % band; below 95 % from 2,676 to 2,614) and the median
ink difference falls from 0.0044 to 0; per corpus the >= 99 % band is 833
(plurimath-testsuite), 1,400 (webkit-mathml), 640 (mathjax), 99 (lasem) and
1 (jeuclid); the default rows keep their bands (median ink 0.5928 to
0.5836), and the own-font profile median ink difference moves from 0.6370
to 0.6335.

An `<mspace>` extent now resolves under the `mathjax` profile with MathJax's
`length2em` grammar (em/ex/px/pt/pc/in/cm/mm/mu at MathJax's values, the
resolution mpadded and the table widths already use), and the model's
`Length` accepts MathJax's named mathspace lengths (`mediummathspace`,
`thinmathspace`, their negative forms) that the corpus's `<mspace>`
documents author (rs#346 follow-up).

The conversion boundary moves to plurimath 0.1.11: the MathML reader keeps
the `<mfenced>` default comma separator (plurimath-rs#101, plurimath#827,
plurimath-ts#267) — a Fenced whose options name no separator carries
`"separators": ","` while an authored `separators=""` stays none — which
the wire decode already lays out as the separator operators between the
row's children. The pinned revision is plurimath-rs
`3d937d5a49f61a8c796b9e263dfea01707c94a3a` (crates.io 0.1.11); the
`FORMULA_CONTRACT` digest of `plurimath/src/model.rs` is unchanged.

Receipt-11 (`2026-12-31-conformance-11`, logifos 0.1.15) regenerates the
scoreboard with the nested-row display fix (rs#346): the profile STIX Two
rows move from 2,871 to 2,911 at >= 99 % ink agreement (128 in the 95-99 %
band; below 95 % from 2,715 to 2,676), the median ink difference from
0.0076 to 0.0044 (plurimath-testsuite's from 0.2056 to 0.0982), the >= 99 %
band per corpus 777 (plurimath-testsuite), 1,398 (webkit-mathml), 638
(mathjax), 97 (lasem) and 1 (jeuclid); the own-font profile median ink
difference moves from 0.6376 to 0.6370; the default rows are unchanged.

Under the mathjax profile the source's display convention reaches every
nested row (rs#346): `apply_mathjax_display` rewrites the `displaystyle` of
every `Math::Formula` row, not only the root's — the conversion marks each
row with the inherited `displaystyle: true` default, and a nested row's
`Styled` hint overrode the root's inline style (a plain `<math>` laid its
large operators, fractions and scripts out in display style). A nested
`<mstyle displaystyle="…">` now decodes to its display hint: the wire's
`Math::Formula::Mstyle` carried the field validated but unread, so an
authored displaystyle is honored under either profile. Measured with the
0.1.14 runtime over the 857 receipt-10 failing profile STIX Two documents
whose model had a nested row under an inline root: 97 improve, 3 fall (all
far below 95 %), and 41 cross the 95 % band (40 to >= 99 %).

The conformance harness counts a document whose MathJax SVG carries a
`<text>` element as rendered and not compared (rs#338): MathJax writes a
character its bundled SVG font lacks (a mathtext variant the font package
omits, an unknown character, an explicit-font `mtext`) as `<text>` for the
page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM
adaptor has no text metrics — it sizes the box from MathJax's
unknown-character defaults (0.6 em wide, 0.95 em high per character), not
from a glyph; the rasterizer previously loaded the grading face for those
SVGs. Receipt-10 (`2026-12-31-conformance-10`) regenerates the 0.1.14
scoreboard with the class (`raster_text_fallback` in the receipt rows and
totals; the receipt table gains a `text fallback, not compared` column):
1,110 of the 7,180 both-rendered STIX Two documents and 2,457 of the 13,866
own-font documents. The compared STIX Two set is 5,715 documents per row:
the profile rows' median ink difference falls from 0.3774 to 0.0076 (below
95 % from 3,819 to 2,715, >= 99 % from 2,877 to 2,871), the default rows
from 0.6349 to 0.5928 (below 95 % from 4,961 to 3,851); the own-font median
ink difference moves from 0.6568 to 0.6376 (profile) and from 0.7361 to
0.7228 (default).

The conversion boundary moves to plurimath 0.1.10: the MathML reader applies
`mathvariant` to `<mtext>`, `<mn>` and `<ms>` tokens (plurimath-rs#100) — the
token takes the `Math::Function::FontStyle::<Variant>` wrapper `mi` and `mo`
already had, so `<mtext mathvariant="bold-fraktur">A</mtext>` reaches the
variant glyph through the rs#334 literal-text path instead of rendering
upright. The pinned revision is plurimath-rs
`1a6884d9c8a283bf8cb27147e77c33d181966b8f` (crates.io 0.1.10); the
`FORMULA_CONTRACT` digest of `plurimath/src/model.rs` is unchanged.

The conformance harness scores a blank-vs-blank document as agreeing
(rs#337): when neither raster draws any ink there is no disagreeing pixel,
so agreement is 1 (it was 0). Receipt-8 (`2026-12-30-conformance-8`)
regenerates the 0.1.13 scoreboard with the rule: the STIX Two mathjax-profile
rows move from 2,256 to 2,443 at >= 99 % ink agreement (4,472 to 4,285 below
95 %) and the median ink difference from 0.4975 to 0.4134; the own-font
profile rows from 9 to 367 and the default rows from 1 to 357 (own fonts)
and 1,174 to 1,353 (STIX Two). A blank logifos render against a document
MathJax inks still scores 0 (274 rows, mostly `mspace` with a
`mathbackground`).

Literal text (`mtext`) decodes as its own node (`Formula::Text`) instead of a
symbol carrying a synthetic normal variant (rs#301 follow-up): a `mathvariant`
on an `<mtext>` token — an explicit attribute or an enclosing `<mstyle>`, which
plurimath wraps in a `FontStyle` class — now reaches the glyph through the
Unicode Mathematical Alphanumeric Symbols mapping, while plain `<mtext>`
stays upright and `<mi>` keeps the Core single-character identifier italic
default. The wire keeps the `Math::Function::Text` class through a model
round trip.

The conformance harness counts a document whose MathJax SVG embeds HTML the
rasterizer cannot parse (`<annotation-xml>` rendered in a `foreignObject` as
`<mjx-html>`) as rendered and not compared (`raster_unparsable` in the
receipt rows and totals); the receipt table gains an `unparsable, not
compared` column. It rasterizes a MathJax SVG that carries a `<text>`
element (a character MathJax's SVG font lacks: a mathvariant glyph, an
unknown character) with the pinned STIX Two Math face — previously no font
was loaded and the text drew no ink; every other SVG still rasterizes with
no font.

MathJax profile (rs#284): a named design preset, `profile: "mathjax"`, lays a
formula out with MathJax 4's TeX rules — the TeXBook atom-class row spacing
table (an `mo` from the operator dictionary mapped to the TeX classes, a
multi-character alphanumeric identifier an operator atom, the Bin/Rel
adjustments), MathJax's TeX fraction parameters (`num1`/`num2`/`num3` and
`denom1`/`denom2`, the rule on the 0.25 em axis, the 0.12 em + 0.1 em
padding) and the 0.05 em script space where the design names no value of its
own. The CLI gains `--profile mathjax`. The profile also shares identical
glyph outlines once in `<defs>` and places them with `<use href="#gN" x y>`
(rs#285), cutting the emitted size; the default emission is unchanged. The
profile's italic corrections are MathJax's STIX Two per-glyph values
(`crates/logifos-layout/src/mathjax_ic.rs`, rs#294) in place of the face's
MATH-table corrections, and every token carries its correction inside its
width the way MathJax composes rows (the integral family's face advance
already contains its ic, so none is added there). The profile's script geometry is
MathJax's (rs#295): the shifts from MathJax's font parameters
(`sup1`/`sup2`/`sup3` 0.413/0.363/0.289, `sub1`/`sub2` 0.15/0.247,
`sup_drop` 0.386, `sub_drop` 0.05, `x_height` 0.479, `rule_thickness`
0.068), the sub/sup pair's three-rule minimum separation with the 4/5
x-height raise, the 0.033 em `extra_ic` on scripted base widths and the
adjusted italic correction (1.05 ic + 0.05 em) for paired scripts, the
1/sqrt(2) `scriptsizemultiplier` per scriptlevel capped at level 2, the
`prime` style of a subscript's nested superscripts, the display large
operator's own italic corrections, and MathJax's mmultiscripts placement
(prescripts right-aligned after one script space, postscripts
left-aligned after the base's width). Plurimath's script-form big
operators (`Int`, `Oint`) decode as sub/superscripts, matching its MathML
writer, while `Sum` and `Prod` keep under/over limits. The profile centres
the large operators on the math axis (the display form is MathJax's
`-largeop` glyph — the largest fixed vertical variant, drawn with its own
ascent from the box top; the inline form the face's glyph), and the
munder/mover/munderover limits take MathJax's geometry: `big_op_spacing1`
to `5` (0.111, 0.167, 0.2, 0.6, 0.1 em), the 0.75 ic skew of the limits,
the centred placement, and `big_op_spacing5` added above an over script
and below an under script (rs#296). Plurimath's `Overset` and `Underset`
carry the script in `parameter_one` and the base in `parameter_two`; the
wire now reads and writes them in that order (a `<mover>`/`<munder>` of a
non-accent mark previously laid out with base and script swapped). Under the profile a
MathML `parse` writes the source's display convention into the model root
(rs#304; `logifos::api::mathjax_display`, shared with the corpus harness):
inline unless the root asks for `display="block"` / `displaystyle="true"` or
wraps its content in a top-level `mstyle displaystyle="true"`, as MathJax
reads it — so `logifos::api::render_mathml` and `logifos render --profile
mathjax` lay inline sources out like MathJax; parsing without the profile
keeps the conversion's `displaystyle: true` default. The profile's radical
geometry is MathJax's (rs#297): the surd is stretched to the radicand's
height and depth plus `rule_thickness`, `surd_height` (0.068 em) and a
quarter of `x_height` (display) or of the rule thickness (inline); the
first fixed variant at or above that height keeps its own ink, and a
taller radical is assembled in MathJax's STIX Two way — heights round up
to `2.2 + k * 0.65` em (`fullExt`), the stretched box takes the normal
surd's depth share, the top and bottom pieces hug the box and the
extender glyph is scaled vertically to the gap the 0.07 em `VFUZZ`
overlap leaves; the overbar rule sits MathJax's `getPQ` clearance above
the radicand and a root's degree takes `getRootDimens`/`rootHeight`
(0.6 em, or 0.5 em of an assembled surd's width, and the 1.9 em assembled
root height). MathJax's fraction rule spans only the children's width plus
the 0.1 em padding, inset by the 0.12 em `nulldelimiterspace` on each side
of the fraction box, and MathJax's `texprimestyle` — the radicand of a
radical and the denominator of a fraction — gives their nested
superscripts the `sup3` shift (0.289 em).

The profile's stretchy fences are MathJax's (rs#298): a row with more than
one live child stretches each fence to the box extents of its non-fence
children (all children when every live child is a fence), the target
`2 * max(h - 0.25, d + 0.25)` em about the 0.25 em axis when `symmetric`
(the dictionary default for fences) or `h + d` when `symmetric="false"`,
eased by `delimiterfactor` 0.901 and `delimitershortfall` 0.3 em to
`max(C * 0.901, C - 0.3)`; the first fixed size variant reaching the target
is drawn centred on the axis, the largest variant where no assembly exists,
and a taller fence is assembled from the OpenType MATH table's top, bottom,
middle (`{ }`) and extender parts: the box from the base glyph's ink heights
and the extender's advance, the extender glyph scaled to 1.5 times the gap
the 0.07 em `VFUZZ` overlaps leave; a `stretchy="false"` fence keeps its
glyph, centred on the axis.

The profile's table geometry is MathJax's (rs#299): no cell padding, a
0.75 em / 0.25 em strut on every cell, rowspacing 1ex (0.431 em) and
columnspacing 0.8 em by default with the authored spacing, alignment, line,
frame and width attributes read in MathJax's length units (ex 0.431 em, pt
0.1 em, pc 1.2 em, px at 16.7015 px/em) and repeat-last lists, 0.07 em rules
that consume their gap slot, framespacing 0.4 em / 0.5 ex inside a frame,
equal rows sharing the tallest total, a fixed width spread over the auto
columns, and the table centred on the 0.25 em axis.

The profile's enclosures are MathJax's (rs#301): the notation list is
filtered against MathJax's table and its `remove` rules (a box drops the
single-side notations, actuarial the top and right, madruwb the bottom and
right), and each notation extends the box on only the sides it draws —
`thickness` 0.067 em plus `padding` 0.2 em, the 0.2 em band of the
horizontal and vertical strikes, the long division symbol's
[0.267, 0.2, 0.2, 0.4335] em. The border is a 0.067 em rule, roundedbox
rounds its corners with radius 0.267 em, circle is the inscribed ellipse,
the diagonal strikes run between the half-thickness-inset corners, and
longdiv draws its top bar and left bowl as the SVG arc's half ellipse with
the radii scaled up to the chord. The wire decodes a menclose without a
notation as `longdiv`, MathML's default enclosure, in both profiles.

Conformance canon for the profile (rs#284): `logifos-corpus --canon mathjax
--profile mathjax` renders the `mathjax` profile canon under
`corpus/canon/logifos-mathjax/<font>/`, laying each MathML document out in
MathJax's display style (inline unless the root asks for `display="block"` /
`displaystyle="true"` or wraps its content in a top-level `mstyle
displaystyle="true"`), and `benchmarks/published/conformance.mjs` adds the
profile rows beside the default ones. The receipt also carries a
below-99 % construct breakdown (rs#317): for every variant, the compared
documents that use each MathML element of their corpus source (and the same
tally by the document's leading construct), how many of those fall below
99 % and 95 % ink agreement and the below-99 % share, in `breakdown` of the
JSON and a ranked Markdown section.

Refusal lists (rs#264): `logifos-corpus --reference` now lists every refused
document under `refusals` in the report (format version 2) — corpus, font,
path, input kind, refusing stage, code and, where the refusal names one,
`detail`: the missing character (`U+XXXX 'c'`), the converter's message
(bounded to 1,024 UTF-16 units as on the wire), the wire's pointer — one
row per corpus per grading font; passes are counted, not listed.
`scripts/refusal-list.py` publishes the same list as `docs/REFUSALS.json`
and rewrites the per-corpus table in `docs/REFUSALS.md`.

Typed Rust API (rs#252): `logifos::api` wraps the same request envelope for
Rust callers — `negotiate`, `parse` (`Format`), `render` (`Output`),
`render_mathml`, `render_latex` and `batch` (`BatchItem`) answer typed
`Capabilities`, `ParsedFormula`, `SvgResult` and `BatchResult` values or an
`ApiError` that carries the engine's typed `Failure` (`ErrorCode`, `Stage`,
message, path) or a reply that did not match the wire contract.
`ContractIdentity::formula()` names the pinned contract. The raw
`request_json`/`request_bytes` boundary is unchanged and remains the single
wire implementation.

Render receipts (rs#267): every `render` result carries `receipt` beside
`svg` — `svg_sha256` (the SHA-256 of the SVG document's UTF-8 bytes),
`engine_version` (the new `logifos::ENGINE_VERSION` constant), `fonts` (the
faces the layout drew on in `fallback_order`: the request's `id`, the
`sha256` it proved and the `face_index`) and `formula_contract` (the pinned
identity) — so a consumer can verify which engine, fonts and contract
produced a document; equal inputs give equal receipts. The typed
`logifos::api` exposes it as `SvgResult::receipt` (`Receipt`,
`ReceiptFont`). `contracts/response.schema.json` (`svgResult.receipt` with
the `renderReceipt` and `receiptFont` definitions), `check.py` (which pins
the receipt's contract identity as it does the parse's, for single and
batch results) and its authored cases, `docs/CONTRACT.md` and the WASM
transport test follow. The contract files are hashed into the WASM receipt,
so the artifact receipt digest changes.

Contract documents (rs#246): `contracts/response.schema.json`,
`contracts/request.schema.json`, `contracts/pins.json`, `contracts/check.py`
and `docs/CONTRACT.md` now describe the wire the engine implements — the
capabilities, parse, svg and batch result shapes; the emitted error-code and
`decode`/`contract` stage enums; the 32 JSON depth, 65,536 source byte and
1,024 batch item ceilings; and the `FORMULA_CONTRACT` identity `logifos-model`
pins (no syntax contract: `syntax_contract` is null and `transform` refuses
`UNPINNED_CONTRACT`). `MIGRATION.md`'s target-difference section is replaced.
The contracts files are hashed into the WASM receipt, so the receipt digest
changes.

Plain accessible name under SSML alt text (rs#280): with
`design.alt_text: "speech-ssml"` the `<desc>` keeps the SSML document (the
explorer's `<mark>` names) and the root's `aria-label` carries the plain
narration of the same reading, so assistive technology announces words
instead of markup. `SvgOptions` gains `aria_label` beside `desc` (the label
falls back to `desc`); every other alt text is byte-identical to before.

SSML alternative text (rs#265): `design.alt_text` accepts `speech-ssml` —
the same narration `speech` emits, rendered as Speech Synthesis Markup
Language: the words inside `<speak
xmlns="http://www.w3.org/2001/10/synthesis" version="1.1" xml:lang="en">`,
a `<break time="200ms"/>` after every relation and binary-operator word
(equals, is less than, implies, plus, times, divided by …), and a `<mark
name="…"/>` at every node's first word named by the node's path (`n` for
the root, `n/0/1` for a child's child; an exponent read as "squared" keeps
its mark) — the ids the SVG explorer's node groups will use. The narrator
now builds one annotated reading (`logifos_model::speech`: `narrate` and
`ssml`), so the plain text is unchanged; rate and pitch stay caller-side
(no `<prosody>`), the text is byte-deterministic, and a formula with no
audible content refuses `UNSUPPORTED_ALT_TEXT`. The request schema,
`check.py` and its cases, `docs/CONFIG.adoc`, `MIGRATION.md` and the design
tests follow.

The `logifos` crate drops its dead C-ABI leftovers (rs#248): the uncompiled
`src/ffi.rs`, its `include/logifos.h` and `examples/render.c` are removed —
the real C ABI is `logifos-ffi` — and the crate builds `rlib` only instead of
an export-less `cdylib`.

Visual conformance receipts (rs#263): `benchmarks/published/conformance.mjs`
publishes the pixel-agreement receipt of logifos's SVG against MathJax 4's
over the fetched MathML corpora, per grading font: both engines' canon
artifacts paired with the manifests' input hashes checked, rasterized at
72 px/em with the pinned `@resvg/resvg-js`, aligned at the viewBox origin,
ink = alpha > 8, a pixel of one mask without ink in the other's 1 px
dilation is a disagreement; agreement = 1 − disagreeing / union ink; bands
≥ 99 %, ≥ 95 %, below; multi-line MathJax documents (one `<svg>` per line)
and rasters over 64 Mpx are counted, not compared; refusals stay in the
denominator. MathJax is rendered twice — its own fonts (`mathjax-newcm`)
and the STIX Two Math font package (`render-canon-mathjax.mjs --font
mathjax-stix2`, installed by `fetch-canon-mathjax.sh`), the same outlines as
the `stix-two-math` grading face. The 2026-12-26 receipt
(`benchmarks/published/results/2026-12-26-conformance.{json,md}`,
`docs/CONFORMANCE.md`): 13,850 documents compared on the own-font rows (13
at ≥ 95 %), 7,162 on the STIX Two rows (1,145 at ≥ 99 %, 85 more at ≥ 95 %).
`render-canon-mathjax.mjs` and `logifos-corpus --canon` now leave their
artifact directories exactly the current run's outcomes: stale artifacts
are pruned and a case's opposite sidecar removed.

Refusal coverage (rs#237): `docs/REFUSALS.md` maps the remaining 1,317 typed
refusals to their owners and paths — the 697 `MISSING_GLYPH` refusals belong
to the supplied font set (the engine refuses by naming the character; a
fallback set or a more complete face closes them) and the 620 conversion
refusals belong to plurimath's facade (its tracker: plurimath-rs#70 and #65).
The glyph audit (`coverage_audit`) now re-drives every named refusal through
a provider holding both grading faces: 151 of 673 render with the other face
supplied beside the refused-from face, 522 still refuse across 150 distinct
characters (Arabic letterforms and digits, Mathematical Arabic alphanumerics,
the stretchy accent pieces U+FE37/U+FE38 and a few CJK symbols); the audit
skips the wire-model `katex-wire` corpus it cannot extract.

Go and .NET bindings (rs#269): `bindings/go` (module
`github.com/logifos/logifos-rs/bindings/go`, Go 1.21+) and `bindings/dotnet`
(`Logifos.sln`, `net8.0`) bind the engine through the C ABI (`logifos-ffi`) —
loaded at run time by path (`dlopen`, `NativeLibrary`) or
`LOGIFOS_LIBRARY_PATH`, with ABI/schema/feature checks on load, the versioned
JSON facade (`Exchange`, `Negotiate`, `Parse`, `ParseLatex`, `Render`,
`RenderMathML`, `RenderLatex`, `Batch`), typed refusals (`Refusal` /
`RefusalException` with code, path, stage), font resources built from bytes
with `WithFonts` (SHA-256, base64, default `fallback_order`) and batch
outcomes in request order. Every render result carries the receipt (rs#267)
beside the `svg` as `SvgResult.Receipt` (`svg_sha256`, `engine_version`, the
faces drawn on, the `formula_contract`). `docs/BINDINGS.md` documents both;
`.github/workflows/bindings.yml` builds `logifos-ffi --release`, fetches the
pinned grading face and runs both suites on Linux and macOS.

Accessibility (rs#236): alternative text makes the emitted `<svg>` an
accessible image — the root carries `role="img"` and `aria-label` with the
same text as the `<desc>` element (absent `alt_text` emits neither, so the
default emission is unchanged). `design.alt_text` accepts `speech`: a
narration derived from the typed Formula model (`logifos_model::speech`),
reading operators as words (`plus`, `equals`, `is less than`), fractions as
"numerator over denominator", roots ("the square root of ...", "the root of
... with index 3"), scripts ("x squared", "x cubed", "x to the power of n",
"a sub n", subscript-and-superscript pairs), limits ("... with n below"),
tables ("a matrix with 2 rows and 2 columns: row 1: ..."), stacks, string
literals ("quote ... quote") and enclosures ("boxed ..."), with invisible
operators silent and phantoms and spaces unspoken; a reading with no audible
content refuses `UNSUPPORTED_ALT_TEXT`. The contract schema, checker and
`docs/CONFIG.adoc`/`MIGRATION.md` follow.

SVG explorer node groups (rs#266): `options.design.explorer: true` turns the
glyph layer into `<g data-logifos-node="...">` groups per Formula node path
— the root `n`, a child its parent's path and index (the speech marks'
scheme) — nesting by path prefix so a subtree's glyphs are one element to
address; a stretched surd, stretched fence or the bevelled solidus belongs to
the construct's own node. With the flag absent or `false` the emission is
byte-identical to before. The contract schema, checker and
`docs/CONTRACT.md`/`docs/CONFIG.adoc` follow.

The `batch` op (rs#235) runs many `parse`/`render` items in one request under
one shared options block: the font resources are decoded and hash-verified
once and the resolved faces are kept for every render item, each item
answers `{"ok":true,"result":...}` (the op's result shape unchanged) or
`{"ok":false,"error":{...}}` (the typed refusal the single-op request would
return for the same fields), and one refused item never stops the rest. The
stateless single-request path is unchanged. `negotiate` lists `batch` in
`implemented_operations` and advertises the new `batch_items` limit (1,024);
the response ceiling rises from 1 MiB to 8 MiB to match the request ceiling
and the shipped envelope schema, so a page-sized batch fits in one response.
The `throughput` example adds a batch leg: over a 1-in-20 sample of the reference
MathML corpora (442 documents, 411 boundary-rendered; chunks of at most 64
items with one font set per chunk; loaded host, load average ~82) it measures
4.95 ms per document (parse 0.37 ms, render 4.58 ms) against 132.8 ms per
document for the single-request parse and render legs of the same run —
26.8x lower, with the loaded host inflating both columns about tenfold
against the 2026-12-20 receipt's 13.1-18.8 ms. The contract schema and
checker, `MIGRATION.md` and `docs/CONTRACT.md` follow.

CLI: SSML alt text, explorer groups and verify (rs#279): `--alt-text
speech-ssml` (rs#265) and `--explorer` (rs#266) join the render and batch
flags, and `logifos verify <document.svg> <receipt.json>` recomputes the
SHA-256 of the SVG's bytes against the receipt's `svg_sha256`, checks the
receipt's shape (`svg_sha256`, `engine_version`, `fonts`, `formula_contract`
and nothing else) and prints the identity the receipt records — no font, no
engine execution. Exit status 0 on a match, 4 on a mismatch (both digests on
standard error), 1 on a malformed receipt or a usage or I/O error. `docs/CLI.md`
and the `CLI Smoke` job follow.

The `logifos` command line (rs#268): a workspace-only crate
`crates/logifos-cli` (`[[bin]] logifos`, `publish = false`) over
`logifos::api`: `logifos render <input> [-o out.svg] --font face.ttf...
[--latex] [--display inline|block] [--alt-text none|mathml|latex|speech]
[--font-size-px] [--color] [--receipt [<file.json>]]` and `logifos batch
<dir> -o <outdir> [--receipt]` (every regular file in file-name order to
`<outdir>/<stem>.svg`; one refused file never stops the rest). `--receipt`
writes the render receipt (rs#267) as JSON: to the named file, or beside the
SVG as `<output>.receipt.json` (batch: `<stem>.receipt.json` beside each).
Refusals print the typed `CODE at /path (stage):
message` on standard error; exit status 0 rendered, 3 refused, 1 usage or
I/O. `docs/CLI.md` documents the flags and statuses; CI's `CLI Smoke` job
renders with its receipt, refuses and batches against the pinned grading face.

The `parse` op accepts LaTeX beside MathML: `format: "latex"` converts the
source through plurimath's facade (`plurimath_facade::parse(source, "latex")`)
into the same Formula wire model and `formula_contract` the MathML parse
returns. Any other format still refuses `INVALID_REQUEST` at `/format`, a
source the conversion refuses is `INVALID_SOURCE` at `/source` (its message
bounded to 1024 UTF-16 units — plurimath's LaTeX refusal lists every
expected token), and `transform` keeps its `mathml` gate. The WASM
linear-memory ceiling rises
from 64 MiB to 256 MiB so the LaTeX conversion's grammar load fits in the
browser artifact (the decoder's value budget is unchanged), and the
transport tests exercise the LaTeX parse. The contract schema, the contract
checker's cases and `docs/CONTRACT.md`/`MIGRATION.md` follow (rs#234).

The facade crate is renamed to the bare name `logifos`: `logifos-facade`
becomes `logifos`, the single entry every runtime reaches. The crates
`logifos`, `logifos-model`, `logifos-layout`, `logifos-svg` and
`logifos-json` lose `publish = false` and carry crates.io metadata
(descriptions, path dependency versions at 0.1.1); `logifos`'s
`plurimath-facade` dependency pins `version = "=0.1.1"` beside its git rev
(the crates.io 0.1.1 release names the same revision), so the published
manifest depends on the registry crate. `.github/workflows/release.yml`
(ported from parsanol-rs, with `release-plz.toml`) publishes through
crates.io trusted publishing (`id-token: write`, no registry token).
`logifos-layout`'s fontisan dependency carries the registry
`version = "=0.1.0"` beside its git pin at the 0.1.0 release commit
(fontisan is on crates.io; fontist/fontisan-rs#25), so the published
manifest depends on the registry crate. The five crates are published on
crates.io at 0.1.1 (`cargo add logifos`; 2026-12-22) and each carries a
crates.io Trusted Publishing configuration (repository `logifos/logifos-rs`,
workflow `release.yml`), so pushes to main release through release-plz. CI's
publish check dry-runs `logifos-json`.

The head-to-head timing harness adds a logifos column to the LaTeX corpus
and a 2026-12-20 receipt (`benchmarks/published/results/2026-12-20-render.md`).
The `throughput` example takes `format: "latex"` cases (the plurimath LaTeX
conversion followed by the native stages, the path the LaTeX corpus grades)
and the driver runs them beside KaTeX: logifos converts and renders 125 of
128 strings, mean 124 ms against KaTeX's 133 µs. The conversion is the
cost: `x + 1` renders through the native stages in 64 µs but converts in
75 ms — latexmath-rs 0.1.1's `Parser::parse_legacy_with_decimal` builds a
fresh `Parser` inside its big-stack worker on every parse, re-reading the
7.7 MB grammar artifact (`artifacts/latex.json`) and verifying its checksum
each time instead of reusing the loaded grammar. The MathML receipt is
re-measured at the current engine: the shared sets grow (4,647 → 6,977
documents; logifos refuses 3,044 → 582) and the native stages refuse none
after the boundary rendered them (from 111); on the loaded shared host
(load 40 to 120) logifos's median is 0.82 of MathJax's on mathjax-test and
1.09 to 1.17 on the other corpora. `docs/BENCHMARKS.md` carries the new
tables.

The wire encode emits the shapes plurimath's writer reads for its last
refused constructs: a MultiScripts script list's empty slot crosses as its
`Math::Function::None` marker (the conversion's `<none/>` spelling, not a
null entry), the prescripts ride arrays and the base always rides its
PowerBase wrapper; a Linebreak always carries its attributes map as an
object, and an empty payload crosses as the conversion's empty Symbol
token. The `path_consistency` census `unwritten` count moves 280 → 8: the
null-slot (147), bare-prescript (65), bare-base (51) and Linebreak (9)
writer refusals are gone; the remaining 8 are plurimath's writer on empty
tables and empty rows (`Table#column_lines` / `remove_hline`).

The wire encode composes an accent flag with the displaystyle and variant
carriers instead of refusing: the accent still rides the under/over
construct's options hash, and the displaystyle row (and a font variant)
nest around it — the stack the decode flattens back into one Styled. The
six documents whose accent-bearing under/over carried a displaystyle encode
again, so `alt_text` writes them; the `path_consistency` example lists the
encode-refused documents individually and its `unwritten` count moves 286 →
280 (encode refused 6 → 0, plurimath's writer refused 280).

The conversion boundary moves to plurimath-rs 0.1.1 (revision
`1b814417eca56434b3b47762617217d9a6b80475`): the release relaxes the exact
serde stack pins to compatible ranges, so the workspace's serde_json moves
1.0.140 → 1.0.157 (clearing RUSTSEC-2026-0649, -0650 and -0659 on the
Security Audit) and serde 1.0.219 → 1.0.230. The LaTeX conversion covers
126 of the 128 KaTeX sources (from 29), and the wire decode closes over
the new converted vocabulary: the bare `\over` fraction
(`Math::Function::Over`), `\boxed` and `\cancel` (the menclose box and
updiagonalstrike notations), `\substack` (a table), the LaTeXed table
environments (`Table::Cases`, `Table::Bmatrix`, `Table::Split`,
`Table::Vmatrix`; the cases pseudo-delimiter `:}` stays off the fence
row) and the `\binom` table shape (parameter rows with the fences in
parameter_two/three), the size commands `Large` (1.44em) and
`footnotesize` (0.8em), the KaTeX wrappers (`mathchoice`, `raisebox`,
`htmlId`, `htmlStyle`, `hbox`) crossing unchanged, `widecheck` as the
check accent, the `mathnormal`/`mathsfit` font commands, and the colour
name spelled as a `Text` value field. The katex-wire export is re-derived
at the same revision (126 converted, 2 conversion refusals; sources.json
pins the new revision). The reference scoreboard moves pass 16,550 →
16,837 with refusal 1,604 → 1,317 and failure 0: the KaTeX corpus renders
115 (Cambria Math) and 125 (STIX Two Math) of 128 (from 28 each), and the
MathML corpora are unchanged.

The wire encode composes its dedicated presentation carriers where it
previously refused or fell back to the hint-carrier extension class: a
styled node carrying a font variant together with a displaystyle or a
color nests as plurimath's own wrappers (the FontStyle class over the
displaystyle row over the Color), a token's authored rspace crosses as the
symbol node's options map (`mo@rspace`), and the decode flattens each stack
back into one Styled (the inner wrapper wins). The alternative-text writers
(`alt_text`) keep such formulas in plurimath's vocabulary — a variant over
a displaystyle, a variant over a color and an rspace token now write
through plurimath's writer instead of refusing `UNSUPPORTED_ALT_TEXT`. The
`path_consistency` example counts the documents it cannot encode or write
back instead of panicking, with a per-cause and hint-key breakdown. It
records: both paths render 8,237 documents with 0 differing, facade only 2
(invalid UTF-8), native only 16 (all `RESOURCE_LIMIT`), unwritten 286
(encode refused 6, plurimath's writer refused 280, hint carrier 0).

The MathML Core 3.2.1 identifier defaults render (rs#217, rs#221): a
single-character identifier token takes the italic variant — the plane-1
Mathematical Alphanumeric character the variant map names — whenever no
explicit or inherited mathvariant is set, so a bare `<mi>x</mi>` and a bare
single Greek letter (which plurimath encodes as a symbol class) render
italic, while multi-character identifiers (`sin`, `log`), a single-character
`mtext`, `mn` digits and string literals stay upright. An explicit
`mathvariant` on the token or inherited from an enclosing `mstyle` is
honoured through scripts, fractions and table cells: `mathvariant="normal"`
keeps the BMP character for π, ∀, ∃, e and i, and the variant map now
reaches the operator-encoded symbol classes (Greek) as well as Symbols; an
explicit attribute on the token wins over the inherited variant, which the
flattened `Styled` hint merge now expresses (the inner wrapper's hint
wins). A single-character `mtext` token decodes with an explicit normal
variant through the model's shared Symbol kind. Fixtures cover italic and
normal identifiers inside `msub`, `msup`, `msubsup`, `munder`, `mover`,
`munderover`, `mfrac` and table cells, `mstyle` inheritance, operator text
left alone, the bare single-character default and its Greek italic form.
The reference scoreboard moves pass 16,546 → 16,550 with refusal 1,608 →
1,604 and failure 0: four bare uppercase-Greek identifiers now resolve to
the plane-1 italic glyph the grading faces carry. The glyph audit checks
the ISO 80000-2 symbol set; the contract checker stands at 91 cases.

The ISO 80000 profile's token spacing renders (rs#218, rs#219): a Unicode
space character in token text (U+2009 THIN SPACE, U+200A HAIR SPACE,
U+00A0 NO-BREAK SPACE) advances the layout as a blank — 3, 1.5 and 4
eighteenths of an em — instead of reaching the glyph gate, so the profile's
function-argument `<mo lspace="0" rspace="0">&#x2009;</mo>` and a number's
`<mn>1 234</mn>` digit grouping render on a face without the glyph. A new
`spacing.profile: "iso-80000"` design option (ISO 80000-1 7.1.3/7.2.1)
makes the operator dictionary's binary (medium, 4-unit) and
default/relational (5-unit, e.g. `=`) classes thin, 3/18 em, leaving the
unary prefix class attached, authored `lspace`/`rspace` in charge, and an
explicit class width or the scale still overriding the preset. The
contract checker stands at 91 cases; docs/CONFIG.adoc documents the
profile.

U+2A0D FINITE PART INTEGRAL takes the operator dictionary's prefix
large-operator class H and its 3/18 em symmetric spacing like the other
integral signs (rs#220): the wire decodes the generic symbol spelling of a
dictionary large operator as an operator token, the operator tests pin the
classification beside U+222B and U+2A0F, and the glyph audit checks the ISO
80000-2 symbol set (U+2A0D, the integral signs and the double-struck
number sets) against every grading face.

The wire decodes plurimath's converted source text into what it displays
(rs#214 follow-up): `Symbol`, `Number` and `Text` values carry
`unicode[:name]` markers and numeric or named HTML character references,
resolved through the inverse of plurimath's text template tables
(`scripts/generate-text-tables.py` generates `logifos-model`'s text
tables). MathML Core's token whitespace processing — variation selectors
drop, whitespace runs collapse to one space, boundary whitespace drops —
and the invisible format controls (the four invisible operators, bidi
marks and controls, the word joiner, zero-width joiners, the soft hyphen,
the BOM) paint nothing at display while the model keeps a token's source
bytes; an operator token — a `Fenced` or `Left`/`Right` delimiter and a
table fence included — folds its whitespace before the operator gate. The
wire's style wrappers flatten into one `Styled` hint set (the outer hint
wins), and `valid_for` accepts a variant, color, size or script level
over any content. The layout completes the MathML-3 menclose notation set
— `longdiv` (a top line and a left half ellipse), `madruwb` (the bottom
and right sides), `radical` (the msqrt layout) and
`updiagonalarrow`/`northeastarrow` (the rising strike with its head, a
new `AntiDiagonalArrow` box) — clamps the rounded-corner radii to the
enclosure, and ignores an unknown notation spelling as MathML 3 allows. A
mathcolor now paints the fraction bar and the radical vinculum (a new
`BoxKind::ColoredRule`) instead of refusing, mpadded extents clamp at
zero, and an empty `mroot` lays out (the surd wrapper's baseline clamps
inside its stack and a negative index shift clamps at the top). The
reference scoreboard moves pass 16,573 → 16,546 with refusal 1,581 →
1,608 and failure 0: `MISSING_GLYPH` rose 173 → 682 on the text now
honestly displayed (grading-face gaps — Arabic, the Greek theta symbol,
mathematical alphanumerics — that previously passed by painting literal
`unicode[:…]`/`&#x…;` source text), while `INVALID_REQUEST` fell 230 → 0,
`INVALID_GEOMETRY` 62 → 0, `NOT_IMPLEMENTED` 142 → 0 and `RESOURCE_LIMIT`
48 → 0.

The engine stops handling math syntax (rs#211): the two syntax crates
(`logifos-syntax-mathml` and `logifos-syntax-latex`, their parsers,
transformers and writers) are deleted, and the conversion is plurimath's.
The facade's `parse` op delegates to `plurimath-facade`'s mathml parser
and the alternative-text writers to plurimath's writer (mathml/latex);
the corpus pipeline's mathml and latex stages convert through the same
boundary. The workspace pins `serde`/`serde_json` down to the versions
`plurimath-facade` exact-pins (1.0.219 / 1.0.140), breaking the
dependency resolution web on our side. The corpus's parser-dependent
outcomes (categories, snapshots, the scoreboard) are re-derived against
plurimath's parser. The corpus pipeline keeps only the engine's stages
(parse → transform → layout → emit): the write → roundtrip law belonged
to the deleted syntax crates, and plurimath's writer fidelity is not a
logifos contract.

The wire decode covers plurimath's converted model (rs#214): `logifos-model`
now decodes the conversion vocabulary the deleted syntax crates used to
shape around — `Math::Function::Fenced` (authored delimiters and
separators), the accent classes (`Hat`, `Bar`, `Tilde`, `Ddot`, `Dot`,
`Vec`, `Ubrace`, `Obrace`, `Ul`) over their accent operators, the
`Underset`/`Overset` options (empty maps, `accentunder`/`accentover`),
null parameter slots (`<none/>` as an empty row), `Frac` `linethickness`
(zero selects `FractionNoBar`, which the wire now also encodes), `Linebreak`
`linebreak` attributes and empty attribute maps, `Symbol` null values,
`lspace`/`rspace` options and zero-pixel spacing, `Table` authored fences
and labelled rows, `Multiscript`'s parallel lists and empty element,
`Root`'s field order (the index in `parameter_one`, the radicand in
`parameter_two`, as plurimath converts it), the unary function classes
(`Arcsin` … `Limsup`), `Mod`, `Prod`/`Oint`/`Nary`, partial `Sum`/`Int`
limits, `Menclose`'s default notation, `Semantics`'s null content, `Ms`
null text, `Msgroup` and `Msline` outside a stack,
`Intent`/`Math::Formula::Mrow`, and the mstack `Stackrel` row array.
A second pass covers the CSS basic colour names (case-insensitive),
absolute CSS units (`pc`/`in`/`cm`/`mm`/`q`), bare table row and cell
nodes, standalone `Td`/`Tr`/`Mglyph`, operator-valued and empty fences,
per-boundary table rule lists (`TableStyle.row_lines`/`column_lines`
cycle the authored spellings), mpadded pseudo-unit lengths
(`LengthUnit::Width`/`Height`/`Depth`, resolved against the content box),
the LaTeX conversion vocabulary (generic `FontStyle` commands and sizes,
`Lim`/`Inf`/`Limits`, `Table::Align`), absolute-unit `linethickness`
spellings and ignored invalid `linethickness`/spacing attributes. The
reference scoreboard moves pass 12,027 → 16,573 with refusal 6,127 →
1,581 and failure 0; both censuses now report zero wire refusals: the
reference corpora decode 8,544 of 8,544 converted models whole (403
conversion refusals are plurimath's), and katex-wire 70 of 70 (58
conversion refusals).

The design's center-on-axis placement no longer refuses rows whose
centring shift exceeds their descent (rs#210, caught by the audit
round's real-font end-to-end render): with `structures.bracket.
center_on_axis` set, any row whose ink sits high above the baseline (a
plain variable, a fence's content) moved its centre onto the math axis
by wrapping the row in a box that kept its height and grew below - and
a row whose ink bottom rises above the baseline through that shift
computed a negative depth and refused `INVALID_GEOMETRY`. The recorded
band now hugs the displaced ink: the extent above the baseline follows
the shift and the extent below clamps at the baseline when the content
no longer crosses it. A layout regression test pins the band on a
descent-tight fixture; the full design surface renders end-to-end
against a real face.

The design surface gains the growable-operator default (rs#208), caught by
the program's double audit: `options.design.structures.big_operator.grow`
names whether a display large operator stretches - `false` keeps it at its
natural (first-variant) size instead of Core's display-style minimum; the
authored `stretchy`/`maxsize` hints attach to the fence re-lay, so this
path carries none, and the design default stands alone. The configuration
reference is rewritten for the shipped surface: every family's block is
documented as shipped (the "planned families" framing is gone), the
contract checker stands at 88 cases, and layout plus wire tests pin the
growth geometry and the refusal.

The design surface gains the stack and group carriers (rs#197), the last
itemized family of the parity program:
`options.design.structures.stack.tight_layout` drops the minimum limit
gaps so a stack's labels hug the base's ink (the construct measurably
shrinks); `options.design.structures.group.nudge_x_em`/`nudge_y_em`
offset the whole render from its origin inside a box that keeps the
baseline distance, the glyphs following. The group `adjustment_scale` is
reserved: an advance-only scale needs a model-level carrier decision, and
the field refuses typed with `NOT_IMPLEMENTED` rather than being silently
ignored. Closed keys, typed paths, 86 contract cases green; two layout
tests pin the tightened construct and the exact nudge, plus a wire test.
Absent block: byte-identical renders - the whole layout suite passes
unchanged.

The design surface gains the matrix family (rs#196):
`options.design.structures.matrix` names the table-layout defaults the
reference product exposes in its insert-matrix dialog -
`equal_row_heights`/`equal_column_widths` normalize every row to the
tallest and every column to the widest, `gap_outside_rows`/
`gap_outside_columns` add half the first gap around the table so cells
border consistently, `cell_alignment` replaces the Center default where
neither the cell nor the table states one, and `row_gap_em`/
`column_gap_em` apply where the table's own spacing is absent (the
table's authored spacing always wins). Closed keys, typed paths, 82
contract cases green; a layout test pins the normalization on a 2x2 with
structurally unequal cells (the synthetic font gives every glyph equal
metrics, so the fixture differs by shape, not by glyph) and the outer-gap
padding, plus a wire test. Absent block: byte-identical renders - the
whole layout suite passes unchanged.

The design surface gains the bracket family (rs#195):
`options.design.structures.bracket` names the fence behaviors the
reference product cycles per structure. `extent: symmetric` stretches a
fence equally above and below the baseline (twice the row's larger ink
half) instead of spanning the row's ink extents - Core's default stays
absent-equals-identity. `center_on_axis: true` moves the assembled row's
ink centre onto the math axis by displacing the content inside its own
baseline (the wrap keeps the baseline distance and changes only the
content's offset, with the glyphs following). Closed keys, typed paths
for a bad extent spelling or a non-boolean flag, 78 contract cases
green, and a layout test pinning both geometries (the centre riding the
axis to a millionth). Absent block: byte-identical renders.

The design surface gains the LaTeX alternative text (rs#198):
`alt_text: latex` writes the formula's canonical LaTeX spelling into the
SVG `<desc>`, beside the shipped `mathml` spelling - the reference
product stores TeX or MathML as the equation's alternative text, and the
channel now carries both. The no-silent-drop contract holds: a formula
the LaTeX writer refuses fails the render as `UNSUPPORTED_ALT_TEXT`.
The facade gains the `logifos-syntax-latex` dependency (workspace-
internal). 75 contract cases green (the unknown-syntax case now refuses
`tex`), and a wire test pins the desc content and the refusal.

The design surface gains the typography family (rs#191): the friendly
alias layer over the face's metrics and the script-size percentages on
the wire. `typography.axis_height_em` aliases
`math_constants.axis_height` - rendering identically, and naming both
refuses as a conflict, never an override; `typography.capital_height_em`
and `typography.italic_slant_deg` are reserved (no layout semantics yet)
and refuse typed with `NOT_IMPLEMENTED` rather than being silently
ignored. `script_scale_percent` and `script_script_scale_percent`
(integer, 1..=100) expose the MATH percentage constants the layout
already consumed internally. 74 contract cases green; a wire test pins
the alias's identity, the conflict, the reservation and the percents.

The design surface gains the per-class spacing grid (rs#192):
`options.design.spacing` names `thin_mu`/`medium_mu`/`thick_mu` (within
±18 mu) to replace the operator dictionary's unit counts per class - the
3-unit classes are the thin space, 4 the medium, 5 the thick; asymmetric
categories substitute their nonzero side, fences keep their zero, an
authored space receives nothing, and the scale still multiplies the
substituted result (the composition is exact: (12+12)*2 - (4+4)*1 = 40 mu
on the pinned fixture). The dictionary settings now travel as one
`Spacing` carrier read once per row. Closed keys, typed paths, 68
contract cases green, a layout test pinning the substitution, the
composition and the class isolation. Absent fields: byte-identical
renders.

The design surface gains the scripts family (rs#194):
`options.design.structures.scripts` names the paired-scripts behavior -
`italic_kerning: false` removes the base's italic correction from the
superscript's placement (Core lays a plain subscript without the tuck, so
that path has nothing to disable), and `align_outward: true` matches the
pair's outer edges - the right edge of postscripts, the left edge of
prescripts - instead of the default left-anchored subscript with the
superscript riding the correction. The pair cursor was rewritten in its
general form (a start for each script and the trailing space), which
preserves the default geometry byte for byte (all 53 rows tests pass
unchanged); the reference product's script properties carry the same two
toggles. Closed keys, typed paths for non-boolean values, 65 contract
cases green, three layout tests and a wire test pin the geometry. Absent
block: byte-identical renders.

The design surface gains the fraction family (rs#193):
`options.design.structures.fraction` names the plain fraction's defaults -
`bar: false` lays `Formula::Fraction` without its rule (the barless shape
`FractionNoBar` stays unconditional, its statement being its own), and
`numerator_alignment`/`denominator_alignment` (`left`/`center`/`right`)
apply where the formula carries no alignment statement of its own, moving
the narrower child inside the wider sibling's width. The facade validates
the block with closed keys and typed paths for a non-boolean bar or an
unknown alignment spelling, the contract schema and checker carry it
(62 cases green), and two layout tests plus a wire test pin the geometry
and the refusals. Absent block: byte-identical renders.

The design surface gains its first structure-behavior toggle (rs#188):
`options.design.structures.big_operator.inline_limits` names the movable
big operators' limit placement - `true` lays the limits of a sum, product
or integral beside it in display style too, `false` keeps them centred
under even in inline style, and an absent entry keeps Core's rule
(display under, inline beside per the dictionary's `movablelimits`). The
placement replaces only the dictionary default: an operator carrying an
authored `movablelimits` statement keeps its own word, and the decision
sits at the one place the Under/Over/UnderOver arms already consult.
The facade validates the block with closed keys and a typed path for a
non-boolean value, the contract schema and checker carry it, and three
more contract cases pin the vocabulary (59 green). Deeper structure
families (italic-kerning toggles, bracket extents, matrix gap paddings)
follow on the same surface.

The render boundary gains a design surface (rs#188): a new `design`
block in the request's `options` names MATH constants to replace and
scales the operator dictionary's inter-symbol spacing, alongside the
emission's canvas and alternative text - a declarative superset of the
reference surface Radical Pie exposes through its Windows-only design
dialogs, made headless and per-request. `math_constants` names any of
the 51 OpenType MATH MathValueRecords by its snake_case name with a
value in em; `spacing.scale` multiplies the operator dictionary's em
spacing; `canvas.padding_px` pads the viewport symmetrically,
`canvas.background` paints behind it, and `alt_text: mathml` writes
the formula's MathML spelling into the SVG `<desc>` (never silently
dropped: a formula the writer refuses fails the render as
`UNSUPPORTED_ALT_TEXT`). An absent block leaves the face's own values,
so nothing renders differently by default; every unknown name, bad
value and unknown key refuses typed with its JSON path, and the same
request renders identical bytes. The layout consults the design at the
one spacing choke point (`math_constant_px`) and at the script-size
percents, the facade validates the block for every operation, the
contract schema and its checker carry the block with its own cases,
and the SVG emitter's vocabulary gains the background rect and the
`<desc>` element. Deeper structure-behavior knobs (italic-kerning
toggles, inline limits, matrix gap paddings, per-class spacing grids)
are follow-up families on the same surface.

The LaTeX syntax crate lands (rs#94, gate 4): `logifos-syntax-latex` -
a math-mode parser into its own token tree, a transformer into the
engine's Formula tree, and the canonical writer back, mirroring the
MathML crate's surface (`parse`, `transform`, `write`, typed refusals).
Every construct targets the tree the native MathML path builds for the
same shape - single letters are italic identifiers, digit runs upright
numbers, operator characters the canonical spellings - and the crate's
law is the round trip: `parse` -> `transform` -> `write` ->
`transform` is identity on the Formula for everything the writer emits,
verified over the whole KaTeX screenshotter corpus. The corpus's
`latex` input kind now grades through the crate (it refused as
`latex_not_yet_supported` before): the engine's own parser renders 25 of
the 128 KaTeX sources end to end, 103 refuse typed - 89 transform-time
`unsupported_syntax` for commands the crate does not speak yet, 8 parse
malformations, 5 writer refusals for constructs LaTeX cannot re-express
here, one `MISSING_GLYPH` - and the scoreboard moves accordingly: pass
13,807 -> 13,857, refusal 4,146 -> 4,297, failure 0 - the contract line,
unchanged. The plurimath conversion boundary keeps serving the sources
this crate does not cover yet; widening the command vocabulary is
follow-up work on the same crate. The facade's `parse` still speaks
MathML only: exposing LaTeX over the wire is a contract change, kept
out of this gate.

The crate's command vocabulary widens: the transform now speaks the
spacing commands (the thin/med/thick spaces, the quads, the
`\kern`/`\mkern`/`\hspace` dimensions), the mod family, the size and
script-style switches, the variant switches, `\verb`, the x-arrows,
the cancel family, `\raisebox`, `\colorbox`, `\mathstrut`,
`\colon`, `\underrightarrow`, the named functions and the KaTeX/TeX/
LaTeX marks, and the writer spells every one of them back. A nested
sequence now writes inside a group so the reparse keeps the same tree
shape: a `\binom`'s boundary survives the round trip. 34 of the 128
KaTeX sources transform, write and round-trip (from 25) - 33 render
end to end with the first grading font, 32 with the second (its one
`MISSING_GLYPH`) - the whole-corpus mismatch count is 0, and the
scoreboard moves: pass 13,857 -> 13,872, refusal 4,297 -> 4,282,
failure 0 - the contract line, unchanged. The remaining 95 refusals
are the environments and macros the crate does not speak yet: 66
transform-time `unsupported_syntax`, 16 writer refusals, 12 parse
malformations, the one `MISSING_GLYPH`.

The vocabulary widens again: `\rule` (a black space, raisable through
`\raisebox`), the x-arrow family beyond the three originals
(`\xRightarrow`, `\xhookrightarrow`, `\xrightleftarrows` and kin,
the below-script in its bracket), the limit switches
(`\lim\limits`, `\nolimits`, `\mathop`), `\pmb` and `\mathsfit`
in the variant family, KaTeX's named-color macros (`\blue`, `\red`
and the rest of the CSS-named set), the bracket accents
(`\overbracket`, `\underbracket`, `\undergroup`,
`\underlinesegment`, `\underleftarrow`, `\underleftrightarrow`,
`\utilde`, `\Overrightarrow`), the missing symbols (`\int`,
`\vdots`, `\degree`, `\pounds`, `\maltese`, `\phase`, the harpoon
and two-head arrows), `array`'s vertical rules (`{c|c}` carries the
table's column lines), the body-level `\\` line break, and the
overset family reading both its arguments. Two parser bugs surfaced
and are fixed: a single-token script argument swallowed the scripts
after it (`x_i^2` parsed as `x_{i^2}` instead of msubsup), and
multi-byte characters split into byte atoms (a literal `⇒` became
three mojibake symbols). 65 of the 128 KaTeX sources transform, write
and round-trip (from 34) - 61 and 53 render per grading font - the
whole-corpus mismatch count stays 0, and the scoreboard moves: pass
13,872 -> 13,921, refusal 4,282 -> 4,233, failure 0 - the contract
line, unchanged.

The vocabulary widens a third time: `\smash` (zero height and depth
through PaddedBox), `\rlap`/`\mathrlap` (zero width), `array`'s
dashed rules (`:`) and outer frame (the leading/trailing rule), the
`\!` negative thin space and the interword `\ ` space, the escaped
literals (`\$`, `\%`, `\#`, `\&`, `\_`), `\mathscr`'s arity,
`\Braket`, `\Set`, `\hbox`, `\fcolorbox`, the named colors in
`\color`/`\textcolor` (the CSS set carried as hex), TeX's `mu`
dimensions, command delimiters resolved through the symbols table
(`\left\lvert`, `\left\uparrow`), the sqrt index read as tokens
(`\sqrt[\small 3]`), unknown environments refusing typed (`{CD}` is
KaTeX's own error page), and the symbols table completed (`\digamma`,
`\omicron`, `\backslash`, `\nu`, `\rho`, the big operators,
`\setminus` - the writer's operator spellings had diverged from what
the parser resolves). 78 of the 128 KaTeX sources transform, write and
round-trip (from 65) with zero writer refusals and zero mismatches;
74 and 64 render per grading font. The scoreboard moves: pass 13,921
-> 13,945, refusal 4,233 -> 4,209, failure 0 - the contract line,
unchanged.

Two more constructs land on the crate: `\substack{...}` (a centered
`Formula::Stack`, written back as itself) and TeX's `\brace`/`\brack`
infix (`{a \brace b}` becomes the braced fraction, `{a \brack b}` the
bracketed one). No corpus source moves - the sources that use them
still refuse on the model decisions tracked in rs#181 - and the law
holds: pass 78, write-refused 0, mismatches 0.

`\mathchoice{D}{T}{S}{SS}` lands as the model's first
style-conditional (rs#181's largest bucket): a `Formula::MathChoice`
whose branch the layout selects by its own script level and display
style (zero-plus-display is display, zero is text, one is script,
deeper is script-script; an authored `scriptlevel` reaches it through
the wrapper). MathML has no element for it and no plurimath class
carries it, so the MathML writer and the wire refuse it typed rather
than emitting one branch - the native path renders it, nothing drops
silently, and the wire contract is unchanged. The LaTeX crate parses,
transforms and writes it back; the scoreboard moves pass 13,945 ->
13,947, refusal 4,209 -> 4,207, failure 0, refreshed in this pull
request.

The ruleless fraction lands as `Formula::FractionNoBar` (rs#181's
`\atop`/`\above` line): the layout stacks the children exactly like a
fraction's with the rule item left out (the barless layout has its own
test), the LaTeX crate lowers `{a \atop b}` and `{a \above <dim> b}`
through the TeX-infix split and writes the construct back as the atop
form, and the boundaries that cannot express it refuse typed — the
wire (no plurimath class carries a ruleless fraction, the same
decision that keeps `linethickness` off it) and the MathML writer
(MathML's `linethickness` stays with the layout batch, so the variant
enters only through LaTeX). The scoreboard holds at pass 13,955,
refusal 4,199, failure 0: the MathML corpora's
`mfrac@linethickness` keeps its recorded behavior, and the ruleless
fraction's first entrance is the LaTeX path.

The render-stage census closes the wire's last asymmetric shapes
(rs#161): an absolute scriptlevel decodes the bare number the encode
emits, a variant and a color on one node ride a single hint carrier
(the dedicated carriers split them into nested wrappers the decode
cannot re-merge), and a cell's rowalign override rides the Td's options
map and decodes back as the direct wrapper the layout reads beside the
node. The wire now round-trips every shape the native stages render:
`path_consistency` at the head reads both 6,897 (from 6,857), differ 0,
facade only 1, native only 44 - the thirteen `ms` literals with
authored quote characters (the recorded deliberate refusal) and
thirty-one documents whose render exceeds the boundary's own size
ceilings (`RESOURCE_LIMIT`: the response envelope and the glyph budget
on the torture-size documents). Nothing the native stages render
refuses at the boundary for a shape reason any more.

The plurimath conversion corpus joins the grading (rs#94, slice (d)'s
ground): `corpus/reference/katex-wire` - the export scripts/
export-formula-wire.py derived from the KaTeX corpus through plurimath's
facade at the pinned revision - is a listed corpus in sources.json and
grades its committed manifest as written: 128 KaTeX sources, 99 of them
the converter's own typed refusal, 29 Formula wire payloads of which 28
render and one refuses at the wire. The fetch script skips derived
entries, the grader's fetched check reads the export's plurimath
revision, and the scoreboard moves accordingly: pass 13,752 -> 13,807,
refusal 4,146 -> 4,347, failure 0 - unchanged. The testsuite stage
grows its rows at the next regen.

The census of the remaining native-only documents closes its last
carryable families (#161): the sizing hints (`scriptminsize`, `maxsize` -
a percentage included) route through the generic hint carrier on the
encode side as well, the table's remaining styling (`rowlines`,
`rowspacing`, `columnspacing`, `width`, `side`) rides the options map
both ways - the encode mirrors the decode's spellings, and
`TableStyle::exceeds_wire` is gone because every field crosses - and a
table cell whose aligned `mtd` holds a bare token crosses as a
one-member cell list instead of refusing. `path_consistency` at the
head: both 6,857 (from 6,786), differ 0, facade only 1, native only 84
(from 155). Of the 84, thirteen refuse at parse: the `ms` literals whose
authored quote characters are the recorded deliberate refusal; the rest
refuse at render (the wire carries the tree, the renderer's own
validation declines some carried states) - the next census's subject,
recorded on #161.

The facade keeps a content-addressed face cache (rs#153): a render request
re-parses the same font bytes on every call, and the parse dominated the
request cost by two orders of magnitude (about 26 ms per formula against
0.04-0.42 ms of native rendering, the head-to-head receipt of
2026-12-07). The boundary now retains at most one parsed face, keyed by
the `(sha256, face_index)` the request already proved against its own
bytes - the decode and the hash still run on every request - so a batch
of renders over one face pays the parse once. The key is verified
content identity, never a caller claim (different bytes under a cached
hash still refuse `FONT_HASH_MISMATCH`); the retained memory is bounded
to one face inside the WASM artifact's linear-memory ceiling, and
inserting a different face clears the cache first. Through the
`throughput` example over corpus documents: the boundary render falls
from 26.2-27.1 ms to 11.6-12.2 ms, the remainder being exactly the
per-request decode and hash the wire's shape requires. `FontProvider`
gains `from_faces` for the cache path; `FontProvider::new` and the
native stages are unchanged, and the layout crate keeps no shared cache.

A request whose JSON decodes into more than 500,000 values now refuses with
a typed `RESOURCE_LIMIT` inside the decoder, before materializing the tree
(#163): a flat array is container depth 1 and fit the byte ceiling, yet its
half-million boxed values outgrew the WASM artifact's 64 MiB linear memory
and trapped the instance, invalidating it for every later caller. The new
hard ceiling counts object keys and array members while decoding; the
worst-case allocation it allows stays inside the memory cap. The refusal is
the same code the runtime limits already speak, and the boundary keeps
answering afterwards.

The wire carries the presentation hints the layout already resolves: a
styled wrapper (`Math::Formula::Styled`) whose `hints` map uses the MathML
attribute spellings - `displaystyle`, `scriptlevel`, `mathvariant`,
`mathcolor`, `mathbackground`, `mathsize`, `scriptminsize`,
`scriptsizemultiplier`, `stretchy`, `lspace`, `rspace`, `accent`,
`movablelimits`, `symmetric`, `indentalign`, `columnalign`, `rowalign`,
`numalign`, `denomalign`, `maxsize` - decodes into the matching
PresentationStyle fields, and the writer emits the map for a styled node
whose hints have no dedicated carrier. An unknown operator keeps its
operator spacing through the wire (the generic Symbol carrier gains an
operator marker), and the MathML token path canonicalizes an operator
spelling through the wire's table, so the ASCII hyphen draws the minus sign
and the drawing diffs between the two render paths collapse to zero. The
hint carrier moves 212 of the corpus documents that rendered natively but
refused at the wire (#161): the both-paths count rises to 5,998.

Plurimath's conversion vocabulary decodes: `Math::Number`, `Function::Text`,
`Function::{Left,Right}`, `Function::{Vec,Dot,Ubrace}`, the named functions,
`Function::Sum`, `Function::Int`, `Function::Base`, `Function::Rule`,
`Function::Color`, the `Table::{Array,Matrix,Pmatrix}` environments with their
`Tr`/`Td` rows (the cell alignment builds the table's per-column alignment),
and `Stackrel`'s two-argument `\stackrel{top}{base}` shape (its chain shape
keeps decoding as the engine's stacks). Every decode targets the tree the
native MathML path builds for the same construct, so a converted formula
renders like a native one: of the KaTeX corpus's 29 documents plurimath
converts, 28 now render through the engine (one refuses MISSING_GLYPH: the
font lacks a codepoint, which is the correct refusal). Decode also accepts
plurimath's descriptive `input_string` and `left_right_wrapper` fields on
`Math::Formula` without carrying them, its LaTeX font commands in a FontStyle's
`parameter_two` when they name the class's own variant, short CSS hex colors
(`#f00`), a variant or color over an operator-table token, and displaystyle
over any content - MathML Core lets mstyle carry it over a bare token, and
plurimath wraps every converted formula in exactly that. Three native
documents that refused at the layout for the same reason now render.

The wire accepts plurimath's descriptive `input_string` and `left_right_wrapper`
fields on `Math::Formula` and does not carry them: they describe the source text
plurimath parsed and a wrapper preference, not the formula, and the writer never
emits them. Every formula plurimath converts now decodes past its envelope; of
the KaTeX corpus's 29 convertible documents 6 decode whole and 23 refuse at the
classes the wire does not know yet (rs#94).

The WASM artifact can be receipted and checked again, and its transport test
describes the engine. `scripts/wasm-receipt.py` carries each dependency's own
license text under the license it declares - MIT, BSD-3-Clause, Zlib,
Apache-2.0 or Unicode-3.0; for each group of licenses joined by `OR` it
carries one notice, preferring BSD-3-Clause - and, for a
package that declares a license and ships no text (a missing file, or the path
placeholder a crate keeps for a symlink), the standard text of that license
with the reason stated; text it cannot recognize still refuses. Since
`fontisan` began pulling `brotli` the graph has had BSD and Zlib packages, and
the receipt refused them, so no artifact could be built from 0.1.1 on (#29).
`crates/logifos-wasm/tests/transport.mjs` asserted the stub facade (no
implemented operation, `parse` refusing `NOT_IMPLEMENTED`); it now asserts the
contract as implemented - the negotiation, a parsed model, the typed refusals
in their order - and renders through a real face when `WASM_TEST_FONT` names
one. A `WASM` workflow, ported from parsanol-rs, runs
the build and the check on pull requests that touch the WASM path and on main.
`scripts/build-wasm.sh` fetches the lockfile itself, because the receipt reads
every package in it through `cargo metadata --offline`, and remaps the cargo
home and the checkout to fixed names, so the WASM bytes no longer depend on
the build machine's paths (they still differ between host triples, through the
standard library). The crate README's transport budget paragraph states the
limits as implemented and the memory the workflow measured.

The visible-review set (`scripts/build-canon-review.mjs`) gives logifos's
render one column per grading font, beside each reference renderer's
artifact for the same input, and writes an index page plus one page per
corpus part of at most 150 cases and 16 MB; a column too large to open on a
page links its file instead of being inlined. As one page for everything the
set had grown past what a browser opens: the renders of the reference
corpora come to 274 MB. Run the canon comparison first
(`cargo run -p logifos-corpus -- --canon <renderer>`), then the builder; the
set lands under `corpus/canon/review/`, which is not committed (#27).

The wire's operator tables follow plurimath's inventory (#155, the first
slice). A single bar was encoded as plurimath's `Paren::Norm` and came back
as the double bar, the minus sign came back as the ASCII hyphen and the
circumflex as a combining mark. Every runtime renders through the wire, so
through the facade `<mo>|</mo>` drew a double bar and `<mo>−</mo>` a hyphen,
while the native stages - the path the conformance corpora grade - drew them
as written. plurimath lists `|` as `Paren::Vert` and `‖` as `Paren::Norm`,
and gives each class one spelling of its own (`Minus` is `−`, `Hat` is `^`).
The hand-written fence table now carries every fence class plurimath lists
and decodes each to its own spelling; the generated tables take each class's
decode spelling from plurimath itself, and a class whose spelling another
class claims still decodes (46 could not). A new example, `path_consistency`,
renders every MathML corpus case through the native stages and through the
facade and ranks the `mo` spellings the wire changes: over the fetched
corpora the documents the two paths render differently fall from 499 to 390,
66 of which differ only in how the boxes are grouped, with the same extents
and glyphs (an invisible operator the wire carries as a plain symbol draws
the same). What remains is recorded in #155: an operator with no plurimath
class, which the wire carries as a plain symbol and so lays out without its
operator spacing (`<mo>a</mo>` in 81 documents), and a spelling plurimath
reads as another's - the ASCII hyphen now comes back as the minus sign (74
documents differ there where 66 differed for the minus sign before), and
the deprecated angle brackets as the mathematical primaries.

The engine side of the plurimath conversion boundary lands (#94). Each case
of the KaTeX corpus is now its own derived source file, so
`scripts/export-formula-wire.py` feeds exactly a case's LaTeX to plurimath's
native facade and writes a derived corpus: a converted case as a
`formula_wire` document, a refused one as the new `conversion_refused`
document, whose refusal the grader records at a `conversion` stage with the
converter's code as its category. The script verifies the facade's
provenance before writing its receipt: the checkout's contract definition
must be the pinned bytes, and the library must not be older than the
checkout. A wire refusal's stage entry now carries a `detail`, the class
around the refused position and its JSON pointer, and the `wire_census`
example decodes every node of every exported model on its own, so a gap is
never hidden behind the first refusal on its path.

An `mo` spelling with whitespace inside - the old word operators such as
`there exists`, or a collapsed `a a` - now lays out through the native stages
as the symbol text the wire already carries it as. The transformer admits any
non-empty `mo` text as an operator (Core 3.2.4: the dictionary tunes spacing,
it does not gate acceptance), but the layout refused a spelling its
dictionary did not know with `NOT_IMPLEMENTED`, while every runtime rendered
it through the facade: 111 corpus documents rendered one way and refused the
other. The native stages now give those documents the render the facade
already gives them. A control character in an operator still refuses typed,
and the display-variant ceiling (16 bytes) still bounds an operator
spelling. Over the reference corpora this renders 218 outcomes that refused
(13,496 to 13,714, no failures).

The head-to-head render timing lands (`benchmarks/published/`, `docs/BENCHMARKS.md`):
a facade example times every corpus case over the boundary and through the
native stages with the font loaded once, and a harness runs MathJax and KaTeX
on the same documents, min-of-N after a full render proved consumption,
writing dated receipts that record refusals beside the timings. The first
receipt (darwin arm64): with the font kept loaded, logifos renders the median
shared document in 0.70 to 0.89 of MathJax's time on every corpus, with a
heavier tail; through the facade every formula costs about 26 ms for the
font, which the request carries and the facade re-decodes, re-hashes and
re-parses each time. KaTeX typesets 121 of its corpus's 128 LaTeX strings at
a median of 80 µs, the number logifos will be measured against once it reads
LaTeX through the plurimath conversion. The receipt also counts 111 corpus
documents the native stages refuse after the facade rendered them.

A table cell's own `columnalign` and `rowalign` now place the cell (Core
3.5), overriding its column's and its row's; only a centered `columnalign`
was admitted before, as a spelling equal to the default. The alignments ride
the cell's own style, the table layout reads them beside the laid-out cell,
and the writer emits them back unchanged. The wire has no slot for them and
refuses typed, as it does for the other cell style. Over the reference
corpora this renders 30 outcomes that refused (13,466 to 13,496, no
failures).

The workspace has its first criterion bench target, `pipeline`
(logifos-facade): each stage of the pipeline over six construct families - a
row, nested fractions, scripts, a radical, a 5x5 table and an elementary
stack - and the facade's boundary end to end. The groups are `syntax`
(parse, transform, write), `wire` (encode, decode), `render` (layout with
the synthetic test face, SVG emit) and `facade` (a parse request and a
render request). CI builds the target, runs it in test mode and keeps a
criterion baseline per commit (`ci-<sha>`) as an artifact; the docs
deployment mirrors the HTML reports, and the dashboard reads criterion's
estimates. On the reference laptop a row renders through the facade in
41 µs and a 5x5 table in 438 µs; the wire encode is the heaviest stage (426
µs for the table, near six times its layout).

The fuzz gate now carries a target per parser and one for the font reader,
beside the facade envelope. The MathML syntax parser takes raw bytes spliced
with the language's own tokens, and every document that parses is carried on
through the transformer, the writer and the wire. The JSON decoder takes
mutated request bytes. The wire decoder takes structurally mutated models -
nulls, foreign fields and classes, removed keys, repeated and nested spans -
and every model that decodes is laid out with a real face. The font reader
takes mutated TrueType and CFF bytes, read directly (scale, metrics,
outlines, the cmap over real characters) and over the boundary's render,
which asserts the same invariant as the envelope: ok or a typed refusal,
never a panic. The iteration count reads `LOGIFOS_FUZZ_ITERATIONS` for a
sustained run of the same deterministic loop; CI keeps 512 mutations per
seed family on every platform. A sustained run at 60,000 iterations per
seed family passes.

An `mtable`'s third rule spelling, `dashed`, now rides `rowlines`,
`columnlines` and `frame`. The layout draws each dashed rule as a stroke as
thick as the solid rule, down the same place, in dashes and gaps three
strokes wide; the table's metrics do not change. On the wire the dashed
spelling rides the two rule slots the envelope carries (`columnlines`,
`frame`), and writing emits it back unchanged. Any other spelling still
refuses at its attribute. Over the reference corpora this renders 4 outcomes
that refused (13,266 to 13,270, no failures); the other corpus files carrying
the spelling refuse for other constructs.

Spellings that have no effect on a static left-to-right render are admitted
and carry nothing, where they refused before. An `mstyle` `mathsize` of
`small` or `big` reads like `normal`: Core admits only a length-percentage,
MathML-3 leaves the keywords' proportions unspecified, and the pinned MathJax
carries no case for them. `dir` - `ltr` or `rtl`, on any element - belongs to
the embedding page: the engine lays every formula out left to right, as
MathJax's output does. An `mstyle` `decimalpoint` is checked as one character
and carried nowhere, because the stack pass aligns on the cell's right edge.
The `groupalign` list on a table, its rows, its cells and an alignment marker
is checked against its four keywords. The alignment markers `malignmark` and
`maligngroup` are read as empty, as MathJax and plurimath read them; a marker
with content refuses as a structure error. A spelling outside its vocabulary,
or on an element that does not own it, still refuses at its attribute. Over
the reference corpora this renders 54 outcomes that refused (13,412 to
13,466 on top of #147, no failures).

`MIGRATION.md` now states the wire contract as the facade implements it - the
three operations, their fields and results, the options, the limit ceilings,
the refusal envelope and every code, in the order a `render` is refused - and
lists where the target contract documents (`docs/CONTRACT.md`, `contracts/`)
differ from the implementation. Its Lasem mapping no longer presents
plurimath's error classes as the gem's, and says the engine ships as the MRI
extension plus the vendored cdylib. `docs/CONTRACT.md` and the `logifos-ffi`
README no longer describe the facade as a stub that refuses parse and render.

A carries row, a long division and a positioned row inside a stack group now
cross the wire, which closes the remaining wire refusals in #120. A carries
row is plurimath's `Scarries`: its carries wrap `parameter_one` (a lone carry
bare, several in a formula sequence, none null), a carry with a strike or a
placement is plurimath's `Scarry` with an options map, and a placeholder is a
`Scarry` with a null content; the row's own `position` and `location` ride the
Stackrel's options map. `mlongdiv` is plurimath's `Longdiv`, its children in
source order and a non-default `longdivstyle` in an options map. A row inside
a `msgroup` has no Stackrel level of its own, so its geometry rides an
options map inside the row node; the stack alignment stays the outermost
Stackrel's. Anything unnamed still refuses typed, and a refusal now points at
the offending key's real place in the options map. Over the plurimath
testsuite's 2,112 documents the wire probe's refusals fall from 70 to 35,
the rest being five case families of operator stretch and spacing hints
and `mspace`. Renders do not change.

An `maction` now renders the child its `selection` names (MathML-3 3.7.1):
the first by default, and the first again for an index that names no child.
plurimath reads the element the same way. The `actiontype` names the
interaction and has no effect on a static render. The other children are the
interaction's alternative states and are not read, like the annotations of a
`semantics` element, so an unsupported element in one of them does not
refuse; a `selection` that is not a positive integer refuses at its
attribute. Over the reference corpora this renders 146 outcomes that refused
(13,266 to 13,412, no failures).

The mathjax profile lays accents and over/under scripts out as MathJax 4.1.3
does (rs#300): the operator dictionary's `accent` and `stretchy` flags and
`defaultAccentMap` (a `mover` without an explicit accent attribute remaps
`^` to the spacing circumflex, `~` to the spacing tilde, `\u{2192}` to the
combining arrow, and the other eleven pairs); the accent keeps the base's
script level and size, raises the base bbox to `x_height`, sits the
`separation_factor * rule_thickness` 0.102 em gap (0.204 em for the
horizontal bar) with the stacked-accent gap reset; the signed script ink
extents, `skewIcFactor` 0.75 italic correction and the base's `sk`/`ic`
skew shift, the script's `dx` option and `mathaccent` width zeroing;
non-accent over/under scripts take `big_op_spacing1`..`4` and script level
one; and stretchy dictionary accents select MathJax's fixed size (the
`mathaccent` ease `min(C/0.901, C + 0.3)` with a one-size step-back, else
`max(0.901 C, C - 0.3)`) or assemble across the base's width from the MATH
table's horizontal parts with the `HDW`/`hd` blend and the base-width
target. The accent classes `Dot` and `Ddot` decode to their accent marks
(`\u{02d9}`, `\u{00a8}`), `Ul` to `_`, and an `attributes` accent flag on
the accent classes now crosses as the accent hint.

SVG coordinates, lengths and viewBox numbers are emitted rounded to a
thousandth of a CSS pixel with trailing zeros trimmed (rs#316): the emitter
no longer writes the full binary64 expansion of a script scale or layout
position, while the emission stays deterministic and byte-stable and the
default profile's pinned snapshots are updated with it.

The `mathjax` profile keeps the emitted root viewBox at the laid-out
metrics box (rs#324): glyph ink beyond the logical box (an italic glyph's
left overhang) no longer widens the viewBox, matching MathJax's
`0 -h w h+d` root viewBox, which clips the overhang. `SvgOptions` carries
`metrics_viewport` for it, set by the wire boundary and the corpus
pipeline under the profile; the default profile still unions the ink bounds
into the viewport, and canvas padding applies about the metrics box.

The conversion boundary moves to plurimath 0.1.9 (rs#326): the single
`plurimath` crate's `facade` feature at revision
`defb54f1a56c4114297ec1a31ceef264f38f24ec` (crates.io 0.1.9). The formula
contract moves to `plurimath/src/model.rs`; the file is byte-identical (same
SHA-256). The new conversion keeps `mpadded` `lspace`, `rspace` and
`voffset` (the model carries `right_space`, which MathML and MathJax do not
lay out), reads `<maction>` as its shown child, keeps the `ms`
`lquote`/`rquote` spelling, turns `<mstyle mathbackground>` into a `Color`
whose `backgroundcolor` option decodes as the presentation style's
background panel, reads `<annotation-xml>` semantics entries as text, and
reads unknown MathML elements as absent.

The `mathjax` profile lays `mpadded` out with MathJax's geometry (rs#301):
the authored `width`/`height`/`depth`/`lspace`/`voffset` extents resolve in
MathJax's `length2em` grammar — a percentage or unitless number against the
content dimension the spelling names (the attribute's own dimension when it
names none), a pseudo-unit word (`width`/`height`/`depth`) as a multiple of
the content dimension, the named lengths (`thin`/`medium`/`thick` as
fractions of the rule thickness, `normal`/`big`/`small`, the mathspace
names and their negatives), `mu`, and the CSS lengths at the canon page's
16.7015 px/em — a leading sign on an extent adds the content dimension
(MathJax's quirk: a bare pseudo-unit word is one base, so `+width` and
`-width` are two), the extents floor at zero, `lspace` and `voffset` are
signed and take no leading-sign addition, the box reports exactly the
resolved width, height and depth (no `lspace` in the width), and the
content is placed at `lspace` and `voffset` inside it. The model carries
each extent as its authored form (`PaddedExtent`: the number, unit, sign
and named dimension word) instead of a folded CSS length, so the Core
path keeps its 3.3.6.2 resolution unchanged; the wire accepts the pseudo-unit
and named spellings it previously refused.

## 0.1.1 (2026-12-06)

Three MathML spellings now read back as the identical tree, restoring the
parse, write and reparse contract over the reference corpora (90 cases had
come back changed): an `mfenced` fence taken from its attribute takes the
same token whitespace processing as a written `mo`, so `"  a  a  "` becomes
the operator `a a`; character data inside `mstack` rows is an implied token
with that processing, so a stray `0` followed by a newline reads as `0`; and
a `menclose` notation list is read the way XML normalises attribute values,
its tokens joined by single spaces, with an empty list staying empty.

The corpus gains a `formula_wire` input kind, the receiving end of the
plurimath conversion boundary (#94): a case file carries a pre-converted
Formula wire model under `formula` and the contract identity it was converted
against under `formula_contract`. The grader checks the identity against the
pinned contract, decodes the model and enters the pipeline at layout, with no
syntax stages in between. Refusals at the new `wire` stage are typed:
`invalid_document`, `invalid_contract`, `unsupported_contract`, and the wire
decode categories `missing_field`, `invalid_value`, `unsupported_field`,
`unsupported_class`, `unsupported_operator` and `resource_limit`. The
conversion itself and its fidelity stay in plurimath.

`logifos-ffi` gains PyO3 bindings behind a `python` feature, mirroring the
magnus tier: the `logifos_native` module functions carry the transport
queries (`abi_version`, `schema_version`, `features`, `engine_version`) and
the v1 request, returning the response bytes or `None` when the transport
refuses the arguments; request semantics stay in the facade. The
`python-extension` feature adds `pyo3/extension-module` for the interpreter
build. `logifos-py` builds its native extension from these, the way
`logifos-ruby` builds its MRI extension from the magnus tier. CI checks the
extension feature and tests the transport queries.

An `ms` string literal now lays out (Core 3.2.3): the exact text renders
between its quote characters — the quotation mark by default, the authored
`lquote`/`rquote` when present, the empty string included. The literal
crosses the wire as plurimath's Ms class carrying its text; an authored
quote has no slot there and refuses typed. Writing keeps the default bare
and emits the authored quotes as attributes, so parse, write and reparse
remain the identical tree.

An elementary stack's geometry now crosses the wire: the Stackrel chain
carries an extension map per level with the row `position`, the rule
`position` and `length`, the group `shift`, and the outermost
`stackalign`, mirroring the Table options map. The decoder reads the same
keys and refuses unknown ones; a carries row still has no upstream class and
refuses typed. This closes the stack position, shift and rule-length wire
refusals in #120.

A multiscript empty slot now crosses the wire: a pair with a missing
subscript or superscript encodes as a null entry in its parallel script list
(a lone real node still unwraps to the bare node, and a lone null stays a
list so the pair survives), and the decoder pairs the null back to the
MathML `<none/>` marker. This closes the postscript-slot wire refusals in
#106; the pairing grammar itself stays the lenient reading from #111.

An `mtable` now carries its Core 3.5 styling vocabulary: `rowlines`
(`none`/`solid`), `columnalign` and `rowalign` lists, `rowspacing` and
`columnspacing` length lists, an authored `width`, and the labeled-row
`side`. The layout places each cell per its column alignment and row
alignment, inserts the authored row and column gaps, draws solid rules at
the interior row boundaries, and reports the authored table width. The
labeled-row side is carried and written back until the label model lands,
and a percentage width stays a refusal (the renderer has no containing
block). Values outside the vocabulary refuse at their attribute, and the
wire envelope carries only `columnlines` and `frame`: any other populated
table field refuses typed rather than dropping.

An `mfrac` `numalign` and `denomalign` now place the numerator and
denominator on the fraction's grid (Core 3.3.2): left, center or right, with
the absent attribute centering as before. A `math` `indentalign` is admitted
and written back; the value belongs to the embedding page, so the formula's
own box does not move. Both refuse typed at the wire, whose envelope has no
slot for them. `dir` still refuses: the engine has no bidi model, and `ms`
`lquote` waits for the string-literal layout.

An `mstyle` `mathsize` now sets the size its content inherits (Core 3.1.4):
absolute length-percentages resolve as CSS sizes, a percentage resolves
against the inherited size, and `normal` carries nothing. An `mstyle`
`scriptsizemultiplier` replaces the face's MATH constants for each
scriptlevel step, so a printed multiplier scales subscripts and superscripts
exactly as authored; `scriptminsize` still floors the result. Zero, negative
and non-length values refuse at their attribute, and both hints refuse typed
at the wire, whose envelope has no slot for them.

An authored `movablelimits` on `mo` now overrides the operator dictionary's
property (Core 3.2.4): `movablelimits="false"` keeps underscripts and
overscripts beneath or above an inline operator, and `movablelimits="true"`
moves them into scripts where the dictionary keeps them fixed; display style
keeps the limits either way. An authored `symmetric` is retained through
write and reparse (the fence stretch already centers on the math axis, the
symmetric placement). Both hints refuse typed at the wire, whose envelope has
no slot for them.

A `mathbackground` on the container family (mstyle, merror, mpadded,
mphantom) or on mspace now paints a panel of the content's metrics behind it,
in the same bounded color vocabulary the tokens carry (red, blue, a hex
spelling). The content keeps its place and the panel paints before it, so the
content stays legible over the panel; anything outside the vocabulary refuses
at its own attribute. plurimath's envelope has no slot for the paint, so the
wire keeps a typed refusal for it rather than dropping the panel.

An mpadded element with authored metrics now adjusts its box instead of
refusing. The content lays out exactly as it would alone, and the box
reports the width, height, depth, left space and vertical offset of Core
3.3.6.2: an absent extent resolves to the content's own, and a percentage
resolves against that extent. The content keeps its baseline, so a vertical
offset shifts it inside the box and the left space inserts before it;
content that overflows the box stays visible. An mpadded without metrics
stays the plain padded group, and a pseudo-unit such as `width="2"` stays a
typed refusal. On the wire the metrics ride the Mpadded function's options
hash, and writing emits them as attributes.

A single-character `mi` with no explicit `mathvariant` now transforms as an
italic-styled symbol, the MathML Core 3.2.1 default: bare identifiers resolve
through the plane-1 italic characters, so a bare Greek letter no longer
refuses for want of a BMP glyph. The default is applied where `mi` is still
distinguishable from `mn` and `mtext`; longer identifiers, the other token
elements and the character data a container implies stay upright. Writing
keeps the default bare: a styled single-character `mi` serializes without
`mathvariant`, and an unstyled single character serializes as `mn` for a digit
and `mtext` otherwise, so parse, write and reparse remain the identical tree.
On the wire such an identifier is the FontStyle wrapper an explicit
`mathvariant="italic"` already produced, and every render of a bare identifier
changes with it.

MathML syntax also retains the standard font-variant names, red/blue colors,
positive named operator rspace values, boolean over-script accent flags and
explicit centered table-cell alignment. Writing preserves their owning elements;
other values and misplaced attributes refuse. Layout supports explicit centered
cells and refuses font variants, colors, explicit operator spacing and accents
with NOT_IMPLEMENTED until their rendering semantics are implemented.

MathML preserves root display mode and row-like displaystyle and scriptlevel
hints as typed presentation data. Validation accepts case-insensitive display
and boolean values and absolute or signed decimal script levels up to 255;
unsupported values and attributes still refuse at their exact locations.
MathML writing round-trips these hints, and layout applies inherited style,
relative depth scaling and absolute resets, including negative effective depths.
Fractions now adjust child size and compact style automatically. Operator
spacing and fence sizing retain the operator's effective font size; SVG uses
the resulting glyph geometry. Table rows and cells reject attributes instead
of discarding them. Presentation attributes outside the supported subset remain
unsupported.

MathML transforms and writes attribute-free style, error, padded and phantom
containers while preserving their kinds. Grouping containers use row layout;
phantoms retain dimensions without painting glyphs or rules. Semantics uses its
first presentation child and ignores annotation payloads. Presentation
attributes outside the supported display/script subset and standalone
annotations still refuse conversion.

The SVG painter exposes validated glyph-local move, line, quadratic, cubic and
close commands, consuming the existing Fontisan-backed TrueType contours.
Path emission preserves deterministic number formatting and contour order and
refuses non-finite coordinates or placement overflow without partial output.

The repository contains an unpublished Rust workspace with six crates for JSON
requests, formula models, MathML syntax, layout, SVG output and a request facade.
JSON decoding checks input size and nesting. The model converts sequences and
symbols from the Plurimath wire representation. Parsing requests currently return
an error; layout and SVG types are placeholders.

GitHub Actions defines formatting, build, test, lint, documentation, dependency
and spelling checks. Local formatting and spelling checks can run through the
repository hook or pre-commit. Contribution and security guidance is available
in the repository root.
