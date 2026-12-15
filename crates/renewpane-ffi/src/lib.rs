use std::ffi::{c_char, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub mod dispatch;
pub mod dto;
pub mod engine;
pub mod error;
pub mod fixtures;
pub mod format;
mod handlers;

use error::FfiError;

pub const ABI_VERSION: u32 = 1;
pub const MAX_REQUEST_BYTES: usize = 12 * 1024 * 1024;
pub const MAX_METHOD_BYTES: usize = 64;
const FALLBACK: &str =
    r#"{"ok":false,"code":"internal","error":"Something went wrong inside Renewpane."}"#;

/// # Safety
/// `ptr` must be valid for `len` bytes, or null with `len == 0`.
unsafe fn read_utf8<'a>(ptr: *const u8, len: usize, max: usize) -> Result<&'a str, FfiError> {
    if len == 0 {
        return Ok("");
    }
    if ptr.is_null() {
        return Err(FfiError::invalid("Missing input."));
    }
    if len > max {
        return Err(FfiError::too_large());
    }
    let bytes = std::slice::from_raw_parts(ptr, len);
    std::str::from_utf8(bytes).map_err(|_| FfiError::invalid("Input is not valid text."))
}

fn envelope(res: Result<serde_json::Value, FfiError>) -> String {
    let v = match res {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }),
        Err(e) => serde_json::json!({ "ok": false, "code": e.code, "error": e.message }),
    };
    serde_json::to_string(&v).unwrap_or_else(|_| FALLBACK.to_string())
}

fn into_c(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new(FALLBACK).expect("static"))
        .into_raw()
}

pub fn dispatch_guarded(f: impl FnOnce() -> Result<serde_json::Value, FfiError>) -> String {
    let out = catch_unwind(AssertUnwindSafe(f));
    match out {
        Ok(r) => envelope(r),
        Err(_) => FALLBACK.to_string(),
    }
}

/// # Safety
/// Pointers must follow the `read_utf8` contract. Free the result with `renewpane_free_string`.
#[no_mangle]
pub unsafe extern "C" fn renewpane_call(
    method_ptr: *const u8,
    method_len: usize,
    req_ptr: *const u8,
    req_len: usize,
) -> *mut c_char {
    let json = dispatch_guarded(|| {
        let method = read_utf8(method_ptr, method_len, MAX_METHOD_BYTES)?;
        let req = read_utf8(req_ptr, req_len, MAX_REQUEST_BYTES)?;
        dispatch::dispatch(method, if req.is_empty() { "{}" } else { req })
    });
    into_c(json)
}

#[no_mangle]
pub extern "C" fn renewpane_abi_version() -> *mut c_char {
    let out = catch_unwind(|| {
        envelope(Ok(serde_json::json!({
            "abi": ABI_VERSION,
            "coreVersion": env!("CARGO_PKG_VERSION"),
        })))
    });
    into_c(out.unwrap_or_else(|_| FALLBACK.to_string()))
}

/// # Safety
/// `ptr` must come from this library, or be null. Free it once.
#[no_mangle]
pub unsafe extern "C" fn renewpane_free_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| drop(CString::from_raw(ptr))));
}
