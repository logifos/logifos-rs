package logifos

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"os"
	"strings"
	"testing"
)

const sampleMathML = "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>"

// testRuntime loads the engine the way a consumer would: LOGIFOS_LIBRARY_PATH
// in CI, or the workspace's own debug build when run from a checkout.
func testRuntime(t *testing.T) *Runtime {
	t.Helper()
	path := os.Getenv("LOGIFOS_LIBRARY_PATH")
	if path == "" {
		for _, candidate := range []string{
			"../../target/debug/liblogifos_ffi.dylib",
			"../../target/debug/liblogifos_ffi.so",
			"../../target/release/liblogifos_ffi.dylib",
			"../../target/release/liblogifos_ffi.so",
		} {
			if _, err := os.Stat(candidate); err == nil {
				path = candidate
				break
			}
		}
	}
	if path == "" {
		t.Skip("no engine library: set LOGIFOS_LIBRARY_PATH (cargo build -p logifos-ffi)")
	}
	runtime, err := New(path)
	if err != nil {
		t.Fatalf("New(%q): %v", path, err)
	}
	return runtime
}

// testFont reads the grading face: LOGIFOS_TEST_FONT in CI, or the fetched
// corpus face locally.
func testFont(t *testing.T) Font {
	t.Helper()
	path := os.Getenv("LOGIFOS_TEST_FONT")
	if path == "" {
		path = "../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf"
	}
	bytes, err := os.ReadFile(path)
	if err != nil {
		t.Skipf("no grading font (set LOGIFOS_TEST_FONT): %v", err)
	}
	return Font{ID: "stix-two-math", Bytes: bytes}
}

func refusalFrom(t *testing.T, err error) *Refusal {
	t.Helper()
	var refusal *Refusal
	if !errors.As(err, &refusal) {
		t.Fatalf("expected a typed *Refusal, got %T: %v", err, err)
	}
	return refusal
}

func TestRuntimeQueriesAndCompatibility(t *testing.T) {
	runtime := testRuntime(t)
	if runtime.ABI != 1 {
		t.Errorf("ABI = %d, want 1", runtime.ABI)
	}
	if runtime.Schema != 1 {
		t.Errorf("Schema = %d, want 1", runtime.Schema)
	}
	const required = FeatureBufferV1 | FeatureJSONV1 | FeatureRender
	if runtime.Features&required != required {
		t.Errorf("Features = %d, want all of %d", runtime.Features, required)
	}
	if runtime.EngineVersion == "" {
		t.Error("EngineVersion is empty")
	}
	if runtime.Path() == "" {
		t.Error("Path is empty")
	}
	if _, err := New("/nonexistent/logifos/library"); err == nil {
		t.Error("New on a missing library succeeded")
	}
}

func TestNegotiateDescribesTheEngine(t *testing.T) {
	runtime := testRuntime(t)
	capabilities, err := runtime.Negotiate(nil)
	if err != nil {
		t.Fatalf("Negotiate: %v", err)
	}
	if capabilities.Kind != "capabilities" {
		t.Errorf("Kind = %q", capabilities.Kind)
	}
	if len(capabilities.ABIVersions) != 1 || capabilities.ABIVersions[0] != 1 {
		t.Errorf("ABIVersions = %v", capabilities.ABIVersions)
	}
	if len(capabilities.SchemaVersions) != 1 || capabilities.SchemaVersions[0] != 1 {
		t.Errorf("SchemaVersions = %v", capabilities.SchemaVersions)
	}
	for _, operation := range []string{"negotiate", "parse", "render", "batch"} {
		found := false
		for _, implemented := range capabilities.ImplementedOperations {
			if implemented == operation {
				found = true
			}
		}
		if !found {
			t.Errorf("ImplementedOperations lacks %q: %v", operation, capabilities.ImplementedOperations)
		}
	}
	if len(capabilities.Outputs) != 1 || capabilities.Outputs[0] != "svg" {
		t.Errorf("Outputs = %v", capabilities.Outputs)
	}
	if len(capabilities.FormulaContract.SHA256) != 64 {
		t.Errorf("FormulaContract.SHA256 = %q", capabilities.FormulaContract.SHA256)
	}
	if capabilities.Limits.BatchItems != 1024 {
		t.Errorf("Limits.BatchItems = %d, want 1024", capabilities.Limits.BatchItems)
	}
	if capabilities.Limits.SourceBytes != 65536 {
		t.Errorf("Limits.SourceBytes = %d, want 65536", capabilities.Limits.SourceBytes)
	}
}

