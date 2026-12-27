package logifos

import (
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
)

// ContractIdentity pins the Formula model contract a formula is encoded
// against: its origin, revision, schema path and hash.
type ContractIdentity struct {
	Origin     string `json:"origin"`
	Revision   string `json:"revision"`
	SchemaPath string `json:"schema_path"`
	SHA256     string `json:"sha256"`
}

// Limits is the effective limits block the engine negotiates.
type Limits struct {
	RequestBytes   int `json:"request_bytes"`
	JSONDepth      int `json:"json_depth"`
	SourceBytes    int `json:"source_bytes"`
	TreeNodes      int `json:"tree_nodes"`
	TreeDepth      int `json:"tree_depth"`
	FontCount      int `json:"font_count"`
	FontBytes      int `json:"font_bytes"`
	TotalFontBytes int `json:"total_font_bytes"`
	ResponseBytes  int `json:"response_bytes"`
	Glyphs         int `json:"glyphs"`
	BatchItems     int `json:"batch_items"`
}

// Capabilities is the negotiate result: what the loaded engine implements.
type Capabilities struct {
	Kind                  string           `json:"kind"`
	ABIVersions           []uint32         `json:"abi_versions"`
	SchemaVersions        []uint32         `json:"schema_versions"`
	ImplementedOperations []string         `json:"implemented_operations"`
	Outputs               []string         `json:"outputs"`
	FormulaContract       ContractIdentity `json:"formula_contract"`
	SyntaxContract        json.RawMessage  `json:"syntax_contract"`
	Limits                Limits           `json:"limits"`
}

// ParsedFormula is the parse result: the Formula wire model and the contract
// it was encoded against, which a render request must assert unchanged.
type ParsedFormula struct {
	Model           json.RawMessage  `json:"model"`
	FormulaContract ContractIdentity `json:"formula_contract"`
}

// ReceiptFont is one face the layout drew on: its id, the proven SHA-256 of
// its bytes and the face index within a collection.
type ReceiptFont struct {
	ID        string `json:"id"`
	SHA256    string `json:"sha256"`
	FaceIndex uint32 `json:"face_index"`
}

// Receipt names what produced a render: the SVG's SHA-256 over its UTF-8
// bytes, the engine version, the faces drawn on in fallback order and the
// formula contract the formula was encoded against.
type Receipt struct {
	SVGSHA256       string           `json:"svg_sha256"`
	EngineVersion   string           `json:"engine_version"`
	Fonts           []ReceiptFont    `json:"fonts"`
	FormulaContract ContractIdentity `json:"formula_contract"`
}

// SvgResult is the render result: the deterministic SVG document and the
// receipt that names what produced it.
type SvgResult struct {
	SVG     string  `json:"svg"`
	Receipt Receipt `json:"receipt"`
}

// Font is one caller-supplied face: the bytes, an id matching the wire's
// font id pattern, and the face index within a collection.
type Font struct {
	ID        string
	Bytes     []byte
	FaceIndex uint32
}

// wire renders the face as the wire's resource: the SHA-256 the engine proves
// the bytes against, the base64 payload, and the face index.
func (f Font) wire() map[string]any {
	sum := sha256.Sum256(f.Bytes)
	return map[string]any{
		"id":           f.ID,
		"sha256":       hex.EncodeToString(sum[:]),
		"bytes_base64": base64.StdEncoding.EncodeToString(f.Bytes),
		"face_index":   f.FaceIndex,
	}
}

// WithFonts returns a copy of options carrying the wire font resources and,
// unless the caller set one, a fallback_order listing the fonts in order.
func WithFonts(options map[string]any, fonts []Font) map[string]any {
	merged := make(map[string]any, len(options)+2)
	for key, value := range options {
		merged[key] = value
	}
	resources := make([]any, 0, len(fonts))
	ids := make([]string, 0, len(fonts))
	for _, font := range fonts {
		resources = append(resources, font.wire())
		ids = append(ids, font.ID)
	}
	merged["fonts"] = resources
	if _, ok := merged["fallback_order"]; !ok {
		merged["fallback_order"] = ids
	}
	return merged
}

