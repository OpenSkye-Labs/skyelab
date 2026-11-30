//! `Provider::named_in`: whether an account's label already says its provider (#68, #69).

use super::Provider;

#[test]
fn a_label_names_its_provider_only_as_a_whole_word() {
    assert!(Provider::Claude.named_in("Claude Work"));
    assert!(Provider::Claude.named_in("claude"));
    assert!(Provider::Codex.named_in("work-codex"));
    assert!(!Provider::Claude.named_in("Claudette"), "part of a word");
    assert!(!Provider::Claude.named_in("Work"));
    assert!(!Provider::Codex.named_in("Claude Home"));
}