func TestParseAndRenderMathMLDeterministically(t *testing.T) {
	runtime := testRuntime(t)
	font := testFont(t)
	parsed, err := runtime.Parse(sampleMathML, nil)
	if err != nil {
		t.Fatalf("Parse: %v", err)
	}
	if len(parsed.Model) == 0 {
		t.Fatal("Parse returned an empty model")
	}
	var model map[string]any
	if err := json.Unmarshal(parsed.Model, &model); err != nil {
		t.Fatalf("the model is not a JSON object: %v", err)
	}
	if model["class"] != "Math::Formula" {
		t.Errorf("model class = %v, want Math::Formula", model["class"])
	}
	if parsed.FormulaContract.SHA256 == "" || parsed.FormulaContract.Revision == "" {
		t.Errorf("formula_contract is incomplete: %+v", parsed.FormulaContract)
	}
	options := WithFonts(nil, []Font{font})
	first, err := runtime.Render(parsed.Model, parsed.FormulaContract, "svg", options)
	if err != nil {
		t.Fatalf("Render: %v", err)
	}
	if !strings.HasPrefix(first.SVG, `<svg xmlns="http://www.w3.org/2000/svg"`) {
		t.Errorf("SVG does not open with the SVG namespace: %.80q", first.SVG)
	}
	if !strings.Contains(first.SVG, "<path") {
		t.Error("SVG has no glyph paths")
	}
	sum := sha256.Sum256([]byte(first.SVG))
	if first.Receipt.SVGSHA256 != hex.EncodeToString(sum[:]) {
		t.Errorf("receipt svg_sha256 = %q, want the document's SHA-256", first.Receipt.SVGSHA256)
	}
	if first.Receipt.EngineVersion == "" || first.Receipt.FormulaContract.SHA256 != parsed.FormulaContract.SHA256 {
		t.Errorf("receipt is incomplete: %+v", first.Receipt)
	}
	if len(first.Receipt.Fonts) != 1 || first.Receipt.Fonts[0].ID != font.ID || first.Receipt.Fonts[0].SHA256 == "" {
		t.Errorf("receipt fonts = %+v", first.Receipt.Fonts)
	}
	second, err := runtime.Render(parsed.Model, parsed.FormulaContract, "", options)
	if err != nil {
		t.Fatalf("second Render: %v", err)
	}
	if first.SVG != second.SVG {
		t.Error("two renders of the same formula differ: the emission must be byte-stable")
	}
	endToEnd, err := runtime.RenderMathML(sampleMathML, []Font{font}, nil)
	if err != nil {
		t.Fatalf("RenderMathML: %v", err)
	}
	if endToEnd.SVG != first.SVG {
		t.Error("RenderMathML differs from parse then render")
	}
}

func TestParseAndRenderLatex(t *testing.T) {
	runtime := testRuntime(t)
	font := testFont(t)
	parsed, err := runtime.ParseLatex(`\frac{a}{b}`, nil)
	if err != nil {
		t.Fatalf("ParseLatex: %v", err)
	}
	if len(parsed.Model) == 0 {
		t.Fatal("ParseLatex returned an empty model")
	}
	rendered, err := runtime.RenderLatex(`\frac{a}{b}`, []Font{font}, nil)
	if err != nil {
		t.Fatalf("RenderLatex: %v", err)
	}
	if !strings.Contains(rendered.SVG, "<svg") || !strings.Contains(rendered.SVG, "<path") {
		t.Errorf("RenderLatex returned a non-SVG: %.80q", rendered.SVG)
	}
}

func TestRefusalsAreTyped(t *testing.T) {
	runtime := testRuntime(t)
	_, err := runtime.Parse("<math>", nil)
	refusal := refusalFrom(t, err)
	if refusal.Code != "INVALID_SOURCE" || refusal.Path != "/source" || refusal.Stage != "contract" {
		t.Errorf("bad source refusal = %+v", refusal)
	}
	if refusal.Message == "" {
		t.Error("a refusal carries no message")
	}
	_, err = runtime.ParseLatex(`\frac{a}{`, nil)
	refusal = refusalFrom(t, err)
	if refusal.Code != "INVALID_SOURCE" {
		t.Errorf("bad LaTeX refusal = %+v", refusal)
	}

	parsed, err := runtime.Parse(sampleMathML, nil)
	if err != nil {
		t.Fatalf("Parse: %v", err)
	}
	_, err = runtime.Render(parsed.Model, parsed.FormulaContract, "svg", nil)
	refusal = refusalFrom(t, err)
	if refusal.Code != "MISSING_FONT" || refusal.Path != "/options/fonts" {
		t.Errorf("fontless render refusal = %+v", refusal)
	}

	font := testFont(t)
	_, err = runtime.Render(parsed.Model, parsed.FormulaContract, "png", WithFonts(nil, []Font{font}))
	refusal = refusalFrom(t, err)
	if refusal.Code != "UNSUPPORTED_OUTPUT" || refusal.Path != "/output" {
		t.Errorf("PNG refusal = %+v", refusal)
	}
}

