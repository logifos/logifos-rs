# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Release v0.1.29 ([#426](https://github.com/logifos/logifos-rs/pull/426))
- MathJax profile: table rules, percentage widths and canon stylesheet ([#425](https://github.com/logifos/logifos-rs/pull/425))
- MathJax profile: table rules, percentage widths and canon stylesheet ([#425](https://github.com/logifos/logifos-rs/pull/425))
- MathJax profile: row classes, fence stretch limits and line boxes ([#421](https://github.com/logifos/logifos-rs/pull/421))
- Move the conversion boundary to plurimath 0.1.14 (the Typst reader, asciiunits 0.1.6 and unitsdb-rs 0.1.4)
- Add typst as a parse format at the conversion boundary
- MathJax profile: ignore unreadable mfrac attribute spellings on the element (rs#360)
- MathJax profile: fenced-row token walk and mi function-name scripted class (rs#360)
- MathJax profile: script and fraction residuals (rs#360)
- MathJax profile: mfenced attribute defaults, fence classes and spacing (rs#393)
- MathJax profile: token identity, authored spacing and variant residuals (rs#359)
- Move the conversion boundary to plurimath 0.1.13 (presentation attributes and CSS style declarations)
- Line breaking for inline math and the display-overflow policies (rs#286, rs#362)
- MathJax profile: malformed and empty MathML recovery into the merror box (rs#315)
- MathJax profile: integral and sum script/limit placement from the source (rs#313)
- Speech narration follows MathJax ClearSpeak rules; add Euro Braille (rs#364)
- Speech parity with MathJax 4.1.3 (rs#364) in `logifos_model::speech`: ClearSpeak narration and SSML character hints and pause times; the wire `alt_text` options are unchanged
- MathJax profile: mtable attributes, row-relative cell boxes and mlabeledtr labels (rs#358)
- MathJax profile: menclose notation table, filled arrows and mpadded/mphantom residuals (rs#361)
- MathJax profile: visibility, hidden subtrees and MathJax mathsize resolution (rs#314)
- Move the conversion boundary to plurimath 0.1.12 (mspace extents in the MathML model)
- Move the conversion boundary to plurimath 0.1.11 (mfenced default comma separator)
- Apply the mathjax profile's display convention to nested rows and honor mstyle displaystyle (rs#346)
- Move the conversion boundary to plurimath 0.1.10 (rs#326 follow-up: token mathvariant)
- MathJax profile: mtext mathvariant reaches the glyph (Formula::Text); mtext is not a symbol with a synthetic normal variant
- Move the conversion boundary to plurimath 0.1.9 (rs#326)
- MathJax profile: root viewBox is the metrics box (rs#324)
- SVG emission: round coordinates and lengths to thousandths (rs#316)
- MathJax profile: parse writes the source's display convention into the model root (rs#304)
- MathJax profile canon and conformance receipt; glyph reuse under the profile (rs#284, rs#285)
- MathJax profile: design preset with TeX-class row spacing and TeX fractions (rs#284)
- SSML alt text, explorer groups and a verify subcommand
- Keep the accessible name plainer than the SSML: aria-label is the narration
- Add the logifos command line: render and batch over the facade (rs#268)
- Group the glyph layer per Formula node behind design.explorer (rs#266)
- Add Go and .NET bindings over the C ABI (rs#269)
- Emit the speech narration as SSML: alt_text speech-ssml (closes #265)
- Add the render receipt: every SVG names what produced it (closes #267)
- Add the typed logifos::api Rust entry over the JSON boundary (closes #252)
- Remove the dead C-ABI leftovers from the logifos crate and build rlib only (closes #248)
- Refresh the facade README, stale limit comments and crate metadata