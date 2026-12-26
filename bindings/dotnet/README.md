# logifos .NET binding

The Logifos engine through its C ABI (`crates/logifos-ffi`), loaded at run
time with `NativeLibrary`: no compile-time native reference.

`Logifos.sln` (`src/Logifos`, `net8.0`). The library is found by explicit
path, `LOGIFOS_LIBRARY_PATH`, or the platform's plain library name
(`liblogifos_ffi.so` / `liblogifos_ffi.dylib` / `logifos_ffi.dll`).

```csharp
using Logifos;

var runtime = Runtime.Load("");
var parsed = runtime.ParseLatex(@"\frac{a}{b}");
var font = new Font { Id = "stix-two-math", Bytes = File.ReadAllBytes("STIXTwoMath-Regular.ttf") };
var svg = runtime.Render(parsed.Model!, parsed.FormulaContract, "svg", Runtime.WithFonts(null, [font]));
```

See [docs/BINDINGS.md](../../docs/BINDINGS.md) for the full guide.

```sh
cargo build --locked --release -p logifos-ffi
LOGIFOS_LIBRARY_PATH=$PWD/../../target/release/liblogifos_ffi.so \
LOGIFOS_TEST_FONT=$PWD/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf \
  dotnet test Logifos.sln
```
