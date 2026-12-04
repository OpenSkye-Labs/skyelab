//! What a test's agents backend was asked to run.

/// What the agents backend was asked to run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ran {
    Start(i64, String),
    Send(i64, String),
    Interrupt(i64),
    Answer(i64, String, skyelab_protocol::PermissionAnswer),
    Questions(i64, String, Vec<Vec<String>>),
    Shelve(i64, bool, Option<i64>),
    /// A `delegate` call: the origin node the connection proved, and the op as JSON.
    Delegate(String, String),
}
