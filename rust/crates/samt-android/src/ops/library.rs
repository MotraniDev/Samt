//! Ops named `library.*`. Already registered in `mod.rs`: add them here.

use serde_json::Value;

use crate::reply::OpResult;

// KNOWN GAP: no library ops yet.
pub(crate) fn run(_name: &str, _args: Value) -> Option<OpResult> {
    None
}
