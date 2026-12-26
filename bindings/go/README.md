# logifos Go binding

The Logifos engine through its C ABI (`crates/logifos-ffi`), loaded at run
time with `dlopen`: no compile-time coupling to the engine.

Module `github.com/logifos/logifos-rs/bindings/go`, Go 1.21+. The library is
found by explicit path, `LOGIFOS_LIBRARY_PATH`, or the platform's plain
library name (`liblogifos_ffi.so` / `liblogifos_ffi.dylib` / `logifos_ffi.dll`).

```go
rt, err := logifos.New("")
parsed, err := rt.ParseLatex(`\frac{a}{b}`, nil)
svg, err := rt.Render(parsed.Model, parsed.FormulaContract, "svg",
    logifos.WithFonts(nil, []logifos.Font{{ID: "stix-two-math", Bytes: fontBytes}}))
```

See [docs/BINDINGS.md](../../docs/BINDINGS.md) for the full guide.

```sh
cargo build --locked --release -p logifos-ffi
LOGIFOS_LIBRARY_PATH=$PWD/../../target/release/liblogifos_ffi.so \
LOGIFOS_TEST_FONT=$PWD/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf \
  go test ./...
```
