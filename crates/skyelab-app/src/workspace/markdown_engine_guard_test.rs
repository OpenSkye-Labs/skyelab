//! gpui-base's inline flow panics ("is not a char boundary", inline_flow.rs `hanging_len`) when a line breaks right
//! before an inline code chip that starts with closing marks and a space (`` `; ls` ``) and non-ASCII text follows it
//! on that line. The timeline must draw such a reply without crashing (with ours), and every other reply with the
//! engine as before.

use super::claude_folded_turns_test::{One, one_view};
use super::thread_model::Item;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Provider;
use std::path::Path;

fn view(cx: &mut TestAppContext) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    one_view(cx, Provider::Claude, bin, None)
}

fn show(one: &One, cx: &mut VisualTestContext, text: String) {
    one.view.update(cx, |v, cx| {
        v.items = vec![Item::Text(text)].into();
        v.lists.reset(v.items.len());
        cx.notify();
    });
    cx.run_until_parked();
}

fn ours_drawn(cx: &mut VisualTestContext) -> bool {
    let (Some(own), Some(reply)) = (cx.debug_bounds("own-markdown"), cx.debug_bounds("reply-text")) else {
        return false;
    };
    reply.contains(&own.center())
}

/// `k` letters (a space every sixth) before the chip, so one of them puts a line break right before it.
fn prefix(k: usize) -> String {
    (0..k).map(|i| if i % 6 == 5 { ' ' } else { 'a' }).collect()
}

#[gpui::test]
fn a_chip_that_crashes_the_engine_draws_with_ours(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    let tail = "一二三四五六七八九十".repeat(12);
    for k in 0..140 {
        show(&one, cx, format!("{} `; ls` {tail}\n", prefix(k)));
        assert!(ours_drawn(cx), "prefix {k}: ours draws the reply the engine can't");
    }
}

#[gpui::test]
fn every_other_reply_keeps_the_engine(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    let tail = "一二三四五六七八九十".repeat(4);
    for text in [
        format!("aa `; ls` {}", "hello world ".repeat(20)),
        format!("aa `;ls` {tail}"),
        format!("aa `a; b` {tail}"),
        format!("aa `( x` {tail}"),
        format!("```\n`; ls` {tail}\n```"),
        "plain words — with “quotes” and `code`".to_owned(),
    ] {
        show(&one, cx, text.clone());
        assert!(cx.debug_bounds("reply-text").is_some(), "{text:?}: drawn");
        assert!(!ours_drawn(cx), "{text:?}: the engine draws");
    }
}
