//! The tools an app outside SkyeLab may call, and their input checks.

use serde_json::{Map, Value};

/// The outside surface's tool list.
pub fn list() -> Value {
    todo!("outside tool list")
}

/// Parses an outside `tools/call`.
pub fn parse(name: &str, args: &Value) -> Result<super::Tool, String> {
    let _ = (name, args, Map::<String, Value>::new());
    todo!("outside parse")
}
