//! `com.motranisoft.samt.core.NativeCore.call`, the only JNI symbol of the app.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use jni::JNIEnv;
use jni::objects::{JObject, JString};
use jni::sys::jstring;

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_motranisoft_samt_core_NativeCore_call<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    request: JString<'local>,
) -> jstring {
    // `dispatch` catches its own panics; this guards the string conversion too, because a
    // panic must never unwind into the Java side.
    catch_unwind(AssertUnwindSafe(|| {
        let answer = match env.get_string(&request) {
            Ok(text) => crate::dispatch(&String::from(text)),
            Err(_) => r#"{"ok":false,"error":"bad request: unreadable string"}"#.to_string(),
        };
        env.new_string(answer)
            .map_or(ptr::null_mut(), JString::into_raw)
    }))
    .unwrap_or(ptr::null_mut())
}
