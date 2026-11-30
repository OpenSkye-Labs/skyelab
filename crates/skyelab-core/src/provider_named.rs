//! Whether an account's label already says its provider (#68, #69).

use super::Provider;

impl Provider {
    /// Whether `label` already says this provider as a word ("Claude Work", "work-codex"), so a row that shows the
    /// label needn't repeat the provider after it.
    pub fn named_in(self, label: &str) -> bool {
        let name = self.label();
        label
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
#[path = "provider_named_test.rs"]
mod tests;
