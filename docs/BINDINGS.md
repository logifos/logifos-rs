# Bindings: Go and .NET

Two more typed clients of the engine's C ABI (`crates/logifos-ffi/include/logifos.h`),
alongside the Ruby ffi tier and the Python ctypes tier. Neither links the
engine at compile time: the library is loaded at run time by path, its
versions and feature bits are checked before the first request, and every
operation speaks the same versioned JSON facade (ABI 1, schema 1) the runtimes
speak.

| Directory | Module / project | Loading |
| --- | --- | --- |
| `bindings/go` | `github.com/logifos/logifos-rs/bindings/go` (Go 1.21+) | cgo `dlopen` |
| `bindings/dotnet` | `Logifos.sln` (`net8.0`) | `NativeLibrary.TryLoad` |

## Go

```go
package main

import (
	"fmt"
	"os"

	logifos "github.com/logifos/logifos-rs/bindings/go"
)

func main() {
	rt, err := logifos.New("/abs/path/liblogifos_ffi.so") // or LOGIFOS_LIBRARY_PATH, or the plain library name
	if err != nil {
		panic(err)
	}
	parsed, err := rt.ParseLatex(`\frac{a}{b}`, nil)
	if err != nil {
		panic(err)
	}
	fontBytes, err := os.ReadFile("STIXTwoMath-Regular.ttf")
	if err != nil {
		panic(err)
	}
	font := logifos.Font{ID: "stix-two-math", Bytes: fontBytes}
	svg, err := rt.Render(parsed.Model, parsed.FormulaContract, "svg", logifos.WithFonts(nil, []logifos.Font{font}))
	if err != nil {
		panic(err)
	}
	fmt.Println(svg.SVG)
}
```

A refusal is a `*logifos.Refusal` carrying `Code`, `Message`, `Path` and
`Stage`; use `errors.As`. `*logifos.TransportError` is a failure below the
envelope (the library refused the call itself), `*logifos.CompatibilityError`
an unsupported ABI, schema or feature set, and `*logifos.ProtocolError` a
reply that is not the pinned envelope.

## .NET

```csharp
using Logifos;

var runtime = Runtime.Load("/abs/path/liblogifos_ffi.so"); // or LOGIFOS_LIBRARY_PATH, or the plain library name
var parsed = runtime.ParseLatex(@"\frac{a}{b}");
var font = new Font { Id = "stix-two-math", Bytes = File.ReadAllBytes("STIXTwoMath-Regular.ttf") };
var svg = runtime.Render(parsed.Model!, parsed.FormulaContract, "svg", Runtime.WithFonts(null, [font]));
Console.WriteLine(svg.Svg);
```

A refusal throws `RefusalException` (`Code`, `Path`, `Stage`, `Message`);
`TransportException` (`Status`), `CompatibilityException` and
`ProtocolException` mirror the Go errors.

## What both bindings do

- On load: `logifos_abi_version`, `logifos_schema_version`, `logifos_features`
  and `logifos_engine_version` are queried; ABI other than 1, schema other
  than 1, or a missing required feature bit (`FEATURE_BUFFER_V1 |
  FEATURE_JSON_V1`) is a compatibility error.
- `Exchange` sends one v1 request envelope (UTF-8 JSON) and returns the reply
  envelope bytes unchanged; an OK reply includes JSON refusals. Replies are
  copied out and freed through the same loaded library's
  `logifos_buffer_free_v1`.
- Typed operations: `Negotiate`, `Parse`, `ParseLatex`, `Render`,
  `RenderMathML`, `RenderLatex` and `Batch`. Each batch item answers in
  request order — an OK result, or a typed refusal (`BatchOutcome.Error`)
  without failing its siblings.
- `WithFonts` (Go: `logifos.WithFonts`, .NET: `Runtime.WithFonts`) computes
  each face's SHA-256 and base64 from the bytes and defaults `fallback_order`
  to the font ids — the engine refuses a font set without a `fallback_order`
  (`INVALID_FONT` at `/options/fallback_order`). Options maps are never
  mutated.
- The render calls assert the parse's own `formula_contract`, so caller and
  artifact always agree.
- Every render result carries its receipt beside the `svg` (rs#267):
  `svg_sha256` over the document's UTF-8 bytes, `engine_version`, the faces
  drawn on in fallback order with their proven hashes, and the
  `formula_contract`. Both bindings type it as `SvgResult.Receipt`
  (`Receipt`, `ReceiptFont`); a batch render outcome carries the same two
  keys.

## Testing

```sh
cargo build --locked --release -p logifos-ffi

# Go
cd bindings/go
LOGIFOS_LIBRARY_PATH=$PWD/../../target/release/liblogifos_ffi.so \
LOGIFOS_TEST_FONT=$PWD/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf \
  go test ./...

# .NET
cd bindings/dotnet
LOGIFOS_LIBRARY_PATH=$PWD/../../target/release/liblogifos_ffi.so \
LOGIFOS_TEST_FONT=$PWD/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf \
  dotnet test Logifos.sln
```

`LOGIFOS_LIBRARY_PATH` names the engine cdylib (`.so`, `.dylib`); without it
the tests fall back to the workspace's `target/` build. `LOGIFOS_TEST_FONT`
names the grading face; without it the rendering tests skip. The grading font
is fetched by `scripts/fetch-reference-corpus.sh` (or from the pinned
google/fonts revision in `corpus/fonts.json`).

CI runs both suites on Linux and macOS in `.github/workflows/bindings.yml`:
the workflow builds `logifos-ffi --release`, fetches the pinned grading face
and verifies its SHA-256, then runs `go vet`/`go test` and `dotnet test`
against the built cdylib.
