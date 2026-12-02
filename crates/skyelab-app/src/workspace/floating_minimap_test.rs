//! Review proof (skeptic + correctness + cross-model): the newest prompt's minimap tick must not sit under the
//! floating stack.

use crate::workspace::claude_folded_turns_test::one_view;
use crate::workspace::thread_model::Item;

fn draw(cx: &mut gpui::VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
}

#[cfg(unix)]
#[gpui::test]
fn the_newest_prompts_tick_is_not_under_the_composer(cx: &mut gpui::TestAppContext) {
    let bin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let n = 200;
    let mut items = Vec::new();
    for i in 0..n {
        items.push(Item::Prompt(format!("prompt {i}")));
        items.push(Item::Text(format!("reply {i}")));
    }
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    draw(cx);
    one.view.update_in(cx, |v, window, cx| {
        v.prompt
            .update(cx, |p, cx| p.set_value("one\ntwo\nthree\nfour\nfive\nsix", window, cx))
    });
    draw(cx);
    let stack = cx.debug_bounds("composer-stack").expect("the composer floats");
    let last = format!("minimap-tick-{}", n - 1);
    let tick = cx
        .debug_bounds(Box::leak(last.into_boxed_str()))
        .expect("the newest prompt has a tick");
    assert!(
        tick.bottom() <= stack.top(),
        "MINIMAP_UNDER_STACK tick {tick:?}, stack top {:?}",
        stack.top()
    );
}
