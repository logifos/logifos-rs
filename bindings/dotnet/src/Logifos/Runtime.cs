using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Logifos;

/// <summary>
/// One loaded engine library bound through its C ABI. All operations speak
/// the versioned JSON facade: ABI 1, schema 1.
/// </summary>
public sealed class Runtime
{
    private static readonly JsonSerializerOptions Serializer = new();

    private readonly EngineLibrary _library;

    /// <summary>The loaded library's path or resolved name.</summary>
    public string Path { get; }

    public uint AbiVersion { get; }

    public uint SchemaVersion { get; }

    public ulong Features { get; }

    public string EngineVersion { get; }

    private Runtime(EngineLibrary library, string path)
    {
        _library = library;
        Path = path;
        AbiVersion = library.AbiVersion;
        SchemaVersion = library.SchemaVersion;
        Features = library.Features;
        EngineVersion = library.EngineVersion;
    }

    /// <summary>
    /// Loads the engine library: the explicit path, else LOGIFOS_LIBRARY_PATH,
    /// else the platform's plain library name through the system loader. The
    /// ABI version, the schema version and the required feature bits are
    /// checked before any request.
    /// </summary>
    public static Runtime Load(string? libraryPath = null)
    {
        var explicitPath = libraryPath ?? Environment.GetEnvironmentVariable("LOGIFOS_LIBRARY_PATH") ?? string.Empty;
        string[] candidates = explicitPath.Length > 0 ? [explicitPath] : DefaultLibraryNames();
        Exception? lastError = null;
        foreach (var candidate in candidates)
        {
            EngineLibrary library;
            try
            {
                library = EngineLibrary.Open(candidate);
            }
            catch (Exception error)
            {
                lastError = error;
                continue;
            }
            var runtime = new Runtime(library, candidate);
            if (runtime.AbiVersion != 1)
                throw new CompatibilityException($"unsupported ABI version: {runtime.AbiVersion}");
            if (runtime.SchemaVersion != 1)
                throw new CompatibilityException($"unsupported schema version: {runtime.SchemaVersion}");
            if ((runtime.Features & FeatureBits.Required) != FeatureBits.Required)
                throw new CompatibilityException($"native library lacks required features: {FeatureBits.Required}");
            return runtime;
        }
        throw new IOException($"logifos: cannot load the native library: {lastError?.Message}", lastError);
    }

    private static string[] DefaultLibraryNames()
    {
        if (OperatingSystem.IsMacOS())
            return ["liblogifos_ffi.dylib", "liblogifos.dylib"];
        if (OperatingSystem.IsWindows())
            return ["logifos_ffi.dll", "logifos.dll"];
        return ["liblogifos_ffi.so", "liblogifos.so"];
    }

    /// <summary>
    /// Sends one v1 request envelope (UTF-8 JSON) and returns the reply
    /// envelope bytes unchanged: OK includes JSON refusals.
    /// </summary>
    public byte[] Exchange(byte[] request) => _library.Exchange(request);

    /// <summary>
    /// Returns a copy of options carrying the wire font resources and, unless
    /// the caller set one, a fallback_order listing the fonts in order.
    /// </summary>
    public static JsonObject WithFonts(JsonObject? options, IEnumerable<Font> fonts)
    {
        var merged = options?.DeepClone() as JsonObject ?? new JsonObject();
        var resources = new JsonArray();
        var ids = new JsonArray();
        foreach (var font in fonts)
        {
            resources.Add(new JsonObject
            {
                ["id"] = font.Id,
                ["sha256"] = Convert.ToHexString(SHA256.HashData(font.Bytes)).ToLowerInvariant(),
                ["bytes_base64"] = Convert.ToBase64String(font.Bytes),
                ["face_index"] = font.FaceIndex,
            });
            ids.Add(font.Id);
        }
        merged["fonts"] = resources;
        if (!merged.ContainsKey("fallback_order"))
            merged["fallback_order"] = ids;
        return merged;
    }

    /// <summary>Asks the engine what it implements under the given limits.</summary>
    public Capabilities Negotiate(JsonObject? options = null)
    {
        var capabilities = Decode<Capabilities>(Send(Envelope("negotiate", options)));
        if (capabilities.Kind != "capabilities")
            throw new ProtocolException($"the negotiate result has kind \"{capabilities.Kind}\", not capabilities");
        return capabilities;
    }

    /// <summary>Converts a MathML source document into the Formula wire model.</summary>
    public ParsedFormula Parse(string mathml, JsonObject? options = null) => ParseSource(mathml, "mathml", options);

    /// <summary>
    /// Converts a LaTeX source document into the Formula wire model through
    /// plurimath's conversion boundary.
    /// </summary>
    public ParsedFormula ParseLatex(string latex, JsonObject? options = null) => ParseSource(latex, "latex", options);

    private ParsedFormula ParseSource(string source, string format, JsonObject? options)
    {
        var request = Envelope("parse", options);
        request["format"] = format;
        request["source"] = source;
        return Decode<ParsedFormula>(Send(request));
    }

