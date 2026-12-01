//! What a new side chat is called.

use gpui::SharedString;

/// The side chat's title: its question's first line, cut short. One opened empty takes the first of "Side chat",
/// "Side chat 2", … that no name in `taken` (its thread's side chats) uses.
pub(super) fn title(question: Option<&str>, taken: &[SharedString]) -> String {
    let line = question
        .and_then(|q| q.lines().next())
        .unwrap_or_default()
        .trim();
    match line.chars().count() {
        0 => std::iter::once("Side chat".to_owned())
            .chain((2..).map(|n| format!("Side chat {n}")))
            .find(|name| !taken.iter().any(|t| t == name.as_str()))
            .unwrap_or_default(),
        n if n > 48 => format!("Side: {}…", line.chars().take(48).collect::<String>()),
        _ => format!("Side: {line}"),
    }
}
