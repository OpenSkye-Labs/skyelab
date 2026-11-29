//! Own UI kit, stage 6d-1, criterion 5: find in our code editor gives what gpui-component's matcher gave the file
//! preview: the same match ranges (ASCII case folded, other letters exact), the same current match and selection as
//! the preview steps forward and back with wrap-around, matches that follow edits made while the search is open (a
//! letter typed before the first match, one deleted inside a match), and nothing once cleared.

use super::code_editor_harness::{Engine, Spec, cmd, open, ours, selection, theirs};
use super::text_area_harness::to_start;
use gpui::{TestAppContext, VisualTestContext};
use std::ops::Range;

const TEXT: &str = "let Alpha = 1;\nlet alpha = 2; // ALPHA\nÉcole école\n\nlet x = alphabet;\n";

#[derive(Clone, Copy, Debug)]
enum Op {
    /// Steps to the next (`true`) or previous match.
    Step(bool),
    /// Keys typed in the editor while the search stays open.
    Keys(&'static str),
}

/// (matches, current, selection) after the query and after each op.
type Seen = Vec<(Vec<Range<usize>>, Option<usize>, (usize, usize))>;

fn look(
    view: &gpui::Entity<super::code_editor_harness::Host>,
    vcx: &mut VisualTestContext,
    engine: Engine,
) -> (Vec<Range<usize>>, Option<usize>) {
    match engine {
        Engine::Ours => ours(view, vcx).read_with(vcx, |i, _| {
            (i.search_matches().to_vec(), i.search_current())
        }),
        Engine::Theirs => theirs(view, vcx).read_with(vcx, |s, _| {
            let m = &s.search_session().matcher;
            let ranges = m.matched_ranges().to_vec();
            let current = (!ranges.is_empty()).then(|| m.current_match_index());
            (ranges, current)
        }),
    }
}

fn run(cx: &mut TestAppContext, engine: Engine, query: &str, ops: &[Op]) -> Seen {
    let (view, vcx) = open(cx, Spec::new(engine, TEXT));
    let mut seen = Seen::new();
    // As the preview asks: the query, then back and forth so the match it started at is current and shown.
    match engine {
        Engine::Ours => ours(&view, vcx).update(vcx, |i, cx| i.set_search(query, cx)),
        Engine::Theirs => theirs(&view, vcx).update(vcx, |s, cx| {
            s.set_search_query(query, true, cx);
            if s.previous_search_match(cx).is_some() {
                s.next_search_match(cx);
            }
        }),
    }
    vcx.run_until_parked();
    let (m, c) = look(&view, vcx, engine);
    seen.push((m, c, selection(&view, vcx)));
    for &op in ops {
        let forward = match op {
            Op::Keys(k) => {
                // `mod-up` is the text's start: cmd-up on macOS, ctrl-home elsewhere (ctrl-up is bound by neither).
                let k = k.replace("mod-up", to_start()).replace("mod-", &cmd(""));
                vcx.simulate_keystrokes(&k);
                vcx.run_until_parked();
                let (m, c) = look(&view, vcx, engine);
                seen.push((m, c, selection(&view, vcx)));
                continue;
            }
            Op::Step(forward) => forward,
        };
        match engine {
            Engine::Ours => ours(&view, vcx).update(vcx, |i, cx| i.search_step(forward, cx)),
            Engine::Theirs => theirs(&view, vcx).update(vcx, |s, cx| {
                match forward {
                    true => s.next_search_match(cx),
                    false => s.previous_search_match(cx),
                };
            }),
        }
        vcx.run_until_parked();
        let (m, c) = look(&view, vcx, engine);
        seen.push((m, c, selection(&view, vcx)));
    }
    seen
}

#[gpui::test]
fn matches_and_steps_are_theirs(cx: &mut TestAppContext) {
    use Op::{Keys, Step};
    let ops = [
        Step(true),
        Step(true),
        Step(true),
        Step(true),
        Step(false),
        Step(false),
        // "x" before "let Alpha" moves every match; deleting the "l" of "Alpha" ends that match.
        Keys("mod-up x"),
        Step(true),
        Keys("mod-up right right right right right right right backspace"),
        Step(true),
        Step(false),
    ];
    for query in ["alpha", "ALPHA", "école", "let", "zzz"] {
        let theirs = run(cx, Engine::Theirs, query, &ops);
        crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
            .check("theirs", format!("{theirs:?}"));
        let ours = run(cx, Engine::Ours, query, &ops);
        assert_eq!(ours, theirs, "query {query:?}");
    }
}

#[gpui::test]
fn clearing_the_search_leaves_no_matches(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT));
    let input = ours(&view, vcx);
    input.update(vcx, |i, cx| i.set_search("alpha", cx));
    assert_eq!(input.read_with(vcx, |i, _| i.search_matches().len()), 4);
    input.update(vcx, |i, cx| i.clear_search(cx));
    assert!(input.read_with(vcx, |i, _| i.search_matches().is_empty()));
}