    /// <summary>
    /// Lays out a Formula wire model under the contract it was encoded
    /// against. output is the wire output name ("svg").
    /// </summary>
    public SvgResult Render(JsonNode formula, ContractIdentity contract, string output = "svg", JsonObject? options = null)
    {
        var request = Envelope("render", options);
        request["formula"] = formula.DeepClone();
        request["formula_contract"] = JsonSerializer.SerializeToNode(contract, Serializer);
        request["output"] = output;
        return Decode<SvgResult>(Send(request));
    }

    /// <summary>
    /// Renders a MathML source document end to end: the parse's own contract
    /// is the contract the render asserts.
    /// </summary>
    public SvgResult RenderMathML(string mathml, IEnumerable<Font> fonts, JsonObject? options = null)
    {
        var parsed = Parse(mathml);
        return Render(RequireModel(parsed), parsed.FormulaContract, "svg", WithFonts(options, fonts));
    }

    /// <summary>
    /// Renders a LaTeX source document end to end through plurimath's
    /// conversion boundary.
    /// </summary>
    public SvgResult RenderLatex(string latex, IEnumerable<Font> fonts, JsonObject? options = null)
    {
        var parsed = ParseLatex(latex);
        return Render(RequireModel(parsed), parsed.FormulaContract, "svg", WithFonts(options, fonts));
    }

    /// <summary>
    /// Runs parse and render items in one request under one shared options
    /// block: fonts are decoded and hash-verified once for the whole batch.
    /// </summary>
    public BatchResult Batch(IEnumerable<BatchItem> items, JsonObject? options = null)
    {
        var request = Envelope("batch", options);
        var array = new JsonArray();
        foreach (var item in items)
            array.Add(ItemToWire(item));
        request["items"] = array;
        if (Send(request) is not JsonObject result || result["items"] is not JsonArray outcomes)
            throw new ProtocolException("the batch result has no items array");
        var list = new List<BatchOutcome>(outcomes.Count);
        foreach (var node in outcomes)
        {
            if (node is not JsonObject outcome || outcome["ok"] is not JsonValue okValue || !okValue.TryGetValue<bool>(out var ok))
                throw new ProtocolException("a batch outcome has no ok field");
            if (ok)
            {
                if (outcome["result"] is not JsonNode itemResult || outcome.ContainsKey("error"))
                    throw new ProtocolException("an OK batch outcome is malformed");
                list.Add(new BatchOutcome { Ok = true, Result = itemResult.DeepClone() });
            }
            else
            {
                var error = outcome["error"]?.Deserialize<Refusal>(Serializer)
                    ?? throw new ProtocolException("a refused batch outcome carries no error");
                list.Add(new BatchOutcome { Ok = false, Error = error });
            }
        }
        return new BatchResult { Items = list };
    }

    private static JsonNode RequireModel(ParsedFormula parsed) =>
        parsed.Model ?? throw new ProtocolException("the parse result carries no model");

    private static JsonObject ItemToWire(BatchItem item)
    {
        var wire = new JsonObject { ["op"] = item.Op };
        if (item.Format is not null)
            wire["format"] = item.Format;
        if (item.Source is not null)
            wire["source"] = item.Source;
        if (item.Formula is not null)
            wire["formula"] = item.Formula.DeepClone();
        if (item.FormulaContract is not null)
            wire["formula_contract"] = JsonSerializer.SerializeToNode(item.FormulaContract, Serializer);
        if (item.Output is not null)
            wire["output"] = item.Output;
        return wire;
    }

    private static JsonObject Envelope(string operation, JsonObject? options) => new()
    {
        ["abi_version"] = 1,
        ["schema_version"] = 1,
        ["op"] = operation,
        ["options"] = options?.DeepClone() ?? new JsonObject(),
    };

    private JsonNode? Send(JsonObject request)
    {
        var reply = _library.Exchange(JsonSerializer.SerializeToUtf8Bytes(request));
        JsonNode? parsed;
        try
        {
            parsed = JsonNode.Parse(reply);
        }
        catch (JsonException error)
        {
            throw new ProtocolException($"the reply is not a JSON envelope: {error.Message}", error);
        }
        if (parsed is not JsonObject envelope
            || envelope["abi_version"] is not JsonValue abiValue || !abiValue.TryGetValue<uint>(out var abiVersion)
            || envelope["schema_version"] is not JsonValue schemaValue || !schemaValue.TryGetValue<uint>(out var schemaVersion)
            || envelope["ok"] is not JsonValue okValue || !okValue.TryGetValue<bool>(out var ok))
            throw new ProtocolException("the reply is not an abi_version/schema_version/ok envelope");
        if (abiVersion != 1 || schemaVersion != 1)
            throw new ProtocolException($"the reply speaks ABI {abiVersion}, schema {schemaVersion}; this binding speaks ABI 1, schema 1");
        if (!ok)
        {
            var error = envelope["error"]?.Deserialize<Refusal>(Serializer)
                ?? throw new ProtocolException("a refused envelope carries no error");
            throw new RefusalException(error);
        }
        return envelope["result"];
    }

    private static T Decode<T>(JsonNode? result)
    {
        try
        {
            return result.Deserialize<T>(Serializer) ?? throw new ProtocolException("the result is null");
        }
        catch (JsonException error)
        {
            throw new ProtocolException($"the result is malformed: {error.Message}", error);
        }
    }
}
