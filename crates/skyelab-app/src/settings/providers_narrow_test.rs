//! Acceptance (criterion 5): narrow, the panes stack; at any width the card has its real height, so it never draws
//! over the other machines' accounts below it and the page scrolls to its end.

use super::rig;
use crate::environment::Machines;
use gpui::{EntityId, TestAppContext, VisualTestContext, point, px};
use skyelab_protocol::{AccountInfo, MachineResources};

const IDS: [&str; 6] = ["a1", "a2", "a3", "a4", "a5", "a6"];

fn put_machine(cx: &mut VisualTestContext) {
    let r = MachineResources {
        providers: vec![],
        accounts: vec![AccountInfo {
            id: "remote-work".into(),
            label: "Lab Work".into(),
            provider: "claude".into(),
            ..AccountInfo::default()
        }],
    };
    cx.update(|_, cx| {
        Machines::shared(cx).update(cx, |m, cx| {
            m.put(
                "lab.example-tailnet.ts.net",
                EntityId::from(7u64),
                Some(r),
                cx,
            )
        })
    });
    cx.run_until_parked();
}

fn no_overlap(cx: &mut VisualTestContext) {
    let card = rig::bounds(cx, "providers-card");
    let machines = rig::bounds(cx, "providers-machines");
    assert!(
        card.bottom() <= machines.top() + px(0.5),
        "the card draws over the machines section: card {card:?}, machines {machines:?}"
    );
    let list = rig::bounds(cx, "providers-list");
    let detail = rig::bounds(cx, "providers-detail");
    assert!(
        card.bottom() + px(0.5) >= list.bottom().max(detail.bottom()),
        "the card is shorter than its panes"
    );
}

#[gpui::test]
fn narrow_stacks_and_keeps_its_height(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&IDS, 760., 900., cx);
    put_machine(cx);
    let list = rig::bounds(cx, "providers-list");
    let detail = rig::bounds(cx, "providers-detail");
    assert!(
        list.bottom() <= detail.top() + px(0.5),
        "not stacked: list {list:?}, detail {detail:?}"
    );
    assert!(
        (list.size.width - detail.size.width).abs() < px(1.),
        "stacked panes are both full width: {list:?} {detail:?}"
    );
    no_overlap(cx);
    let tree = rig::tree(cx);
    for id in IDS {
        assert!(
            rig::named(&tree, &format!("Acct {id}")).is_some(),
            "row {id} left the accessibility tree"
        );
    }
    let scroll = rig
        .view
        .read_with(cx, |v, _| v.body_scroll.handle().clone());
    assert!(
        scroll.max_offset().y > px(0.),
        "the page doesn't scroll at 760×900 with six accounts"
    );
    scroll.set_offset(point(px(0.), -scroll.max_offset().y));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let machines = rig::bounds(cx, "providers-machines");
    let view = cx.update(|window, _| window.viewport_size());
    assert!(
        machines.top() < view.height,
        "scrolled to the end, the machines section is still below the window: {machines:?}"
    );
}

#[gpui::test]
fn wide_side_by_side_keeps_its_height_too(cx: &mut TestAppContext) {
    let (_rig, cx) = rig::open(&IDS, 1200., 900., cx);
    put_machine(cx);
    no_overlap(cx);
}
