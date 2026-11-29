//! Own UI kit, stage 6d-2a, criterion 6: each fold chevron in our code editor's built rows is a button for assistive
//! clients, painted or not (theirs drew them only on hover and exposed nothing; the kit's rule is that every control
//! has a role, a name and a click action), expanded while its block shows. Its name says what a click does and on which line, 1-based as the gutter
//! numbers them. A language syntect doesn't know has none.

use super::code_editor_fold_test::BLOCKS;
use super::code_editor_harness::{Engine, open};
use super::code_editor_steps::{Step, run_step, spec};
use gpui::{Role, TestAppContext, VisualTestContext};
use gpui_base::test_support::snapshots;

/// Every node whose name starts with "Fold " or "Unfold ": (name, role, expanded).
fn chevrons(vcx: &mut VisualTestContext) -> Vec<(String, Option<Role>, Option<bool>)> {
    let snaps = vcx.update(|window, _| snapshots(window));
    let mut out: Vec<_> = snaps
        .iter()
        .filter_map(|s| {
            let name = s.label()?;
            (name.starts_with("Fold ") || name.starts_with("Unfold "))
                .then(|| (name.to_owned(), s.role(), s.expanded()))
        })
        .collect();
    out.sort();
    out
}

/// Buttons named `names`, expanded unless the name says Unfold (their click action is read live by agent-desktop:
/// the test snapshots carry no actions).
fn named(names: &[&str]) -> Vec<(String, Option<Role>, Option<bool>)> {
    let mut v: Vec<_> = names
        .iter()
        .map(|n| {
            (
                n.to_string(),
                Some(Role::Button),
                Some(!n.starts_with("Unfold")),
            )
        })
        .collect();
    v.sort();
    v
}

#[gpui::test]
fn each_fold_is_a_named_button(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, spec("rs", BLOCKS));
    assert_eq!(
        chevrons(vcx),
        named(&["Fold line 1", "Fold line 4", "Fold line 14"]),
        "{:?}",
        Engine::Ours
    );
    run_step(&view, vcx, &Step::Fold(3));
    assert_eq!(
        chevrons(vcx),
        named(&["Fold line 1", "Unfold line 4", "Fold line 14"])
    );
}

#[gpui::test]
fn a_language_without_a_syntax_has_none(cx: &mut TestAppContext) {
    for language in ["txt", ""] {
        let (_, vcx) = open(cx, spec(language, BLOCKS));
        assert!(chevrons(vcx).is_empty(), "{language}");
    }
}
