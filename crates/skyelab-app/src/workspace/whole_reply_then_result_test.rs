//! Review proof (correctness + cross-model): a whole reply followed in the same frame by its result (the usual end
//! of a turn) must still count as just arrived, so it fades in (#117).

use super::thread_model::Record;
use super::timeline_smooth_follow_test::thread_with;
use gpui::TestAppContext;

#[cfg(unix)]
#[gpui::test]
fn a_whole_reply_with_its_result_in_one_frame_still_counts_as_new(cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(false, cx);
    let reply = Record::Agent(skyelab_agent::Event::Assistant {
        content: vec![skyelab_agent::Block::Text {
            text: "A whole reply.".into(),
        }],
    });
    let result = Record::Agent(skyelab_agent::Event::Result {
        is_error: false,
        duration_ms: 1,
        total_cost_usd: 0.,
        result: None,
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    });
    view.update(cx, |v, cx| {
        v.push(&reply, cx);
        v.push(&result, cx);
    });
    cx.run_until_parked();
    assert!(
        super::whole_reply_fade_test::late(cx) > 0,
        "REPLY_NOT_NEW: the reply that came with its result fades in"
    );
}
