using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Xunit;

namespace Logifos.Tests;

public class RuntimeTests
{
    private const string SampleMathML = "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>";

    private static Runtime LoadRuntime()
    {
        var path = TestEnvironment.FindLibrary()
            ?? throw new InvalidOperationException("no engine library: set LOGIFOS_LIBRARY_PATH");
        return Runtime.Load(path);
    }

    private static Font LoadFont()
    {
        var path = TestEnvironment.FindFont()
            ?? throw new InvalidOperationException("no grading font: set LOGIFOS_TEST_FONT");
        return new Font { Id = "stix-two-math", Bytes = File.ReadAllBytes(path) };
    }

    [EngineFact]
    public void RuntimeQueriesAndCompatibility()
    {
        var runtime = LoadRuntime();
        Assert.Equal(1u, runtime.AbiVersion);
        Assert.Equal(1u, runtime.SchemaVersion);
        const ulong required = FeatureBits.BufferV1 | FeatureBits.JsonV1 | FeatureBits.Render;
        Assert.Equal(required, runtime.Features & required);
        Assert.False(string.IsNullOrEmpty(runtime.EngineVersion));
        Assert.False(string.IsNullOrEmpty(runtime.Path));
        Assert.Throws<IOException>(() => Runtime.Load("/nonexistent/logifos/library"));
    }

    [EngineFact]
    public void NegotiateDescribesTheEngine()
    {
        var runtime = LoadRuntime();
        var capabilities = runtime.Negotiate();
        Assert.Equal("capabilities", capabilities.Kind);
        Assert.Equal([1u], capabilities.AbiVersions);
        Assert.Equal([1u], capabilities.SchemaVersions);
        foreach (var operation in new[] { "negotiate", "parse", "render", "batch" })
            Assert.Contains(operation, capabilities.ImplementedOperations);
        Assert.Equal(["svg"], capabilities.Outputs);
        Assert.Equal(64, capabilities.FormulaContract.Sha256.Length);
        Assert.Equal(1024, capabilities.Limits.BatchItems);
        Assert.Equal(65536, capabilities.Limits.SourceBytes);
    }

    [EngineFontFact]
    public void ParseAndRenderMathMLDeterministically()
    {
        var runtime = LoadRuntime();
        var font = LoadFont();
        var parsed = runtime.Parse(SampleMathML);
        Assert.NotNull(parsed.Model);
        var model = parsed.Model!.AsObject();
        Assert.Equal("Math::Formula", (string?)model["class"]);
        Assert.NotEmpty(parsed.FormulaContract.Sha256);
        Assert.NotEmpty(parsed.FormulaContract.Revision);

        var options = Runtime.WithFonts(null, [font]);
        var first = runtime.Render(parsed.Model, parsed.FormulaContract, "svg", options);
        Assert.StartsWith("<svg xmlns=\"http://www.w3.org/2000/svg\"", first.Svg);
        Assert.Contains("<path", first.Svg);
        var sum = System.Security.Cryptography.SHA256.HashData(Encoding.UTF8.GetBytes(first.Svg));
        Assert.Equal(Convert.ToHexString(sum).ToLowerInvariant(), first.Receipt.SvgSha256);
        Assert.NotEmpty(first.Receipt.EngineVersion);
        Assert.Equal(parsed.FormulaContract.Sha256, first.Receipt.FormulaContract.Sha256);
        var face = Assert.Single(first.Receipt.Fonts);
        Assert.Equal(font.Id, face.Id);
        Assert.NotEmpty(face.Sha256);

        var second = runtime.Render(parsed.Model, parsed.FormulaContract, options: options);
        Assert.Equal(first.Svg, second.Svg);

        var endToEnd = runtime.RenderMathML(SampleMathML, [font]);
        Assert.Equal(first.Svg, endToEnd.Svg);
    }

    [EngineFontFact]
    public void ParseAndRenderLatex()
    {
        var runtime = LoadRuntime();
        var font = LoadFont();
        var parsed = runtime.ParseLatex(@"\frac{a}{b}");
        Assert.NotNull(parsed.Model);
        Assert.NotEmpty(parsed.FormulaContract.Sha256);

        var rendered = runtime.RenderLatex(@"\frac{a}{b}", [font]);
        Assert.Contains("<svg", rendered.Svg);
        Assert.Contains("<path", rendered.Svg);
    }

