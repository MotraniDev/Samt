//! The bridge contract: one request string in, one JSON answer out.

mod common;

use common::{call, error_of};
use serde_json::{Value, json};

#[test]
fn a_request_that_is_not_json_is_a_clean_error() {
    let answer: Value = serde_json::from_str(&samt_android::dispatch("{nope")).unwrap();
    assert_eq!(answer["ok"], json!(false));
    assert!(answer["error"].as_str().unwrap().starts_with("bad request"));
}

#[test]
fn an_unknown_module_or_op_names_itself() {
    assert_eq!(
        error_of("nothing.here", json!({})),
        "unknown op: nothing.here"
    );
    assert_eq!(
        error_of("settings.nope", json!({})),
        "unknown op: settings.nope"
    );
    assert_eq!(error_of("noDot", json!({})), "unknown op: noDot");
}

#[test]
fn a_missing_argument_is_a_clean_error() {
    assert!(error_of("settings.get", json!({})).contains("path"));
}

#[test]
fn every_answer_has_ok() {
    let answer = call("prayer.methods", json!({}));
    assert_eq!(answer["ok"], json!(true));
    assert!(answer["data"].is_array());
}
