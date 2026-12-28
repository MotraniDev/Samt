//! One file per module of ops. `<module>.<name>` goes to `<module>::run(name, args)`,
//! which answers `None` for a name it does not know.

mod alerts;
pub(crate) mod backup;
mod challenge;
mod library;
mod prayer;
mod settings;

use serde_json::Value;

use crate::reply::OpResult;

pub(crate) fn run(module: &str, name: &str, args: Value) -> Option<OpResult> {
    match module {
        "prayer" => prayer::run(name, args),
        "settings" => settings::run(name, args),
        "alerts" => alerts::run(name, args),
        "backup" => backup::run(name, args),
        "challenge" => challenge::run(name, args),
        "library" => library::run(name, args),
        _ => None,
    }
}
