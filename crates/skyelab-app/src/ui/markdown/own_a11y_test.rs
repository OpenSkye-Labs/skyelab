//! Own UI kit, stage 7d-1c-2 (.agent/plans/2026-11-29-own-ui-kit-markdown-verify.md), criterion 2: like the engine's
//! view, ours gives a screen reader the reply's rendered text as text runs, one per line and with no caret (a reply
//! isn't editable), kept until the text changes. The live agent-desktop comparison found ours gave none.

use super::own::TextViewState;
use crate::ui::text_input_a11y;
use gpui::{AppContext as _, TestAppContext};
use std::rc::Rc;

#[gpui::test]
fn a_reply_s_runs_are_its_rendered_text_without_a_caret(cx: &mut TestAppContext) {
    let md = "Some **bold** and a [link](https://example.com).\n\n- one\n- two";
    let state = cx.new(|cx| TextViewState::markdown(md, cx));
    cx.run_until_parked();
    state.read_with(cx, |s, _| {
        let runs = s.a11y_runs(2.);
        let texts = runs.run_texts();
        assert_eq!(texts.concat(), s.rendered_text().as_str());
        assert!(texts.concat().contains("Some bold and a link."));
        assert!(texts.len() > 2, "a run per line: {texts:?}");
        assert_eq!(runs.caret(), None, "a reply has no caret");
        assert!(
            Rc::ptr_eq(&runs, &s.a11y_runs(2.)),
            "kept while the text holds"
        );
        assert!(
            !Rc::ptr_eq(&runs, &s.a11y_runs(1.)),
            "made again for a new scale"
        );
    });
    state.update(cx, |s, cx| s.set_text("Other *text*", cx));
    cx.run_until_parked();
    state.read_with(cx, |s, _| {
        let text = s.a11y_runs(1.).run_texts().concat();
        assert_eq!(text, s.rendered_text().as_str());
        assert!(text.starts_with("Other text"), "{text:?}");
    });
}

#[test]
fn a_lone_carriage_return_ends_a_run_as_in_the_engine() {
    assert_eq!(
        text_input_a11y::read_only("a\rb\r\nc", 1.).run_texts(),
        ["a\r", "b\r\n", "c"]
    );
}

#[gpui::test]
fn the_runs_go_when_no_client_reads_them(cx: &mut TestAppContext) {
    let state = cx.new(|cx| TextViewState::markdown("Some text", cx));
    cx.run_until_parked();
    state.read_with(cx, |s, _| {
        let runs = s.a11y_runs(1.);
        s.drop_a11y_runs();
        assert!(
            !Rc::ptr_eq(&runs, &s.a11y_runs(1.)),
            "made again after a drop"
        );
    });
}