func TestWithFontsDefaultsAndPreservesFallbackOrder(t *testing.T) {
	font := Font{ID: "face", Bytes: []byte("not a real font"), FaceIndex: 0}
	given := map[string]any{"display": "block"}
	withFonts := WithFonts(given, []Font{font})
	if _, mutated := given["fonts"]; mutated {
		t.Error("WithFonts mutated the caller's options")
	}
	order, ok := withFonts["fallback_order"].([]string)
	if !ok || len(order) != 1 || order[0] != "face" {
		t.Errorf("fallback_order = %v, want [face]", withFonts["fallback_order"])
	}
	if withFonts["display"] != "block" {
		t.Errorf("display = %v, opted-through options must survive", withFonts["display"])
	}
	resources := withFonts["fonts"].([]any)
	resource := resources[0].(map[string]any)
	if resource["id"] != "face" {
		t.Errorf("font id = %v", resource["id"])
	}
	if len(resource["sha256"].(string)) != 64 {
		t.Errorf("font sha256 = %v", resource["sha256"])
	}
	if resource["bytes_base64"].(string) == "" {
		t.Error("font bytes_base64 is empty")
	}
	if resource["face_index"].(uint32) != 0 {
		t.Errorf("face_index = %v", resource["face_index"])
	}

	chosen := WithFonts(map[string]any{"fallback_order": []string{"other"}}, []Font{font})
	if order, _ := chosen["fallback_order"].([]string); len(order) != 1 || order[0] != "other" {
		t.Errorf("an explicit fallback_order was replaced: %v", chosen["fallback_order"])
	}
}

func TestBatchOutcomesInOrder(t *testing.T) {
	runtime := testRuntime(t)
	font := testFont(t)
	parsed, err := runtime.Parse(sampleMathML, nil)
	if err != nil {
		t.Fatalf("Parse: %v", err)
	}
	items := []BatchItem{
		ParseItem("<math><mi>y</mi></math>"),
		ParseItem("<math>"),
		RenderItem(parsed.Model, parsed.FormulaContract),
		ParseLatexItem(`x^{2}`),
	}
	result, err := runtime.Batch(items, WithFonts(nil, []Font{font}))
	if err != nil {
		t.Fatalf("Batch: %v", err)
	}
	if len(result.Items) != len(items) {
		t.Fatalf("Batch returned %d outcomes for %d items", len(result.Items), len(items))
	}
	if !result.Items[0].OK || result.Items[0].Error != nil {
		t.Errorf("item 0 = %+v, want OK", result.Items[0])
	}
	var parsedOutcome map[string]json.RawMessage
	if err := json.Unmarshal(result.Items[0].Result, &parsedOutcome); err != nil {
		t.Fatalf("item 0 result is not a parse result: %v", err)
	}
	if _, ok := parsedOutcome["model"]; !ok {
		t.Errorf("item 0 result lacks a model: %s", result.Items[0].Result)
	}
	if result.Items[1].OK || result.Items[1].Error == nil {
		t.Errorf("item 1 = %+v, want a refusal", result.Items[1])
	}
	if result.Items[1].Error.Code != "INVALID_SOURCE" {
		t.Errorf("item 1 refusal = %+v", result.Items[1].Error)
	}
	if len(result.Items[1].Result) != 0 {
		t.Errorf("a refused item carries a result: %s", result.Items[1].Result)
	}
	if !result.Items[2].OK {
		t.Errorf("item 2 = %+v, want OK", result.Items[2])
	}
	var renderOutcome SvgResult
	if err := json.Unmarshal(result.Items[2].Result, &renderOutcome); err != nil {
		t.Fatalf("item 2 result is not a render result: %v", err)
	}
	if !strings.Contains(renderOutcome.SVG, "<svg") {
		t.Errorf("item 2 SVG = %.60q", renderOutcome.SVG)
	}
	if renderOutcome.Receipt.SVGSHA256 == "" || len(renderOutcome.Receipt.Fonts) != 1 {
		t.Errorf("item 2 receipt = %+v", renderOutcome.Receipt)
	}
	if !result.Items[3].OK {
		t.Errorf("item 3 = %+v, want OK", result.Items[3])
	}

	// Without fonts the render item refuses alone; the parse items still pass.
	fontless, err := runtime.Batch(items[:3], nil)
	if err != nil {
		t.Fatalf("fontless Batch: %v", err)
	}
	if !fontless.Items[0].OK || fontless.Items[1].OK {
		t.Errorf("fontless parse outcomes = %+v", fontless.Items[:2])
	}
	if fontless.Items[2].OK || fontless.Items[2].Error == nil || fontless.Items[2].Error.Code != "MISSING_FONT" {
		t.Errorf("fontless render outcome = %+v, want MISSING_FONT", fontless.Items[2])
	}
}

func TestExchangeReturnsTheRawEnvelope(t *testing.T) {
	runtime := testRuntime(t)
	reply, err := runtime.Exchange([]byte(`{"abi_version":1,"schema_version":1,"op":"negotiate","options":{}}`))
	if err != nil {
		t.Fatalf("Exchange: %v", err)
	}
	var envelope map[string]any
	if err := json.Unmarshal(reply, &envelope); err != nil {
		t.Fatalf("the reply is not JSON: %v", err)
	}
	if envelope["ok"] != true {
		t.Errorf("negotiate ok = %v", envelope["ok"])
	}
	// A malformed request is a JSON refusal inside a transport-OK reply.
	for _, request := range [][]byte{[]byte("{"), nil} {
		reply, err := runtime.Exchange(request)
		if err != nil {
			t.Fatalf("Exchange on a malformed request failed at the transport: %v", err)
		}
		if !strings.Contains(string(reply), `"INVALID_JSON"`) {
			t.Errorf("malformed request reply = %s", reply)
		}
	}
}
