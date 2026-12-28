//! The Android bridge: one JSON request in, one JSON answer out.
//!
//! Request `{"op":"<module>.<name>","args":{...}}`, answer `{"ok":true,"data":...}` or
//! `{"ok":false,"error":"..."}`. [`dispatch`] is pure Rust and host testable; `jni_entry`
//! only converts strings. Each module of ops is one file in `ops/`.

mod jni_entry;
mod ops;
pub mod reply;
pub mod store;

/// For tests that build a backup by hand.
#[doc(hidden)]
pub use ops::backup::checksum as backup_checksum;

use std::panic::{AssertUnwindSafe, catch_unwind};

use serde::Deserialize;
use serde_json::Value;

use crate::reply::{OpError, OpResult};

#[derive(Deserialize)]
struct Request {
    op: String,
    #[serde(default)]
    args: Value,
}

/// Answers one request. Never panics.
pub fn dispatch(request: &str) -> String {
    reply::answer(catch_unwind(AssertUnwindSafe(|| route(request))))
}

fn route(request: &str) -> OpResult {
    let request: Request =
        serde_json::from_str(request).map_err(|e| OpError::new(format!("bad request: {e}")))?;
    let unknown = || OpError::new(format!("unknown op: {}", request.op));
    let (module, name) = request.op.split_once('.').ok_or_else(unknown)?;
    let _pass = ops::backup::enter(&request.op, &request.args);
    ops::run(module, name, request.args).unwrap_or_else(|| Err(unknown()))
}
