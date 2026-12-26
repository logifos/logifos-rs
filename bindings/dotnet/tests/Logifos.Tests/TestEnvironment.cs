using Xunit;

namespace Logifos.Tests;

/// <summary>
/// Locates the built engine library and the grading face the way a consumer
/// would: environment first (CI), the workspace checkout otherwise.
/// </summary>
internal static class TestEnvironment
{
    public static string WorkspaceRoot()
    {
        var directory = new DirectoryInfo(AppContext.BaseDirectory);
        while (directory is not null && !File.Exists(Path.Combine(directory.FullName, "Cargo.toml")))
            directory = directory.Parent;
        return directory?.FullName ?? AppContext.BaseDirectory;
    }

    public static string? FindLibrary()
    {
        var configured = Environment.GetEnvironmentVariable("LOGIFOS_LIBRARY_PATH");
        if (!string.IsNullOrEmpty(configured))
            return configured;
        var root = WorkspaceRoot();
        foreach (var candidate in new[]
        {
            "target/debug/liblogifos_ffi.dylib",
            "target/debug/liblogifos_ffi.so",
            "target/release/liblogifos_ffi.dylib",
            "target/release/liblogifos_ffi.so",
        })
        {
            var full = Path.Combine(root, candidate);
            if (File.Exists(full))
                return full;
        }
        return null;
    }

    public static string? FindFont()
    {
        var configured = Environment.GetEnvironmentVariable("LOGIFOS_TEST_FONT");
        if (!string.IsNullOrEmpty(configured))
            return configured;
        var candidate = Path.Combine(
            WorkspaceRoot(), "corpus", "fonts", "stix-two-math", "STIXTwoMath-Regular.ttf");
        return File.Exists(candidate) ? candidate : null;
    }
}

/// <summary>A fact that skips when no engine library is available.</summary>
public sealed class EngineFactAttribute : FactAttribute
{
    public EngineFactAttribute()
    {
        if (TestEnvironment.FindLibrary() is null)
            Skip = "no engine library: set LOGIFOS_LIBRARY_PATH (cargo build -p logifos-ffi)";
    }
}

/// <summary>A fact that skips when the engine library or the grading font is unavailable.</summary>
public sealed class EngineFontFactAttribute : FactAttribute
{
    public EngineFontFactAttribute()
    {
        if (TestEnvironment.FindLibrary() is null)
            Skip = "no engine library: set LOGIFOS_LIBRARY_PATH (cargo build -p logifos-ffi)";
        else if (TestEnvironment.FindFont() is null)
            Skip = "no grading font: set LOGIFOS_TEST_FONT (scripts/fetch-reference-corpus.sh)";
    }
}
