# Logifos — design and architecture

Status: **released**. The engine is a Rust workspace: `logifos` (the
facade under the bare name), `logifos-model`, `logifos-layout`,
`logifos-svg` and `logifos-json` publish to crates.io; `logifos-ffi`,
`logifos-wasm` and `logifos-corpus` stay `publish = false`. The Ruby,
TypeScript and Python runtimes are published in lockstep. Every section
states the implementation.

## 1. What logifos is

A Rust-native math formula renderer with three runtimes (Ruby, TypeScript
via WASM, Python). It renders the **Plurimath Formula model** — the central
semantic tree of the plurimath ecosystem — to deterministic SVG. Clean-room:
no Lasem relation and no Lasem code. JEuclid, Lasem, WebKit's MathML
renderer, MathJAX and KaTeX are study references; their test suites are
adopted as grading corpora (see §8).

## 2. The model layer — `logifos-model`

`Formula` is a typed Rust tree: `Sequence`, `Styled` (a presentation hint
set), `Style`, `ErrorGroup`, `Padded`, `PaddedBox`, `Phantom`, `Fraction`,
`FractionNoBar`, `Superscript`, `Subscript`, `SubSup`, `MultiScripts`,
`Space`, `StringLiteral`, `Menclose`, `Under`, `Over`, `UnderOver`, `Sqrt`,
`Root`, `Table`, `Bevelled`, `LineBreak`, `Operator`, `Symbol`, `Stack`,
`LongDivision`, `MathChoice`. It also carries the presentation vocabulary
(`PresentationStyle`): display, displaystyle, script level, math variant and
color, spacing, sizing, alignment, accent, stretchy, symmetric,
movablelimits, background.

**The wire contract.** The boundary format is the plurimath common model:
`{"class": "Math::Formula", "fields": {…}}`, pinned by `FORMULA_CONTRACT`
(`origin`, `revision`, `schema_path`, `sha256` of the upstream definition).
Conversion is all-or-nothing, budget-bounded (`MAX_NODES = 100_000`,
`MAX_DEPTH = 128`), and refuses typed with `WireError { code, path }` — no
partial trees. The decode covers the converted vocabulary — fences, accent
classes, tables and stacks, menclose, the LaTeX conversion shapes, the
hint carrier (`Math::Formula::Styled`), the source-text encodings
(`unicode[:name]` markers and HTML character references), the dictionary
large-operator category, and the style wrappers flattened into one hint set
(the inner wrapper wins). Over the fetched reference corpora every
converted model decodes whole: 8,641 of 8,641 — the 8,515 MathML models
and the 126 KaTeX LaTeX sources plurimath-rs 0.1.1 converts; the 306
conversion refusals are plurimath's.

## 3. The conversion boundary — `plurimath-facade`

**Syntax is plurimath's (rs#211).** The engine ships no math-syntax parser or
writer: `logifos`'s `parse` op delegates MathML to
`plurimath-facade`'s parser, and the alternative-text writers delegate to
plurimath's writer. The plurimath Formula model is the one conversion
boundary; the corpus pipeline therefore grades the engine's own stages
(wire decode → layout → emit), not plurimath's writer round-trip. A new
notation is a plurimath change, and the engine's stages stay the same.

## 4. The layout engine — `logifos-layout`

**Model.** Formula lowers to a **box tree**: `BoxKind::{Leaf, Rule,
ColoredRule, DashedRule, Background, HBox, VBox, Ellipse, Arc, Diagonal,
AntiDiagonal, AntiDiagonalArrow}` with metrics (`width`, `height`, `depth`),
ink bounds, kerns and stack items. Layout never mutates Formula, consults no
global state, and draws nothing: it produces geometry plus placed glyphs for
a painter.

**Fonts.** `FontProvider` takes hash-pinned font resources (id + sha256 +
bytes, every resource verified before any glyph resolves) and a fallback
order. Metrics, the **OpenType MATH table** and **glyph outline points**
(TrueType `glyf` quadratics and CFF Type 2 cubic contours) are read through
the in-crate sfnt reader, which is Fontisan-backed (`fontisan::sfnt`).
Outline points decode for every glyph at load, so a malformed glyph is an
`InvalidFont` before any layout runs. CFF2 faces carry no decoded points and
are a typed gap (`OutlinesUnavailable`), not a silent blank.

**Style.** `LayoutOptions { font_size_px, script_level, display }` resolves
through the MathML Core §4.5 script-level schedule and the OpenType MATH
percentages into `ResolvedStyle`; the per-call `Design` replaces selected
MATH constants in em, class widths in mu, structure defaults and the spacing
profile (`spacing.profile: "iso-80000"` thins the binary and
default/relational classes to 3/18 em, leaves a unary prefix attached, and
lets authored lspace/rspace and explicit class widths win).

