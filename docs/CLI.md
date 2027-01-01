# The `logifos` command line

Batch conversion with no code: `logifos render` and `logifos batch` drive the
same typed `logifos::api` facade the runtimes use, with the wire's caller
fonts and options and the engine's typed refusals. The crate `logifos-cli`
(`[[bin]] logifos`, `publish = false`) is workspace-only until a distribution
story exists.

## Build

```sh
cargo build --release -p logifos-cli
```

## Render one formula

```sh
logifos render formula.mathml -o formula.svg --font STIXTwoMath-Regular.ttf
logifos render formula.tex --latex -o formula.svg --font STIXTwoMath-Regular.ttf \
  --display block --alt-text speech
```

MathML is the default notation; `--latex` reads the input through plurimath's
conversion boundary. Without `-o` the SVG goes to standard output, without a
trailing newline.

## The render receipt

`--receipt [<file.json>]` writes the receipt the engine returns beside the
SVG: `svg_sha256` (SHA-256 of the SVG document's UTF-8 bytes),
`engine_version`, `fonts` (the faces the layout drew on, in `fallback_order`:
each `{id, sha256, face_index}`) and `formula_contract`. With a path the
receipt goes to that file; without one it goes beside the SVG as
`<output>.receipt.json` (`formula.svg` → `formula.receipt.json`), which needs
`-o`. In `batch`, `--receipt` takes no path and writes `<stem>.receipt.json`
beside each rendered SVG.

```sh
logifos render formula.mathml -o formula.svg --font STIXTwoMath-Regular.ttf --receipt
cat formula.receipt.json
```

## Batch a directory

```sh
logifos batch formulas/ -o out/ --font STIXTwoMath-Regular.ttf [--latex]
```

Every regular file of the directory is converted in file-name order to
`<outdir>/<stem>.svg`; two inputs that would write the same name are a usage
error before anything is written. A file the engine refuses does not stop the
others: its typed refusal goes to standard error and the exit status is 3.

## Verify a document against its receipt

```sh
logifos verify formula.svg formula.receipt.json
```

`verify` recomputes the SHA-256 of the SVG's bytes and compares it with the
receipt's `svg_sha256` (rs#267), checks the receipt's shape — `engine_version`,
`fonts` (each `id`, `sha256`, `face_index`) and `formula_contract` (`origin`,
`revision`, `schema_path`, `sha256`), nothing else — and, on a match, prints
the identity the receipt records: `verified <document>`, `svg_sha256`,
`engine_version`, one `font` line per face and the `formula_contract` line. It
needs no font and executes no engine code, so a consumer of an SVG and its
receipt checks provenance with the binary alone. A document that does not
match exits 4 with both digests on standard error; a receipt that is not the
wire's shape exits 1.

## Flags

| Flag | Meaning |
| --- | --- |
| `-o`, `--output` | The output SVG (render; standard output when absent) or directory (batch; required). |
| `--font <file>` | A caller-supplied face; repeatable, and the order is the engine's `fallback_order`. The wire id is the file's stem sanitised to the font-id pattern (`[A-Za-z][A-Za-z0-9_-]{0,63}`), made unique within the call; the SHA-256 and base64 are computed from the bytes. |
| `--latex` | The inputs are LaTeX (default: MathML). |
| `--display inline\|block` | The wire's `display` option. |
| `--alt-text none\|mathml\|latex\|speech\|speech-ssml` | The wire's `design.alt_text`: the SVG `<desc>` and accessible `aria-label` (absent: neither is emitted). `speech-ssml` writes the SSML document with a `<mark>` per node path into the `<desc>`. |
| `--explorer` | The wire's `design.explorer`: group the glyph layer per Formula node (`<g data-logifos-node="n/…">`, the speech marks' paths) for a keyboard explorer. |
| `--profile mathjax` | The wire's `design.profile`: the MathJax 4 layout preset (`docs/CONFIG.adoc`); a MathML source is read in MathJax's display convention (inline unless the root asks for `display="block"`). |
| `--line-width-px <n>` | The wire's `design.line_breaking.width_px` (positive; rs#286, rs#362): the available line width, which breaks a row at MathJax's break opportunities and stacks the lines. Needs `--profile mathjax`. |
| `--display-overflow <policy>` | The wire's `design.display_overflow` (rs#362): `overflow` (default, natural width), `scale` (shrink the SVG to the width), `truncate` (clip at the width) or `linebreak` (break the row). Needs `--profile mathjax` and `--line-width-px`. |
| `--font-size-px <n>` | The wire's `font_size_px` (positive). |
| `--color <#rrggbb>` | The wire's `color`. |
| `--receipt [<file.json>]` | Render: write the render receipt to `<file.json>`, or beside the SVG as `<output>.receipt.json` when no path is given (needs `-o`). Batch: write `<stem>.receipt.json` beside each rendered SVG (no path). |
| `--help`, `-h` | The usage text. |
| `--version`, `-V` | The crate version. |

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | Rendered, or the document verified against its receipt. |
| 3 | Refused by the engine: the typed `CODE at /path (stage): message` is on standard error (`INVALID_SOURCE`, `MISSING_GLYPH`, `INVALID_FONT`, ...). For a batch, the other files still render. |
| 4 | `verify`: the document does not match its receipt; both digests are on standard error. |
| 1 | Usage or I/O error (unknown flag, missing `--font`, unreadable input, unwritable output, a malformed receipt). The usage text follows a usage error. |

## CI

`.github/workflows/ci.yml`'s `CLI Smoke` job builds the binary, fetches the
grading face the corpus pins (`corpus/fonts.json`, sha256-verified), renders a
fraction with `--alt-text mathml`, checks the SVG and its `<desc>`, checks the
receipt written by `--receipt` against the SVG's SHA-256, refuses a malformed
source with status 3 and `INVALID_SOURCE` on standard error, batches two files
and checks both outputs, renders with `--alt-text speech-ssml --explorer` and
checks the node groups and the SSML `<desc>`, verifies that receipt (status 0),
a changed document (status 4) and a malformed receipt (status 1), and runs
`--help` and `--version`.
