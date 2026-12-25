use crate::{dispatch_command, shutdown_engine, start_engine_with_listener};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jstring;
use jni::{JNIEnv, JavaVM};
use std::sync::Arc;

#[no_mangle]
pub extern "system" fn Java_com_raktakto_drop_core_NativeCore_nativeStart(
    mut env: JNIEnv,
    _class: JClass,
    config_json: JString,
    listener: JObject,
) -> jstring {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("RaktaktoCore"),
    );

    let cfg_str: String = match env.get_string(&config_json) {
        Ok(s) => s.into(),
        Err(e) => {
            let err = format!(r#"{{"ok":false,"error":"JNI config string error: {e}"}}"#);
            return env
                .new_string(err)
                .map(|s| s.into_raw())
                .unwrap_or(std::ptr::null_mut());
        }
    };

    let vm: Arc<JavaVM> = match env.get_java_vm() {
        Ok(vm) => Arc::new(vm),
        Err(e) => {
            let err = format!(r#"{{"ok":false,"error":"JavaVM error: {e}"}}"#);
            return env
                .new_string(err)
                .map(|s| s.into_raw())
                .unwrap_or(std::ptr::null_mut());
        }
    };

    let global_listener: Option<Arc<GlobalRef>> = if listener.is_null() {
        None
    } else {
        env.new_global_ref(listener).ok().map(Arc::new)
    };

    let res = start_engine_with_listener(&cfg_str, move |event_json| {
        if let Some(ref listener_ref) = global_listener {
            if let Ok(mut attach_env) = vm.attach_current_thread() {
                if let Ok(j_ev) = attach_env.new_string(&event_json) {
                    let _ = attach_env.call_method(
                        listener_ref.as_obj(),
                        "onNativeEvent",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&j_ev)],
                    );
                }
            }
        }
    });

    env.new_string(res)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_raktakto_drop_core_NativeCore_nativeCommand(
    mut env: JNIEnv,
    _class: JClass,
    command_json: JString,
) -> jstring {
    let cmd_str: String = match env.get_string(&command_json) {
        Ok(s) => s.into(),
        Err(e) => {
            let err = format!(r#"{{"ok":false,"error":"JNI command string error: {e}"}}"#);
            return env
                .new_string(err)
                .map(|s| s.into_raw())
                .unwrap_or(std::ptr::null_mut());
        }
    };

    let res = dispatch_command(&cmd_str);
    env.new_string(res)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_raktakto_drop_core_NativeCore_nativeShutdown(
    _env: JNIEnv,
    _class: JClass,
) {
    shutdown_engine();
}