**Current.** Sequences and tokens (glyph placement with italics correction;
Core token whitespace processing, invisible format controls and Unicode
space advances — U+2009/U+200A/U+00A0 advance as blanks without a glyph
lookup; the Core 3.2.1 single-character identifier italic default applies
where no explicit or inherited mathvariant is set), operator spacing over
the Core dictionary (validated operator set, classes A–M), fractions
(axis-aligned rule at `FractionRuleThickness`, bevelled, barless),
scripts (Core §3.4.1 shifts, italic-correction kerning, `SpaceAfterScript`),
radicals (stretchy surd variants/assemblies, mroot index raise), tables
(the §3.5 column grid, authored row/column rules, alignments, spacing),
stretchy delimiters (§3.3.1.1), elementary stacks and long division, the
MathML-3 menclose notations (`box`, `left`, `right`, `top`, `bottom`,
`circle`, `actuarial`, `phasorangle`, `longdiv`, `madruwb`, `radical`,
the four strikes, `roundedbox`, `updiagonalarrow`/`northeastarrow`; an
unknown notation is ignored), colored fraction bars and radical vinculums,
mpadded boxes, phantom, mspace and mstyle hint carriers. Every refusal is
typed (`LayoutError`): `UnsupportedOperator`, `NotLaidOutYet`,
`InvalidOptions`, `InvalidMathConstants`, `ResourceLimit`, `Font`,
`Geometry`. Over the reference corpora every layout outcome is either ok or
a typed `MISSING_GLYPH` naming the character the grading face lacks.

## 5. The painter — `logifos-svg`

**Current.** `emit(&BoxTree, &[PlacedGlyph], &SvgOptions { color, title,
padding_px, background, desc })` walks the tree (depth-first, stable ids),
paints rules as `<rect>`, then paints the glyph layer: one `<path>` per
placed glyph, TrueType quadratics with implied on-curve midpoints and CFF
cubics, flipped into top-left coordinates around the glyph's baseline
origin. Contourless glyphs paint nothing. The painter first converts the
backend's pixel-scaled outline points into
`outline::GlyphOutline`: ordered, closed
`PathCommand::{MoveTo, LineTo, QuadTo, CubicTo, Close}` contours.

The output is byte-stable: shortest round-trip binary64 numbers without
quantization, normalized negative zero, lowercase color, no timestamps,
boxes first and a trailing `glyphs` group last. Path data uses absolute
`M`/`L`/`Q`/`C`/`Z` commands, single spaces between numbers and after
drawing commands, and no space after `Z`. Contour order and winding are
preserved.

**Target.** Inline-axis stretching beyond the block-axis fence and radical
machinery.

## 6. The facade — `logifos`

One JSON boundary for every runtime, native and WASM:

* Envelope: `abi_version`/`schema_version` negotiation; closed-field
  validation per op; unknown options refuse (`UNKNOWN_OPTION`); caller
  data is never echoed in refusals.
* Ops: `negotiate` (capabilities + limits), `parse` (MathML source → wire
  model + contract echo via plurimath's facade), `render` (wire Formula +
  pinned contract + font resources → SVG bytes). `transform` is recognized
  and refuses `UNPINNED_CONTRACT`.
* Limits: request/response bytes, JSON depth, font count/bytes, source
  bytes — lowered per request, never exceeded silently.
* Fonts: base64 resources with sha256 verification, canonical base64
  checks, fallback-order validation, and a content-addressed face cache.
* Transports: an owned-buffers C ABI (`include/`), the WASM entry
  (`logifos-wasm`), and host bindings (magnus, PyO3) — byte-identical to
  `request_json`.

## 7. Reference-renderer study

| Renderer | Lesson adopted |
| --- | --- |
| MathJax | The MathML→internal transform semantics (implied rows, mstyle inheritance, the mml3 element coverage) and the node-factory pattern. |
| WebKit MathML | Per-construct layout classes and the OpenType MATH table discipline (axis height, radical parameters, script shifts). |
| KaTeX | Box-model strictness (vbox/hbox/kern/rule as the only primitives) and the TeXbook spacing algorithm's explicitness. |
| JEuclid | The attribute-inheritance cascade (mathcolor/mathsize/mathvariant) and its MathML conformance traps. |
| Lasem | The consumer-facing feature envelope only — retired, no code relation. |

## 8. Testing architecture

* Per-crate unit and integration tests across the workspace (model wire
  decode and round trip, layout geometry, SVG emission, the facade
  boundary, the FFI and WASM transports).
* The shared conformance testsuite (`logifos-testsuite`) pins every row's
  input and its exact SVG and laid-out metrics per grading face (Cambria
  Math and STIX Two Math); its verifier re-emits every case and compares
  byte for byte.
* The reference scoreboard (`cargo run --release -p logifos-corpus --
  --reference`) replays the corpus cases case by case with typed refusals —
  16,837 pass, 1,317 typed refusals, zero failures at the last regrade.
* The two censuses (`reference_census`) rank the wire and layout gaps; both
  stand at zero non-glyph refusals (the remaining layout refusals are
  grading-face glyph coverage).
* The corpus pipeline exercises the engine's stages through the plurimath
  conversion boundary; the facade's `path_consistency` example compares the
  native and wire render paths per corpus case.

## 9. Operations

Release trains with lockstep versions across the runtime repos (0.1.x
patches), fuzz gates, benches with a criterion baseline, `MIGRATION.md` for
the wire contract evolution, and the CHANGELOG that records every user-visible
change — the parsanol/leptris family discipline verbatim.
