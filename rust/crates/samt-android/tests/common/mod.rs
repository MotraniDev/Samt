//! Talks to the bridge the way Kotlin does: strings through `dispatch`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};

pub fn call(op: &str, args: Value) -> Value {
    let request = json!({ "op": op, "args": args }).to_string();
    serde_json::from_str(&samt_android::dispatch(&request)).expect("the answer is JSON")
}

/// The `data` of an answer that must be ok.
pub fn data(op: &str, args: Value) -> Value {
    let answer = call(op, args);
    assert_eq!(answer["ok"], json!(true), "{op}: {answer}");
    answer["data"].clone()
}

pub fn error_of(op: &str, args: Value) -> String {
    let answer = call(op, args);
    assert_eq!(answer["ok"], json!(false), "{op}: {answer}");
    answer["error"].as_str().expect("error text").to_string()
}

/// A settings file of its own in a fresh directory, removed on drop.
pub struct Home(PathBuf);

impl Home {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "samt-android-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> String {
        self.0.join("settings.json").to_str().unwrap().to_string()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
