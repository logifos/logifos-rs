# Migrating from Lasem to Logifos

Lasem is retired: plurimath renders through logifos only, and the `lasem`
gem receives no further releases. This document maps every consumer-facing
surface from lasem-ruby to logifos.

## Why logifos

* One Rust core with Ruby, TypeScript/WASM and Python runtimes over the same
  wire schemas - no GNOME/Cairo/Pango system stack, no native-extension build
  against system libraries.
* Deterministic output: the same MathML, font bytes and options produce
  byte-identical SVGs, on every platform, forever (pins are contracts).
* A conformance corpus with pinned desired renders (logifos-testsuite) and
  reference-corpus grading against MathJax, JEuclid, Lasem, KaTeX and WebKit
  outputs - quality is measured, not claimed.

## Dependency model

| lasem | logifos |
| --- | --- |
| `gem "lasem"` - Ruby native extension built against the Lasem C library, cairo, pango | `gem "logifos"` - Fiddle binding over a portable logifos dylib you supply |
| system font discovery | explicit math fonts per call (OpenType MATH faces such as STIX Two Math or Cambria Math) |
| SVG, PNG, PDF, PostScript | SVG today; PNG rides svgpng as a later slice |

The engine ships bundled: the platform gems vendor the engine cdylib per
platform (cross-gem built, smoke-tested by the release train), so a plain
install renders with no setup. Fonts stay caller-side - the SVG is one test
outcome per font, not a system-dependent accident. `library_path:` still
selects an external engine explicitly when a caller wants to pin the dylib.

## API mapping

### Through plurimath (recommended)

plurimath parses any supported notation and renders through logifos; the
retired `engine: :lasem` default is now `:logifos`.

```ruby
require "plurimath"
require "logifos"

font = Logifos::NativeRuntime.font(id: "stix", bytes: File.binread("STIXTwoMath-Regular.ttf"))
formula = Plurimath::Math.parse("sum_(i=1)^n i^3", :asciimath)
svg = formula.render(
  format: :svg,
  engine: :logifos,
  fonts: [font],
)
```

`Plurimath::Math.render(text, type, format: :svg, ...)` and the
`plurimath render` CLI (`--library-path`, `--font`, or the
`LOGIFOS_LIBRARY_PATH` / `LOGIFOS_FONT` environment variables) share this
path. `format:` accepts `:svg`; raster formats retired with lasem.

### Direct runtime

`Lasem.render(mathml, input: :mathml, output: format, **geometry)` becomes:

```ruby
require "logifos"

runtime = Logifos::NativeRuntime.new
svg = runtime.render_mathml(mathml, fonts: [font], format: :svg)
```

Options map:

| lasem | logifos |
| --- | --- |
| `input:` (always `:mathml` for this path) | the parse op accepts MathML source |
| `output:` (`:svg` survives; `:png`/`:pdf`/`:ps` retire) | `format: :svg` |
| `ppi:`, `zoom:` | `options.font_size_px:` (CSS pixels) |
| `width:`, `height:` | not authored: the layout derives extents from the math |
| `offset_x:`, `offset_y:` | not authored: SVG coordinates are already positioned |

## What refuses, and how

logifos refuses instead of guessing - a typed error names the construct:

* `UnsupportedRenderFormat` / `UnsupportedRenderEngine` - the format or
  engine name is not one the registry knows.
* `RenderingUnavailable` - the logifos gem or dylib is missing; the message
  says exactly what to add.
* `RenderingFailed` - the engine refused: layout errors surface their kind
  (`MISSING_GLYPH` for a face without the glyph, `NOT_IMPLEMENTED` for
  constructs without layout yet, `RESOURCE_LIMIT` for runaway trees).
* `Logifos::EngineError` (direct runtime) - carries `code`, `path`, `stage`
  for programmatic handling.

## Runtimes

The same wire schemas (ABI 1, schema 1) serve every runtime: the Ruby gem,
logifos-ts (WASM through the facade), logifos-python, and the raw FFI for
other hosts. Migrate once; the surface is shared.

## Releases

logifos-ruby tracks the Rust engine's release trains; pins move lockstep
with the engine so desired-render pins stay byte-identical. The lasem gem
is archived and receives nothing further.