func envelope(operation string, options map[string]any) map[string]any {
	if options == nil {
		options = map[string]any{}
	}
	return map[string]any{
		"abi_version":    1,
		"schema_version": 1,
		"op":             operation,
		"options":        options,
	}
}

type wireError struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	Path    string `json:"path"`
	Stage   string `json:"stage"`
}

type wireEnvelope struct {
	ABIVersion    *uint32         `json:"abi_version"`
	SchemaVersion *uint32         `json:"schema_version"`
	OK            *bool           `json:"ok"`
	Result        json.RawMessage `json:"result"`
	Error         *wireError      `json:"error"`
}

// send encodes one request envelope, exchanges it, and either returns a
// *Refusal for a refused envelope or decodes the result into into.
func (r *Runtime) send(request any, into any) error {
	raw, err := json.Marshal(request)
	if err != nil {
		return err
	}
	reply, err := r.lib.exchange(raw)
	if err != nil {
		return err
	}
	var envelope wireEnvelope
	if err := json.Unmarshal(reply, &envelope); err != nil {
		return &ProtocolError{Message: fmt.Sprintf("the reply is not a JSON envelope: %v", err)}
	}
	if envelope.ABIVersion == nil || envelope.SchemaVersion == nil || envelope.OK == nil {
		return &ProtocolError{Message: "the reply is not an abi_version/schema_version/ok envelope"}
	}
	if *envelope.ABIVersion != 1 || *envelope.SchemaVersion != 1 {
		return &ProtocolError{
			Message: fmt.Sprintf("the reply speaks ABI %d, schema %d; this binding speaks ABI 1, schema 1", *envelope.ABIVersion, *envelope.SchemaVersion),
		}
	}
	if !*envelope.OK {
		if envelope.Error == nil {
			return &ProtocolError{Message: "a refused envelope carries no error"}
		}
		return &Refusal{
			Code:    envelope.Error.Code,
			Message: envelope.Error.Message,
			Path:    envelope.Error.Path,
			Stage:   envelope.Error.Stage,
		}
	}
	if into == nil {
		return nil
	}
	if err := json.Unmarshal(envelope.Result, into); err != nil {
		return &ProtocolError{Message: fmt.Sprintf("the result is malformed: %v", err)}
	}
	return nil
}

// Negotiate asks the engine what it implements under the given limits.
func (r *Runtime) Negotiate(options map[string]any) (*Capabilities, error) {
	var capabilities Capabilities
	if err := r.send(envelope("negotiate", options), &capabilities); err != nil {
		return nil, err
	}
	if capabilities.Kind != "capabilities" {
		return nil, &ProtocolError{Message: fmt.Sprintf("the negotiate result has kind %q, not capabilities", capabilities.Kind)}
	}
	return &capabilities, nil
}

// Parse converts a MathML source document into the Formula wire model.
func (r *Runtime) Parse(mathml string, options map[string]any) (*ParsedFormula, error) {
	return r.parse(mathml, "mathml", options)
}

// ParseLatex converts a LaTeX source document into the Formula wire model
// through plurimath's conversion boundary.
func (r *Runtime) ParseLatex(latex string, options map[string]any) (*ParsedFormula, error) {
	return r.parse(latex, "latex", options)
}

func (r *Runtime) parse(source, format string, options map[string]any) (*ParsedFormula, error) {
	request := envelope("parse", options)
	request["format"] = format
	request["source"] = source
	var parsed ParsedFormula
	if err := r.send(request, &parsed); err != nil {
		return nil, err
	}
	return &parsed, nil
}

// Render lays out a Formula wire model under the contract it was encoded
// against. output is the wire output name ("svg"); empty means "svg".
func (r *Runtime) Render(model json.RawMessage, contract ContractIdentity, output string, options map[string]any) (*SvgResult, error) {
	if output == "" {
		output = "svg"
	}
	request := envelope("render", options)
	request["formula"] = model
	request["formula_contract"] = contract
	request["output"] = output
	var result SvgResult
	if err := r.send(request, &result); err != nil {
		return nil, err
	}
	return &result, nil
}

