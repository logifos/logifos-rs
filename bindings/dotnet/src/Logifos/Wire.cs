using System.Text.Json.Serialization;

namespace Logifos;

/// <summary>
/// Pins the Formula model contract a formula is encoded against: its origin,
/// revision, schema path and hash.
/// </summary>
public sealed class ContractIdentity
{
    [JsonPropertyName("origin")]
    public string Origin { get; set; } = string.Empty;

    [JsonPropertyName("revision")]
    public string Revision { get; set; } = string.Empty;

    [JsonPropertyName("schema_path")]
    public string SchemaPath { get; set; } = string.Empty;

    [JsonPropertyName("sha256")]
    public string Sha256 { get; set; } = string.Empty;
}

/// <summary>The effective limits block the engine negotiates.</summary>
public sealed class Limits
{
    [JsonPropertyName("request_bytes")]
    public int RequestBytes { get; set; }

    [JsonPropertyName("json_depth")]
    public int JsonDepth { get; set; }

    [JsonPropertyName("source_bytes")]
    public int SourceBytes { get; set; }

    [JsonPropertyName("tree_nodes")]
    public int TreeNodes { get; set; }

    [JsonPropertyName("tree_depth")]
    public int TreeDepth { get; set; }

    [JsonPropertyName("font_count")]
    public int FontCount { get; set; }

    [JsonPropertyName("font_bytes")]
    public int FontBytes { get; set; }

    [JsonPropertyName("total_font_bytes")]
    public int TotalFontBytes { get; set; }

    [JsonPropertyName("response_bytes")]
    public int ResponseBytes { get; set; }

    [JsonPropertyName("glyphs")]
    public int Glyphs { get; set; }

    [JsonPropertyName("batch_items")]
    public int BatchItems { get; set; }
}

/// <summary>The negotiate result: what the loaded engine implements.</summary>
public sealed class Capabilities
{
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("abi_versions")]
    public uint[] AbiVersions { get; set; } = [];

    [JsonPropertyName("schema_versions")]
    public uint[] SchemaVersions { get; set; } = [];

    [JsonPropertyName("implemented_operations")]
    public string[] ImplementedOperations { get; set; } = [];

    [JsonPropertyName("outputs")]
    public string[] Outputs { get; set; } = [];

    [JsonPropertyName("formula_contract")]
    public ContractIdentity FormulaContract { get; set; } = new();

    [JsonPropertyName("syntax_contract")]
    public System.Text.Json.Nodes.JsonNode? SyntaxContract { get; set; }

    [JsonPropertyName("limits")]
    public Limits Limits { get; set; } = new();
}

/// <summary>
/// The parse result: the Formula wire model and the contract it was encoded
/// against, which a render request must assert unchanged.
/// </summary>
public sealed class ParsedFormula
{
    [JsonPropertyName("model")]
    public System.Text.Json.Nodes.JsonNode? Model { get; set; }

    [JsonPropertyName("formula_contract")]
    public ContractIdentity FormulaContract { get; set; } = new();
}

/// <summary>One face the layout drew on: its id, the proven SHA-256 of its bytes and the face index within a collection.</summary>
public sealed class ReceiptFont
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("sha256")]
    public string Sha256 { get; set; } = string.Empty;

    [JsonPropertyName("face_index")]
    public uint FaceIndex { get; set; }
}

/// <summary>
/// Names what produced a render: the SVG's SHA-256 over its UTF-8 bytes, the
/// engine version, the faces drawn on in fallback order and the formula
/// contract the formula was encoded against.
/// </summary>
public sealed class Receipt
{
    [JsonPropertyName("svg_sha256")]
    public string SvgSha256 { get; set; } = string.Empty;

    [JsonPropertyName("engine_version")]
    public string EngineVersion { get; set; } = string.Empty;

    [JsonPropertyName("fonts")]
    public ReceiptFont[] Fonts { get; set; } = [];

    [JsonPropertyName("formula_contract")]
    public ContractIdentity FormulaContract { get; set; } = new();
}

/// <summary>The render result: the deterministic SVG document and the receipt that names what produced it.</summary>
public sealed class SvgResult
{
    [JsonPropertyName("svg")]
    public string Svg { get; set; } = string.Empty;

