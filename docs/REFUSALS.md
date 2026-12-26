# Refusal coverage: what the scoreboard's refusals mean and who closes them

The reference scoreboard (`corpus/reference/report.json`, published on the
site's scoreboard page) records every replay outcome per corpus per grading
font: pass, refusal or failure. A failure is a harness bug and stays at zero.
A refusal is a typed capability stop — the engine names the character it lacks,
and never substitutes a glyph or drops content. This page is the ownership map
for the remaining refusals (rs#237) and the documented path to closing each
class.

At the 2026-12-19 regrade (plurimath-rs 0.1.1): **16,837 pass, 1,317 refusals,
0 failures**.

| Class | Cases | Where | Owner and path |
| --- | ---: | --- | --- |
| `refusal:layout:MISSING_GLYPH` | 697 | the engine's glyph gate | **the supplied font set** — the audit below; a fallback set or a more complete face |
| conversion refusals at `parse` | 620 | plurimath's facade | **plurimath** — its own tracker: [plurimath/plurimath-rs#70](https://github.com/plurimath/plurimath-rs/issues/70) (MathML gaps) and [#65](https://github.com/plurimath/plurimath-rs/issues/65) (LaTeX coverage) |

The 620 conversion refusals break down as 314 `PARSE_ERROR`, 298
`INCOMPLETE_XML_TRANSLATION`, 4 `invalid_utf8` at the parse stage and 4
conversion `PARSE_ERROR` over the pre-converted export (`katex-wire`). The
engine never handles syntax (rs#211): the conversion is plurimath's, the
refusals are theirs to close, and the scoreboard recovers as the conversions
land.

## MISSING_GLYPH: the documented path

The engine renders only glyphs from the caller's supplied font resources; it
never substitutes a host glyph or paints a placeholder (`docs/CONTRACT.md`,
"Caller fonts and fallback"). When the decoded text carries a character no
supplied face has, the layout refuses `MISSING_GLYPH`, naming the character
(`MISSING_GLYPH: MissingGlyph for U+XXXX 'c'`).

The scoreboard grades one face at a time — Cambria Math or STIX Two Math — so
a character one face lacks refuses even when the other grading face carries
it. Two paths close the class:

1. **A fallback set.** Supply more than one face and order them in
   `fallback_order` (`docs/CONFIG.adoc`): the engine searches every supplied
   face in caller order before it refuses. The glyph audit
   (`cargo test -p logifos-corpus --test coverage_audit -- --ignored
   --nocapture`, which writes `target/missing-glyph-audit.txt`) names every
   missing character per refused case and re-drives every named refusal
   through a provider holding both grading faces, the refused-from face first:
   **151 of 673 named refusals render with the other grading face supplied
   beside the first; 522 still refuse `MISSING_GLYPH`** — those characters are
   absent from both grading faces. They span 150 distinct characters, led by
   the Arabic letterforms (U+0628 and its sisters), the Arabic-Indic digits
   (U+0663), the Mathematical Arabic alphanumerics, the stretchy accent
   pieces U+FE37 and U+FE38, and a few CJK and other symbols; the audit file
   lists every case by character.
2. **A more complete face.** A caller-supplied face that carries the
   remaining characters closes them; the failure is a property of the font
   set, not of the layout.

The audit also checks the fixed ISO 80000-2 symbol set (the finite-part
integral U+2A0D, the other integral signs and the double-struck number sets)
against every grading face: all 19 are present in both.

The audit re-parses a refused case's text as MathML to name its character, so
it classifies 673 of the extractable corpora's 685 `MISSING_GLYPH` refusals
(the KaTeX corpus's 12 are LaTeX strings, not MathML, and stay unnamed); the
`katex-wire` corpus (12 more) is graded from its committed manifest of wire
models and is not extractable, so the audit skips it. Together they make the
scoreboard's 697.

`corpus/reference/report.json` changes only on a regrade:
`cargo run --release -p logifos-corpus -- --reference` in its own pull request.

## The refused documents

`docs/REFUSALS.json` lists every refused document, one row per corpus per
grading font: `corpus`, `font`, `path`, `input_kind`, `stage`, `code` and,
where the refusal names one, `detail` — the missing character
(`U+XXXX 'c'`), the converter's message (bounded to 1,024 UTF-16 units as
on the wire), the wire's pointer. It is the `refusals` array of
`corpus/reference/report.json` (format version 2) in its own file; passes
are counted, not listed. Each owner works from the list: plurimath for the
`parse`-stage conversions, the font set for `MISSING_GLYPH` (filter `code`
for the character in `detail`).

Both documents are generated from the scoreboard by
`python3 scripts/refusal-list.py`; `--check` exits nonzero when
`docs/REFUSALS.json` or the table below is stale.

<!-- refusal-summary:start -->
| Corpus | Refusals | Classes |
| --- | ---: | --- |
| jeuclid | 6 | `INCOMPLETE_XML_TRANSLATION` 4 · `PARSE_ERROR` 2 |
| katex | 16 | `MISSING_GLYPH` 12 · `PARSE_ERROR` 4 |
| katex-wire | 16 | `MISSING_GLYPH` 12 · `PARSE_ERROR` 4 |
| lasem | 34 | `INCOMPLETE_XML_TRANSLATION` 12 · `MISSING_GLYPH` 12 · `PARSE_ERROR` 10 |
| mathjax | 255 | `INCOMPLETE_XML_TRANSLATION` 104 · `MISSING_GLYPH` 93 · `PARSE_ERROR` 54 · `invalid_utf8` 4 |
| plurimath-testsuite | 235 | `PARSE_ERROR` 168 · `MISSING_GLYPH` 39 · `INCOMPLETE_XML_TRANSLATION` 28 |
| webkit-mathml | 755 | `MISSING_GLYPH` 529 · `INCOMPLETE_XML_TRANSLATION` 150 · `PARSE_ERROR` 76 |
| **total** | **1,317** | |
<!-- refusal-summary:end -->