// RenderMathML renders a MathML source document end to end: the parse's own
// contract is the contract the render asserts.
func (r *Runtime) RenderMathML(mathml string, fonts []Font, options map[string]any) (*SvgResult, error) {
	parsed, err := r.Parse(mathml, nil)
	if err != nil {
		return nil, err
	}
	return r.Render(parsed.Model, parsed.FormulaContract, "svg", WithFonts(options, fonts))
}

// RenderLatex renders a LaTeX source document end to end through plurimath's
// conversion boundary.
func (r *Runtime) RenderLatex(latex string, fonts []Font, options map[string]any) (*SvgResult, error) {
	parsed, err := r.ParseLatex(latex, nil)
	if err != nil {
		return nil, err
	}
	return r.Render(parsed.Model, parsed.FormulaContract, "svg", WithFonts(options, fonts))
}

// BatchItem is one item of a batch request: a parse or a render without the
// envelope's version fields. Options (fonts included) come once on the batch.
type BatchItem struct {
	Op              string            `json:"op"`
	Format          string            `json:"format,omitempty"`
	Source          string            `json:"source,omitempty"`
	Formula         json.RawMessage   `json:"formula,omitempty"`
	FormulaContract *ContractIdentity `json:"formula_contract,omitempty"`
	Output          string            `json:"output,omitempty"`
}

// ParseItem builds a batch parse item for a MathML source.
func ParseItem(mathml string) BatchItem {
	return BatchItem{Op: "parse", Format: "mathml", Source: mathml}
}

// ParseLatexItem builds a batch parse item for a LaTeX source.
func ParseLatexItem(latex string) BatchItem {
	return BatchItem{Op: "parse", Format: "latex", Source: latex}
}

// RenderItem builds a batch render item for a Formula wire model under the
// contract it was encoded against.
func RenderItem(model json.RawMessage, contract ContractIdentity) BatchItem {
	c := contract
	return BatchItem{Op: "render", Formula: model, FormulaContract: &c, Output: "svg"}
}

// BatchOutcome is one batch item's outcome: OK with Result holding the raw
// result object (a parse's {model, formula_contract} or a render's {svg,
// receipt}), or a typed refusal in Error.
type BatchOutcome struct {
	OK     bool
	Result json.RawMessage
	Error  *Refusal
}

// BatchResult holds one outcome per requested item, in request order.
type BatchResult struct {
	Items []BatchOutcome
}

type wireBatchOutcome struct {
	OK     *bool           `json:"ok"`
	Result json.RawMessage `json:"result"`
	Error  *wireError      `json:"error"`
}

type wireBatchResult struct {
	Items []wireBatchOutcome `json:"items"`
}

// Batch runs parse and render items in one request under one shared options
// block: fonts are decoded and hash-verified once for the whole batch.
func (r *Runtime) Batch(items []BatchItem, options map[string]any) (*BatchResult, error) {
	request := envelope("batch", options)
	if items == nil {
		items = []BatchItem{}
	}
	request["items"] = items
	var raw wireBatchResult
	if err := r.send(request, &raw); err != nil {
		return nil, err
	}
	result := &BatchResult{Items: make([]BatchOutcome, 0, len(raw.Items))}
	for _, item := range raw.Items {
		if item.OK == nil {
			return nil, &ProtocolError{Message: "a batch outcome has no ok field"}
		}
		if *item.OK {
			if len(item.Result) == 0 || item.Error != nil {
				return nil, &ProtocolError{Message: "an OK batch outcome is malformed"}
			}
			result.Items = append(result.Items, BatchOutcome{OK: true, Result: item.Result})
			continue
		}
		if item.Error == nil {
			return nil, &ProtocolError{Message: "a refused batch outcome carries no error"}
		}
		result.Items = append(result.Items, BatchOutcome{Error: &Refusal{
			Code:    item.Error.Code,
			Message: item.Error.Message,
			Path:    item.Error.Path,
			Stage:   item.Error.Stage,
		}})
	}
	return result, nil
}
