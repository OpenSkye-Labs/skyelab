//! Acceptance (#159): Settings → Chat → Default permissions lists the modes in the composer's order.

#[test]
fn default_permissions_follow_the_composer_order() {
    let labels: Vec<String> = super::threads::mode_options()
        .into_iter()
        .map(|(_, label)| label)
        .collect();
    assert_eq!(labels, ["Ask", "Plan", "Accept edits", "Full access"]);
}
