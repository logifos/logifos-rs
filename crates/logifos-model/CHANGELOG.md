# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Release v0.1.28 ([#422](https://github.com/logifos/logifos-rs/pull/422))
- MathJax profile: row classes, fence stretch limits and line boxes ([#421](https://github.com/logifos/logifos-rs/pull/421))
- MathJax profile: row classes, fence stretch limits and line boxes ([#421](https://github.com/logifos/logifos-rs/pull/421))
- Move the conversion boundary to plurimath 0.1.14 (the Typst reader, asciiunits 0.1.6 and unitsdb-rs 0.1.4)
- MathJax profile: script and fraction residuals (rs#360)
- MathJax profile: mfenced attribute defaults, fence classes and spacing (rs#393)
- Rewrite the rgb/rgba prefix split with the ? operator (clippy question_mark)
- Move logifos-model's logifos-json dependency to dev-dependencies for cargo's unused_dependencies lint
- Decode CSS rgb()/rgba() colours and ignore unmapped colour spellings (rs#402)
- MathJax profile: token identity, authored spacing and variant residuals (rs#359)
- Move the conversion boundary to plurimath 0.1.13 (presentation attributes and CSS style declarations)
- Speech narration follows MathJax ClearSpeak rules; add Euro Braille (rs#364)
- Speech parity with MathJax 4.1.3 (rs#364): ClearSpeak narration rules for fractions, roots, powers, functions, operator names, sets and intervals, integrals, sums and matrices; SSML character hints and SRE pause times; Euro Braille transcription (`speech::braille`)
- MathJax profile: mtable attributes, row-relative cell boxes and mlabeledtr labels (rs#358)
- MathJax profile: menclose notation table, filled arrows and mpadded/mphantom residuals (rs#361)
- MathJax profile: visibility, hidden subtrees and MathJax mathsize resolution (rs#314)
- Decode CSS Color 4 named colours and MathJax's zero mspace extents (rs#369)
- Move the conversion boundary to plurimath 0.1.12 (mspace extents in the MathML model)
- Resolve mspace extents with MathJax's length grammar under the mathjax profile; accept named mathspace lengths (rs#346 follow-up)
- Move the conversion boundary to plurimath 0.1.11 (mfenced default comma separator)
- Apply the mathjax profile's display convention to nested rows and honor mstyle displaystyle (rs#346)
- Move the conversion boundary to plurimath 0.1.10 (rs#326 follow-up: token mathvariant)
- MathJax profile: mtext mathvariant reaches the glyph (Formula::Text); mtext is not a symbol with a synthetic normal variant
- MathJax profile: mpadded extent resolution and placement (rs#301)
- Plurimath 0.1.9 follow-ups: background panel on any content, updated tests and docs
- Move the conversion boundary to plurimath 0.1.9 (rs#326)
- MathJax profile: menclose notation table, extenders and renderers (rs#301)
- MathJax profile: accents and over/under script geometry (rs#300)
- MathJax profile: large-operator axis centring, limit gaps and Overset/Underset wire order (rs#296)
- MathJax profile: TeX script geometry for sub/sup/subsup/multiscripts (rs#295)
- Emit the speech narration as SSML: alt_text speech-ssml (closes #265)
- Refresh the facade README, stale limit comments and crate metadata