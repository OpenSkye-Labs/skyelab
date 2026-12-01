//! #179: the strip's edge fades are visual only. Tabs scrolled under a fade, or past it, stay in the accessibility
//! tree by name, and the fades add no node of their own.

use super::dock_tab_fade_test::{FIVE, select, strip};
use crate::test_support::snapshots;
use gpui::{Role, TestAppContext, px};

#[gpui::test]
fn every_tab_stays_in_the_tree_under_the_fades(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &FIVE, px(220.));
    select(&area, ids[2], vcx);
    for side in ["left", "right"] {
        assert!(
            vcx.debug_bounds(Box::leak(
                format!("dock-tabs-fade-{side}-Right").into_boxed_str()
            ))
            .is_some(),
            "precondition: the middle tab shown, both edges fade ({side})"
        );
    }
    let nodes = vcx.update(|window, _| snapshots(window));
    for name in FIVE {
        assert!(
            nodes
                .iter()
                .any(|s| s.role() == Some(Role::Tab) && s.label() == Some(name) && !s.hidden()),
            "TAB_HIDDEN: no tab named {name:?} in the tree with the strip scrolled"
        );
    }
    // A fade made into a control (an id, a role, a name) would sit in the tree at its own bounds.
    for side in ["left", "right"] {
        let fade = vcx
            .debug_bounds(Box::leak(
                format!("dock-tabs-fade-{side}-Right").into_boxed_str(),
            ))
            .expect("the fade");
        let stray: Vec<_> = nodes
            .iter()
            .filter(|s| s.bounds() == fade)
            .map(|s| format!("{:?} {:?}", s.role(), s.label()))
            .collect();
        assert!(
            stray.is_empty(),
            "FADE_IN_TREE: the {side} fade {fade:?} is a node: {stray:?}"
        );
    }
}
