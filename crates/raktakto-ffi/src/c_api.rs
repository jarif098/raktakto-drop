use crate::{dispatch_command, err_json, shutdown_engine, start_engine_with_listener};
use std::ffi::{c_char, c_void, CStr, CString};

pub type RaktaktoEventCallback = extern "C" fn(*const c_char, *mut c_void);

#[derive(Clone, Copy)]
struct SendPtr(*mut c_void);
unsafe impl Send for SendPtr {}
unsafe impl Sync for SendPtr {}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"interior nul byte"}"#).unwrap())
        .into_raw()
}

#[no_mangle]
pub unsafe extern "C" fn raktakto_start(
    config_json: *const c_char,
    callback: Option<RaktaktoEventCallback>,
    user_data: *mut c_void,
) -> *mut c_char {
    if config_json.is_null() {
        return to_c_string(err_json("config_json was null"));
    }
    let cfg_str = match CStr::from_ptr(config_json).to_str() {
        Ok(s) => s,
        Err(e) => return to_c_string(err_json(&format!("invalid UTF-8 config: {e}"))),
    };

    let ud = SendPtr(user_data);
    let result = start_engine_with_listener(cfg_str, move |event_json| {
        let ptr = ud;
        if let Some(cb) = callback {
            if let Ok(c_ev) = CString::new(event_json) {
                cb(c_ev.as_ptr(), ptr.0);
            }
        }
    });
    to_c_string(result)
}

#[no_mangle]
pub unsafe extern "C" fn raktakto_command(command_json: *const c_char) -> *mut c_char {
    if command_json.is_null() {
        return to_c_string(err_json("command_json was null"));
    }
    let cmd_str = match CStr::from_ptr(command_json).to_str() {
        Ok(s) => s,
        Err(e) => return to_c_string(err_json(&format!("invalid UTF-8 command: {e}"))),
    };
    to_c_string(dispatch_command(cmd_str))
}

#[no_mangle]
pub extern "C" fn raktakto_shutdown() {
    shutdown_engine();
}

#[no_mangle]
pub unsafe extern "C" fn raktakto_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}
