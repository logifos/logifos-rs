using System.Runtime.InteropServices;

namespace Logifos;

/// <summary>Feature bits logifos_features advertises (logifos.h).</summary>
public static class FeatureBits
{
    /// <summary>The length-delimited request transport.</summary>
    public const ulong BufferV1 = 1;

    /// <summary>The JSON request and reply envelopes.</summary>
    public const ulong JsonV1 = 2;

    /// <summary>MathML-to-SVG rendering.</summary>
    public const ulong Render = 4;

    /// <summary>What this binding's request path relies on.</summary>
    public const ulong Required = BufferV1 | JsonV1;
}

[StructLayout(LayoutKind.Sequential)]
internal struct LogifosBuffer
{
    public IntPtr Ptr;
    public nuint Len;
}

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
internal delegate uint U32Query();

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
internal delegate ulong U64Query();

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
internal delegate IntPtr CstringQuery();

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
internal delegate uint RequestV1(IntPtr input, nuint len, out LogifosBuffer output);

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
internal delegate void BufferFreeV1(LogifosBuffer reply);

/// <summary>
/// The loaded C ABI library: every symbol is resolved from the handle at run
/// time, and each reply is copied out before the same library frees it.
/// </summary>
internal sealed class EngineLibrary
{
    private readonly U32Query _abiVersion;
    private readonly U32Query _schemaVersion;
    private readonly U64Query _features;
    private readonly CstringQuery _engineVersion;
    private readonly RequestV1 _requestV1;
    private readonly BufferFreeV1 _bufferFreeV1;

    public uint AbiVersion => _abiVersion();

    public uint SchemaVersion => _schemaVersion();

    public ulong Features => _features();

    public string EngineVersion => Marshal.PtrToStringUTF8(_engineVersion()) ?? string.Empty;

    private EngineLibrary(
        U32Query abiVersion,
        U32Query schemaVersion,
        U64Query features,
        CstringQuery engineVersion,
        RequestV1 requestV1,
        BufferFreeV1 bufferFreeV1)
    {
        _abiVersion = abiVersion;
        _schemaVersion = schemaVersion;
        _features = features;
        _engineVersion = engineVersion;
        _requestV1 = requestV1;
        _bufferFreeV1 = bufferFreeV1;
    }

    public static EngineLibrary Open(string path)
    {
        if (!NativeLibrary.TryLoad(path, out var handle))
            throw new IOException($"cannot load the logifos native library: {path}");
        try
        {
            return new EngineLibrary(
                Load<U32Query>(handle, "logifos_abi_version"),
                Load<U32Query>(handle, "logifos_schema_version"),
                Load<U64Query>(handle, "logifos_features"),
                Load<CstringQuery>(handle, "logifos_engine_version"),
                Load<RequestV1>(handle, "logifos_request_v1"),
                Load<BufferFreeV1>(handle, "logifos_buffer_free_v1"));
        }
        catch
        {
            NativeLibrary.Free(handle);
            throw;
        }
    }

    private static T Load<T>(IntPtr handle, string name)
        where T : Delegate
    {
        if (!NativeLibrary.TryGetExport(handle, name, out var address))
            throw new IOException($"the library does not export {name}");
        return Marshal.GetDelegateForFunctionPointer<T>(address);
    }

    /// <summary>
    /// Sends one v1 request envelope (UTF-8 JSON) and returns the reply
    /// envelope bytes unchanged: OK includes JSON refusals.
    /// </summary>
    public byte[] Exchange(byte[] request)
    {
        var pin = default(GCHandle);
        var input = IntPtr.Zero;
        if (request.Length > 0)
        {
            pin = GCHandle.Alloc(request, GCHandleType.Pinned);
            input = pin.AddrOfPinnedObject();
        }
        try
        {
            var status = _requestV1(input, (nuint)request.Length, out var output);
            if (status != 0)
                throw new TransportException(status);
            try
            {
                var reply = new byte[checked((int)output.Len)];
                if (output.Len > 0)
                    Marshal.Copy(output.Ptr, reply, 0, reply.Length);
                return reply;
            }
            finally
            {
                _bufferFreeV1(output);
            }
        }
        finally
        {
            if (pin.IsAllocated)
                pin.Free();
        }
    }
}
