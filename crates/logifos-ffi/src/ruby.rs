//! Magnus bindings for the MRI extension tier: `Logifos::Native` carries the
//! transport queries and the v1 request as module functions, so the extension
//! hands Ruby the response bytes without the ffi gem in between. Request
//! semantics stay in logifos-facade; this module only moves bytes.

use std::ffi::CStr;

use magnus::{function, Error, Module, RString, Ruby};

use super::{
    logifos_abi_version, logifos_buffer_free_v1, logifos_engine_version, logifos_features,
    logifos_request_v1, logifos_schema_version, LogifosBuffer, OK,
};

fn abi_version() -> u32 {
    logifos_abi_version()
}

fn schema_version() -> u32 {
    logifos_schema_version()
}

fn features() -> u64 {
    logifos_features()
}

fn engine_version() -> String {
    // SAFETY: the query returns a static NUL-terminated package version.
    unsafe {
        CStr::from_ptr(logifos_engine_version())
            .to_string_lossy()
            .into_owned()
    }
}

/// The v1 request: the response's exact bytes, or nil when the transport
/// refused the arguments. The facade's refusals arrive as an OK response.
fn request_v1(ruby: &Ruby, input: RString) -> Option<RString> {
    let mut reply = LogifosBuffer::EMPTY;
    // SAFETY: the Ruby string is live and unchanged for the call, and does not
    // overlap the reply slot; the transport only borrows it.
    let status = unsafe {
        let bytes = input.as_slice();
        logifos_request_v1(bytes.as_ptr(), bytes.len(), &mut reply)
    };
    if status != OK {
        return None;
    }
    // SAFETY: an OK reply is a live allocation of reply.len readable bytes.
    let response = if reply.ptr.is_null() {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(reply.ptr, reply.len) }
    };
    let response = ruby.str_from_slice(response);
    // SAFETY: the exact reply is released once, after its bytes are copied.
    unsafe { logifos_buffer_free_v1(reply) };
    Some(response)
}

/// Defines `Logifos::Native` on the running Ruby.
pub fn init(ruby: &Ruby) -> Result<(), Error> {
    let native = ruby.define_module("Logifos")?.define_module("Native")?;
    native.define_module_function("abi_version", function!(abi_version, 0))?;
    native.define_module_function("schema_version", function!(schema_version, 0))?;
    native.define_module_function("features", function!(features, 0))?;
    native.define_module_function("engine_version", function!(engine_version, 0))?;
    native.define_module_function("request_v1", function!(request_v1, 1))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn queries_match_the_transport() {
        assert_eq!(super::abi_version(), super::logifos_abi_version());
        assert_eq!(super::schema_version(), super::logifos_schema_version());
        assert_eq!(super::features(), super::logifos_features());
        assert!(!super::engine_version().is_empty());
    }
}
