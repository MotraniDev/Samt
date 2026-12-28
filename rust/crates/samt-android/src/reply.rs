//! Answers, errors and argument reading shared by every op.

use std::any::Any;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Why an op failed. The text goes to Kotlin as `error`; a text the UI reacts to is a
/// stable code such as `invalid_field:latitude`.
#[derive(Debug, PartialEq, Eq)]
pub struct OpError(String);

impl OpError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// A field the user typed cannot be accepted.
    pub fn invalid_field(field: &str) -> Self {
        Self(format!("invalid_field:{field}"))
    }
}

impl<E: std::error::Error> From<E> for OpError {
    fn from(error: E) -> Self {
        Self(error.to_string())
    }
}

pub type OpResult = Result<Value, OpError>;

/// Reads the `args` of a request into an op's own struct.
pub fn args<T: DeserializeOwned>(args: Value) -> Result<T, OpError> {
    let args = if args.is_null() { json!({}) } else { args };
    serde_json::from_value(args).map_err(|e| OpError::new(format!("bad args: {e}")))
}

/// The JSON of an outcome, where the outer `Err` is a caught panic.
pub(crate) fn answer(outcome: Result<OpResult, Box<dyn Any + Send>>) -> String {
    let answer = match outcome {
        Ok(Ok(data)) => json!({ "ok": true, "data": data }),
        Ok(Err(OpError(error))) => json!({ "ok": false, "error": error }),
        Err(panic) => {
            let text = panic
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("unknown");
            json!({ "ok": false, "error": format!("internal error: {text}") })
        }
    };
    answer.to_string()
}

#[cfg(test)]
mod tests {
    use std::panic::catch_unwind;

    use super::*;

    #[test]
    fn a_panic_becomes_a_clean_error() {
        let text = answer(catch_unwind(|| -> OpResult { panic!("boom {}", 1) }));
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            value,
            json!({ "ok": false, "error": "internal error: boom 1" })
        );
    }
}