    [JsonPropertyName("receipt")]
    public Receipt Receipt { get; set; } = new();
}

/// <summary>The engine's typed refusal: code, JSON path, stage and message.</summary>
public sealed class Refusal
{
    [JsonPropertyName("code")]
    public string Code { get; set; } = string.Empty;

    [JsonPropertyName("message")]
    public string Message { get; set; } = string.Empty;

    [JsonPropertyName("path")]
    public string Path { get; set; } = string.Empty;

    [JsonPropertyName("stage")]
    public string Stage { get; set; } = string.Empty;
}

/// <summary>
/// One caller-supplied face: the bytes, an id matching the wire's font id
/// pattern, and the face index within a collection.
/// </summary>
public sealed class Font
{
    public required string Id { get; init; }

    public required byte[] Bytes { get; init; }

    public uint FaceIndex { get; init; }
}

/// <summary>One item of a batch request: a parse or a render.</summary>
public sealed class BatchItem
{
    public required string Op { get; init; }

    public string? Format { get; init; }

    public string? Source { get; init; }

    public System.Text.Json.Nodes.JsonNode? Formula { get; init; }

    public ContractIdentity? FormulaContract { get; init; }

    public string? Output { get; init; }

    /// <summary>A batch parse item for a MathML source.</summary>
    public static BatchItem ParseItem(string mathml) =>
        new() { Op = "parse", Format = "mathml", Source = mathml };

    /// <summary>A batch parse item for a LaTeX source.</summary>
    public static BatchItem ParseLatexItem(string latex) =>
        new() { Op = "parse", Format = "latex", Source = latex };

    /// <summary>A batch render item for a Formula wire model under its contract.</summary>
    public static BatchItem RenderItem(System.Text.Json.Nodes.JsonNode formula, ContractIdentity contract) =>
        new() { Op = "render", Formula = formula, FormulaContract = contract, Output = "svg" };
}

/// <summary>
/// One batch item's outcome: OK with Result holding the raw result object (a
/// parse's {model, formula_contract} or a render's {svg, receipt}), or a typed
/// refusal.
/// </summary>
public sealed class BatchOutcome
{
    public bool Ok { get; init; }

    public System.Text.Json.Nodes.JsonNode? Result { get; init; }

    public Refusal? Error { get; init; }
}

/// <summary>One outcome per requested item, in request order.</summary>
public sealed class BatchResult
{
    public IReadOnlyList<BatchOutcome> Items { get; init; } = [];
}

/// <summary>
/// The engine refused the request: <see cref="Code"/>, <see cref="Path"/> and
/// <see cref="Stage"/> name the refusal; <see cref="Exception.Message"/> is
/// the engine's bounded message.
/// </summary>
public sealed class RefusalException : Exception
{
    public RefusalException(Refusal refusal)
        : base($"{refusal.Code} at {refusal.Path} ({refusal.Stage}): {refusal.Message}")
    {
        Refusal = refusal;
    }

    public Refusal Refusal { get; }

    public string Code => Refusal.Code;

    public string Path => Refusal.Path;

    public string Stage => Refusal.Stage;
}

/// <summary>A failure below the JSON envelope: the library refused the call itself.</summary>
public sealed class TransportException : Exception
{
    public TransportException(uint status)
        : base($"logifos native transport failed: {Describe(status)} ({status})")
    {
        Status = status;
    }

    public uint Status { get; }

    private static string Describe(uint status) => status switch
    {
        1 => "INVALID_REQUEST",
        2 => "ALLOCATION_FAILED",
        3 => "INTERNAL_ERROR",
        _ => $"STATUS_{status}",
    };
}

/// <summary>
/// The loaded library does not speak ABI 1 and schema 1, or lacks a transport
/// feature this binding requires.
/// </summary>
public sealed class CompatibilityException : Exception
{
    public CompatibilityException(string message)
        : base(message)
    {
    }
}

/// <summary>
/// The library answered something that is not the pinned envelope or the
/// result shape it promised.
/// </summary>
public sealed class ProtocolException : Exception
{
    public ProtocolException(string message)
        : base(message)
    {
    }

    public ProtocolException(string message, Exception inner)
        : base(message, inner)
    {
    }
}