    [EngineFontFact]
    public void RefusalsAreTyped()
    {
        var runtime = LoadRuntime();
        var refusal = Assert.Throws<RefusalException>(() => runtime.Parse("<math>"));
        Assert.Equal("INVALID_SOURCE", refusal.Code);
        Assert.Equal("/source", refusal.Path);
        Assert.Equal("contract", refusal.Stage);
        Assert.NotEmpty(refusal.Message);

        refusal = Assert.Throws<RefusalException>(() => runtime.ParseLatex(@"\frac{a}{"));
        Assert.Equal("INVALID_SOURCE", refusal.Code);

        var parsed = runtime.Parse(SampleMathML);
        refusal = Assert.Throws<RefusalException>(() =>
            runtime.Render(parsed.Model!, parsed.FormulaContract, "svg", null));
        Assert.Equal("MISSING_FONT", refusal.Code);
        Assert.Equal("/options/fonts", refusal.Path);

        var font = LoadFont();
        refusal = Assert.Throws<RefusalException>(() =>
            runtime.Render(parsed.Model!, parsed.FormulaContract, "png", Runtime.WithFonts(null, [font])));
        Assert.Equal("UNSUPPORTED_OUTPUT", refusal.Code);
        Assert.Equal("/output", refusal.Path);
    }

    [EngineFact]
    public void WithFontsDefaultsAndPreservesFallbackOrder()
    {
        var font = new Font { Id = "face", Bytes = Encoding.UTF8.GetBytes("not a real font") };
        var given = new JsonObject { ["display"] = "block" };
        var withFonts = Runtime.WithFonts(given, [font]);
        Assert.False(given.ContainsKey("fonts"));
        Assert.Equal("block", (string?)withFonts["display"]);
        var order = withFonts["fallback_order"]!.AsArray();
        Assert.Single(order);
        Assert.Equal("face", (string?)order[0]);
        var resource = withFonts["fonts"]!.AsArray()[0]!.AsObject();
        Assert.Equal("face", (string?)resource["id"]);
        Assert.Equal(64, ((string?)resource["sha256"])!.Length);
        Assert.NotEmpty(resource["bytes_base64"]!.GetValue<string>());
        Assert.Equal(0u, resource["face_index"]!.GetValue<uint>());

        var chosen = Runtime.WithFonts(new JsonObject { ["fallback_order"] = new JsonArray("other") }, [font]);
        Assert.Equal("other", (string?)chosen["fallback_order"]!.AsArray()[0]);
    }

    [EngineFontFact]
    public void BatchOutcomesInOrder()
    {
        var runtime = LoadRuntime();
        var font = LoadFont();
        var parsed = runtime.Parse(SampleMathML);
        var items = new[]
        {
            BatchItem.ParseItem("<math><mi>y</mi></math>"),
            BatchItem.ParseItem("<math>"),
            BatchItem.RenderItem(parsed.Model!, parsed.FormulaContract),
            BatchItem.ParseLatexItem(@"x^{2}"),
        };
        var result = runtime.Batch(items, Runtime.WithFonts(null, [font]));
        Assert.Equal(items.Length, result.Items.Count);
        Assert.True(result.Items[0].Ok);
        Assert.Null(result.Items[0].Error);
        var parsedOutcome = result.Items[0].Result!.Deserialize<ParsedFormula>();
        Assert.NotNull(parsedOutcome!.Model);

        Assert.False(result.Items[1].Ok);
        Assert.Null(result.Items[1].Result);
        Assert.Equal("INVALID_SOURCE", result.Items[1].Error!.Code);

        Assert.True(result.Items[2].Ok);
        var renderOutcome = result.Items[2].Result!.Deserialize<SvgResult>();
        Assert.Contains("<svg", renderOutcome!.Svg);
        Assert.NotEmpty(renderOutcome.Receipt.SvgSha256);
        Assert.Single(renderOutcome.Receipt.Fonts);

        Assert.True(result.Items[3].Ok);

        // Without fonts the render item refuses alone; the parse items still pass.
        var fontless = runtime.Batch(items[..3], null);
        Assert.True(fontless.Items[0].Ok);
        Assert.False(fontless.Items[1].Ok);
        Assert.False(fontless.Items[2].Ok);
        Assert.Equal("MISSING_FONT", fontless.Items[2].Error!.Code);
    }

    [EngineFact]
    public void ExchangeReturnsTheRawEnvelope()
    {
        var runtime = LoadRuntime();
        var request = Encoding.UTF8.GetBytes(
            "{\"abi_version\":1,\"schema_version\":1,\"op\":\"negotiate\",\"options\":{}}");
        var envelope = JsonNode.Parse(runtime.Exchange(request))!.AsObject();
        Assert.True((bool)envelope["ok"]!);

        foreach (var malformed in new[] { Encoding.UTF8.GetBytes("{"), [] })
        {
            var reply = runtime.Exchange(malformed);
            Assert.Contains("INVALID_JSON", Encoding.UTF8.GetString(reply));
        }
    }
}
