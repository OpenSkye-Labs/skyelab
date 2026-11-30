//! Acceptance (#49): a delegated child is named by its generated title while it still runs, in the parent's Lineage
//! and in its "Waiting on" strip, not by the first words of its prompt.
#![cfg(unix)]

use super::delegation_test::{open, rig, start, wait_until};
use super::thread_render::subagent_strip::waiting_on;
use gpui::TestAppContext;

#[gpui::test]
fn a_running_child_is_listed_by_its_generated_title(cx: &mut TestAppContext) {
    let (rig, accounts, config) = rig();
    let (ws, cx) = open(&rig, accounts, config, cx);
    // Settings → Threads' "Generate titles" on, as by default.
    cx.update(|_, cx| {
        cx.set_global(super::thread_extras::prefs::ThreadPrefs {
            path: None,
            settings: skyelab_core::ThreadSettings {
                generate_titles: true,
                ..Default::default()
            },
            diff: Default::default(),
            terminal: Default::default(),
            visual: Default::default(),
            dictation_locales: Vec::new(),
        })
    });
    // The child's prompt is "hold": its turn never ends, so a title made only after the first turn never comes.
    let parent = start(
        &ws,
        rig.work_a,
        &format!("delegate {} hold", rig.work_b),
        cx,
    );
    let want = "Fake title from .claude-work";
    wait_until(cx, "the running child's link named by its title", |cx| {
        parent.read_with(cx, |p, _| {
            matches!(&p.children[..], [c] if c.title.as_ref() == want && c.status == crate::ui::Status::Running)
        })
    });
    parent.read_with(cx, |p, _| {
        let names = waiting_on(&p.children, &p.items, p.turn_running());
        assert_eq!(names, [want], "the strip names the child by its title");
    });
}
