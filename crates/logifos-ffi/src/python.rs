//! PyO3 bindings for the CPython extension: `logifos_native` carries the
//! transport queries and the v1 request as module functions, so the
//! interpreter receives the response bytes without a C bridge in between.
//! Request semantics stay in logifos-facade; this module only moves bytes.

use std::ffi::CStr;

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use super::{
    logifos_abi_version, logifos_buffer_free_v1, logifos_engine_version, logifos_features,
    logifos_request_v1, logifos_schema_version, LogifosBuffer, OK,
};

#[pyfunction]
pub fn abi_version() -> u32 {
    logifos_abi_version()
}

#[pyfunction]
pub fn schema_version() -> u32 {
    logifos_schema_version()
}

#[pyfunction]
pub fn features() -> u64 {
    logifos_features()
}

#[pyfunction]
pub fn engine_version() -> String {
    // SAFETY: the query returns a static NUL-terminated package version.
    unsafe {
        CStr::from_ptr(logifos_engine_version())
            .to_string_lossy()
            .into_owned()
    }
}

/// The v1 request: the response's exact bytes, or None when the transport
/// refused the arguments. The facade's refusals arrive as an OK response.
#[pyfunction]
pub fn request_v1<'py>(py: Python<'py>, input: &[u8]) -> Option<Bound<'py, PyBytes>> {
    let mut reply = LogifosBuffer::EMPTY;
    // SAFETY: the bytes slice is live and unchanged for the call and does not
    // overlap the reply slot; the transport only borrows it.
    let status = unsafe { logifos_request_v1(input.as_ptr(), input.len(), &mut reply) };
    if status != OK {
        return None;
    }
    // SAFETY: an OK reply is a live allocation of reply.len readable bytes.
    let response = if reply.ptr.is_null() {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(reply.ptr, reply.len) }
    };
    let response = PyBytes::new(py, response);
    // SAFETY: the exact reply is released once, after its bytes are copied.
    unsafe { logifos_buffer_free_v1(reply) };
    Some(response)
}

/// Defines the transport functions on the extension's `logifos_native`
/// module, the way the magnus tier defines `Logifos::Native`.
pub fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_wrapped(wrap_pyfunction!(abi_version))?;
    module.add_wrapped(wrap_pyfunction!(schema_version))?;
    module.add_wrapped(wrap_pyfunction!(features))?;
    module.add_wrapped(wrap_pyfunction!(engine_version))?;
    module.add_wrapped(wrap_pyfunction!(request_v1))?;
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
