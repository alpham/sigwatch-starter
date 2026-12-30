use std::{
    ffi::{CStr, c_char},
    ptr,
};

use sdk_core::Client;

/// # Safety
/// `socket_path` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bpf_agent_start(socket_path: *const c_char) -> *mut Client {
    let Ok(path) = unsafe { CStr::from_ptr(socket_path) }.to_str() else {
        return ptr::null_mut();
    };
    match Client::start(path.into()) {
        Ok(client) => Box::into_raw(Box::new(client)),
        Err(_) => ptr::null_mut(),
    }
}

/// # Safety
/// `client` must come from `bpf_agent_start`, and `host` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bpf_agent_request_start(
    client: *const Client,
    host: *const c_char,
    port: u16,
) -> u64 {
    let host = unsafe { CStr::from_ptr(host) }.to_str().unwrap_or("");
    unsafe { &*client }.request_start(host, port, None)
}

/// # Safety
/// `client` must come from `bpf_agent_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bpf_agent_request_end(client: *const Client, id: u64) {
    unsafe { &*client }.request_end(id);
}
