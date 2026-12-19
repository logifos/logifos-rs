# Token, row and construct layout

`logifos_layout::layout::layout` accepts a typed `Formula`, a caller-created
`FontProvider`, and `LayoutOptions { font_size_px, script_level, display }`. It
returns validated box geometry, glyph placements in input order, and the
effective style. Glyph pen positions use the root box's top-left coordinate
system, with y increasing down; each pen's y is its alphabetic baseline. Each
placement retains the font resource ID, file/face identity, glyph ID, and
effective size. The box tree remains purely geometric; painting is
`logifos-svg`'s (see [design](DESIGN.md)).

The layout covers the Formula vocabulary the wire decodes: sequences and
tokens, operator spacing, fractions (axis-aligned rule, bevelled, barless),
scripts (Core §3.4.1 shifts, italic-correction kerning, `SpaceAfterScript`),
radicals (stretchy variants and assemblies, mroot index raise), tables (the
MathML Core §3.5 column grid, authored row/column rules, alignments and
spacing), stretchy fences, elementary stacks and long division, the menclose
notations (unknown notations are ignored, as MathML 3 allows), colored
fraction bars and radical vinculums, mpadded boxes, phantom, mspace and the
mstyle presentation hints (`Styled`). Every refusal is typed
(`LayoutError`): `UnsupportedOperator`, `NotLaidOutYet`, `InvalidOptions`,
`InvalidMathConstants`, `ResourceLimit`, `Font`, `Geometry`.

## Tokens and spacing

Tokens use cmap-selected glyphs and hmtx advances. Core token whitespace
processing collapses whitespace runs and drops boundary whitespace, invisible
format controls paint nothing, and the Unicode space characters U+2009, U+200A
and U+00A0 advance as blanks (3, 1.5 and 4 eighteenths of an em) without a
glyph lookup. A single-character identifier takes the Core 3.2.1 italic default
— the plane-1 Mathematical Alphanumeric character the variant map names —
when no explicit or inherited mathvariant is set; multi-character identifiers,
mn digits and string literals stay upright. An explicit or inherited
mathvariant is honoured (`normal` keeps the BMP character).

Operator spacing follows the MathML Core 3.2.4.2 and appendix B.1 dictionary
lookup: an operator first among multiple nonempty row children has prefix
form, a last operator has postfix form, otherwise it is infix. A single-operator
row passes its operator identity to its parent, and its margins apply only at
the outer non-operator row. A standalone operator is placed in an implicit
root row. The per-class widths are the Core defaults (binary 4/18 em each side,
default/relational 5/18 em, no spacing for the prefix/unary classes) and can be
replaced per class by the `Design` configuration (including the `iso-80000`
spacing profile, which thins the binary and default/relational classes to
3/18 em while a unary prefix stays attached and authored lspace/rspace or
explicit class widths win). Margins scale with the effective size and are not
suppressed by script level. At a slanted-to-nonslanted transition the previous
token's italic correction advances the cursor; consecutive slanted tokens do
not add a correction between them. A token uses its final glyph's correction;
an operator is nonslanted. Rows pass the final correction outward, so the root
includes it exactly once in its final advance.

## Explicit size and script level

Sizes are finite CSS pixels in (0, 4096], measured at level zero. Script level
is an absolute nonnegative `u8`, also for a standalone token. The effective size
follows MathML Core 4.5 starting at depth zero: level one uses the primary
font's script percentage; level two uses its script-script percentage directly
relative to level zero; every further level multiplies by 0.71 in ascending
level order. The percentages come from the OpenType MATH table. This API
requires positive percentages no greater than 100, with script-script no
greater than script. Invalid values return `InvalidMathConstants`; effective
size underflow returns `InvalidOptions`. Fallback glyphs retain the primary
font's effective size, scaled with the selected font's own units per em.

## Measurement and refusals

Advances and left side bearings come from OpenType hmtx. Glyph ink comes from
the decoded glyph outlines: TrueType glyf control-point bounds (checked against
the loca header) and CFF contours' control points. Ink rectangles preserve
overhangs and gaps above or below the baseline. Empty/zero-contour glyphs have
no ink and zero vertical extent while retaining their horizontal advance.
Missing or malformed required tables refuse during font loading. A cmap result
of glyph zero counts as missing coverage. The first covering resource is
selected in caller order; missing coverage in that resource refuses
`MISSING_GLYPH` rather than silently skipping it. No host lookup or replacement
glyph is used. Missing italics entries use zero.

Layout errors preserve font/geometry errors and distinguish unsupported
constructs/operators, invalid options/constants and resource limits. Both
model limits (128 root-inclusive levels and 100,000 Formula nodes) apply to
directly built trees as well as decoded inputs. A separate 100,000-glyph budget
bounds token measurement. There is no returned partial layout. Provider usage
tracking can reflect work performed before a refusal; use a fresh per-call
provider as required by the font API.

Arithmetic follows input order with checked finite geometry and canonical
signed zero. Resources, glyphs and children retain deterministic order. Tests
build fresh synthetic font bytes in memory, compare fixed box snapshots and
independently calculated advances, margins, ink extents and baselines. No font
binaries are included. See [font backend](FONT-BACKEND.md) for loading,
outlines and MATH constants.
