//! Keys in the real composer: which ones reach something above the text field, empty, holding a chip and while
//! dictating (read-only). The table was recorded on the old kit's composer (main before own UI kit 6c-2), so the
//! swap to our field must give the same answers. The field's own actions (the old kit's `input::`, our
//! `text_input::`) and no action at all both read as "-": only what an ancestor took is named. Since #328 the field
//! passes Cmd-Enter on to the composer's `SendAlternate`, which sends it (the same sends as before). And Paste as text
//! while dictating ends the dictation, keeping both (lesson 89).

use super::*;
use skyelab_core::SendShortcut;
use std::cell::RefCell;

/// The field's own keys on macOS (6a, 6b), the composer's menu and history keys, and Tab.
const KEYS: &[&str] = &[
    "backspace",
    "shift-backspace",
    "delete",
    "shift-delete",
    "escape",
    "left",
    "right",
    "shift-left",
    "shift-right",
    "home",
    "end",
    "shift-home",
    "shift-end",
    "ctrl-backspace",
    "cmd-backspace",
    "cmd-delete",
    "alt-backspace",
    "alt-delete",
    "alt-left",
    "alt-right",
    "alt-shift-left",
    "alt-shift-right",
    "cmd-left",
    "cmd-right",
    "cmd-up",
    "cmd-down",
    "ctrl-a",
    "ctrl-e",
    "cmd-shift-left",
    "cmd-shift-right",
    "cmd-shift-up",
    "cmd-shift-down",
    "ctrl-shift-a",
    "ctrl-shift-e",
    "cmd-a",
    "cmd-c",
    "cmd-x",
    "cmd-v",
    "cmd-z",
    "cmd-shift-z",
    "up",
    "down",
    "shift-up",
    "shift-down",
    "pageup",
    "pagedown",
    "tab",
    "shift-tab",
    "x",
];

/// The field's own actions (the table on main named the old kit's the same way).
const FIELD: &[&str] = &["text_input::", "text_area::"];

/// The Enter keys, pressed only where a send changes nothing later (empty), or last (dictating).
const ENTER: &str = "enter";
const SHIFT_ENTER: &str = "shift-enter";
const MOD_ENTER: &str = "cmd-enter";

/// Prompts gone so far, to the agent or into the queue.
fn sent(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> usize {
    thread.read_with(cx, |t, _| {
        let prompts = t
            .items
            .iter()
            .filter(|i| matches!(i, Item::Prompt(_)))
            .count();
        prompts + t.composer.queue.iter().count()
    })
}

fn taken_by(name: Option<&str>) -> String {
    match name {
        None => "-".into(),
        Some(n) if FIELD.iter().any(|f| n.starts_with(f)) => "-".into(),
        Some(n) => n.into(),
    }
}

/// Puts the prompt in `state` (dictating starts the fake mic and hears "said").
fn enter_state(state: &str, thread: &Entity<ThreadView>, h: &Handles, cx: &mut VisualTestContext) {
    match state {
        "empty" => type_at(thread, "", 0, cx),
        "chip" => {
            thread.update_in(cx, |t, window, cx| {
                t.set_prompt("see @a.rs now", window, cx);
                t.prompt.update(cx, |p, cx| p.set_selected_range(9..9, cx));
                t.focus_prompt(window, cx);
            });
        }
        _ => {
            type_at(thread, "", 0, cx);
            cx.simulate_keystrokes(MIC_KEY);
            wait_until(cx, "started", |_| h.live() == 1);
            h.say("said", false, cx);
        }
    }
    cx.run_until_parked();
}

fn leave_state(thread: &Entity<ThreadView>, h: &Handles, cx: &mut VisualTestContext) {
    thread.update_in(cx, |t, window, cx| {
        t.end_dictation(cx);
        t.composer.menu = None;
        t.set_prompt("", window, cx);
        t.focus_prompt(window, cx);
    });
    cx.run_until_parked();
    wait_until(cx, "mic off", |_| h.live() == 0);
}

#[gpui::test]
fn keys_reach_the_same_places_as_in_the_old_composer(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    let h = install(Fake::default(), cx);
    let last: Rc<RefCell<Option<String>>> = Rc::default();
    let _watch = cx.update(|_, cx| {
        let last = last.clone();
        cx.observe_keystrokes(move |e, _, _| {
            *last.borrow_mut() = e.action.as_ref().map(|a| a.name().to_owned())
        })
    });
    let mut rows: Vec<String> = Vec::new();
    let with_enter: Vec<&str> = KEYS
        .iter()
        .copied()
        .chain([ENTER, SHIFT_ENTER, MOD_ENTER])
        .collect();
    let dictating: Vec<&str> = KEYS.iter().copied().chain([SHIFT_ENTER]).collect();
    // A key that sends goes last: the turn it starts changes what later keys see.
    let groups: [(&str, SendShortcut, &[&str]); 6] = [
        ("empty", SendShortcut::Enter, &with_enter),
        ("chip", SendShortcut::Enter, KEYS),
        ("dictating", SendShortcut::Enter, &dictating),
        (
            "dictating/mod-enter",
            SendShortcut::ModEnter,
            &[ENTER, SHIFT_ENTER],
        ),
        ("dictating", SendShortcut::Enter, &[ENTER]),
        ("dictating", SendShortcut::Enter, &[MOD_ENTER]),
    ];
    for (state, shortcut, keys) in groups {
        cx.update(|_, cx| prefs::edit(move |t| t.send_shortcut = shortcut, cx))
            .detach();
        cx.run_until_parked();
        for &key in keys {
            enter_state(state, &thread, &h, cx);
            cx.write_to_clipboard(gpui::ClipboardItem::new_string("P".into()));
            *last.borrow_mut() = None;
            let before = sent(&thread, cx);
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            let taken = taken_by(last.borrow().as_deref());
            let gone = sent(&thread, cx) - before;
            rows.push(format!(
                "{state} {key} {taken} {:?} sent {gone}",
                prompt(&thread, cx).0
            ));
            leave_state(&thread, &h, cx);
        }
    }
    let got = rows;
    let want: Vec<String> = GOLDEN
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let diff: Vec<_> = got.iter().zip(&want).filter(|(g, w)| g != w).collect();
    assert!(
        diff.is_empty() && got.len() == want.len(),
        "keys reach other places than in the old composer ({} rows, {} wanted):\n{diff:#?}\nall:\n{}",
        got.len(),
        want.len(),
        got.join("\n")
    );
}

#[gpui::test]
fn paste_as_text_while_dictating_ends_it_and_keeps_both(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    let h = install(Fake::default(), cx);
    type_at(&thread, "", 0, cx);
    let long = "line\n".repeat(skyelab_core::prompt::LONG_PASTE_BYTES.div_ceil(5));
    let taken = thread.update_in(cx, |t, window, cx| {
        t.attach_clipboard(&gpui::ClipboardItem::new_string(long.clone()), window, cx)
    });
    assert!(taken, "the long paste is attached");
    cx.simulate_keystrokes(MIC_KEY);
    wait_until(cx, "started", |_| h.live() == 1);
    h.say("first", false, cx);
    thread.update_in(cx, |t, window, cx| t.paste_as_text(window, cx));
    cx.run_until_parked();
    h.say("first second", false, cx);
    assert_eq!(
        prompt(&thread, cx).0,
        format!("{long}first"),
        "OUTSIDE_WRITE_OVERWRITTEN: the paste takes its chip's place, before the dictated word"
    );
    assert!(!listening(&thread, cx), "DICTATION_KEPT_GOING");
    assert_eq!(h.live(), 0, "MIC_ON_AFTER_OUTSIDE_WRITE");
}

/// Recorded on main before the swap (`keys_reach_the_same_places_as_in_the_old_composer` prints it when it differs),
/// with one row changed on purpose: Cmd-Enter while dictating was the `ComposerDictation > Input` binding's
/// `SendPrompt` on main; our read-only field reports it itself, so the field takes it (and it still sends).
const GOLDEN: &str = r#"
empty backspace - "" sent 0
empty shift-backspace - "" sent 0
empty delete - "" sent 0
empty shift-delete - "" sent 0
empty escape - "" sent 0
empty left - "" sent 0
empty right - "" sent 0
empty shift-left - "" sent 0
empty shift-right - "" sent 0
empty home - "" sent 0
empty end - "" sent 0
empty shift-home - "" sent 0
empty shift-end - "" sent 0
empty ctrl-backspace - "" sent 0
empty cmd-backspace - "" sent 0
empty cmd-delete - "" sent 0
empty alt-backspace - "" sent 0
empty alt-delete - "" sent 0
empty alt-left - "" sent 0
empty alt-right - "" sent 0
empty alt-shift-left - "" sent 0
empty alt-shift-right - "" sent 0
empty cmd-left - "" sent 0
empty cmd-right - "" sent 0
empty cmd-up - "" sent 0
empty cmd-down - "" sent 0
empty ctrl-a - "" sent 0
empty ctrl-e - "" sent 0
empty cmd-shift-left - "" sent 0
empty cmd-shift-right - "" sent 0
empty cmd-shift-up - "" sent 0
empty cmd-shift-down - "" sent 0
empty ctrl-shift-a - "" sent 0
empty ctrl-shift-e - "" sent 0
empty cmd-a - "" sent 0
empty cmd-c - "" sent 0
empty cmd-x - "" sent 0
empty cmd-v - "P" sent 0
empty cmd-z - "" sent 0
empty cmd-shift-z - "" sent 0
empty up - "" sent 0
empty down - "" sent 0
empty shift-up - "" sent 0
empty shift-down - "" sent 0
empty pageup - "" sent 0
empty pagedown - "" sent 0
empty tab skyelab_root::Tab "" sent 0
empty shift-tab skyelab_root::TabPrev "" sent 0
empty x - "x" sent 0
empty enter - "" sent 0
empty shift-enter - "\n" sent 0
empty cmd-enter skyelab::SendAlternate "" sent 0
chip backspace - "see  now" sent 0
chip shift-backspace - "see  now" sent 0
chip delete - "see @a.rsnow" sent 0
chip shift-delete - "see @a.rsnow" sent 0
chip escape - "see @a.rs now" sent 0
chip left - "see @a.rs now" sent 0
chip right - "see @a.rs now" sent 0
chip shift-left - "see @a.rs now" sent 0
chip shift-right - "see @a.rs now" sent 0
chip home - "see @a.rs now" sent 0
chip end - "see @a.rs now" sent 0
chip shift-home - "see @a.rs now" sent 0
chip shift-end - "see @a.rs now" sent 0
chip ctrl-backspace - "see  now" sent 0
chip cmd-backspace - " now" sent 0
chip cmd-delete - "see @a.rs" sent 0
chip alt-backspace - "see  now" sent 0
chip alt-delete - "see @a.rs" sent 0
chip alt-left - "see @a.rs now" sent 0
chip alt-right - "see @a.rs now" sent 0
chip alt-shift-left - "see @a.rs now" sent 0
chip alt-shift-right - "see @a.rs now" sent 0
chip cmd-left - "see @a.rs now" sent 0
chip cmd-right - "see @a.rs now" sent 0
chip cmd-up - "see @a.rs now" sent 0
chip cmd-down - "see @a.rs now" sent 0
chip ctrl-a - "see @a.rs now" sent 0
chip ctrl-e - "see @a.rs now" sent 0
chip cmd-shift-left - "see @a.rs now" sent 0
chip cmd-shift-right - "see @a.rs now" sent 0
chip cmd-shift-up - "see @a.rs now" sent 0
chip cmd-shift-down - "see @a.rs now" sent 0
chip ctrl-shift-a - "see @a.rs now" sent 0
chip ctrl-shift-e - "see @a.rs now" sent 0
chip cmd-a - "see @a.rs now" sent 0
chip cmd-c - "see @a.rs now" sent 0
chip cmd-x - "see @a.rs now" sent 0
chip cmd-v - "see @a.rsP now" sent 0
chip cmd-z - "see @a.rs now" sent 0
chip cmd-shift-z - "see @a.rs now" sent 0
chip up - "see @a.rs now" sent 0
chip down - "see @a.rs now" sent 0
chip shift-up - "see @a.rs now" sent 0
chip shift-down - "see @a.rs now" sent 0
chip pageup - "see @a.rs now" sent 0
chip pagedown - "see @a.rs now" sent 0
chip tab skyelab_root::Tab "see @a.rs now" sent 0
chip shift-tab skyelab_root::TabPrev "see @a.rs now" sent 0
chip x - "see @a.rsx now" sent 0
dictating backspace - "said" sent 0
dictating shift-backspace - "said" sent 0
dictating delete - "said" sent 0
dictating shift-delete - "said" sent 0
dictating escape skyelab::CancelDictation "" sent 0
dictating left - "said" sent 0
dictating right - "said" sent 0
dictating shift-left - "said" sent 0
dictating shift-right - "said" sent 0
dictating home - "said" sent 0
dictating end - "said" sent 0
dictating shift-home - "said" sent 0
dictating shift-end - "said" sent 0
dictating ctrl-backspace - "said" sent 0
dictating cmd-backspace - "said" sent 0
dictating cmd-delete - "said" sent 0
dictating alt-backspace - "said" sent 0
dictating alt-delete - "said" sent 0
dictating alt-left - "said" sent 0
dictating alt-right - "said" sent 0
dictating alt-shift-left - "said" sent 0
dictating alt-shift-right - "said" sent 0
dictating cmd-left - "said" sent 0
dictating cmd-right - "said" sent 0
dictating cmd-up - "said" sent 0
dictating cmd-down - "said" sent 0
dictating ctrl-a - "said" sent 0
dictating ctrl-e - "said" sent 0
dictating cmd-shift-left - "said" sent 0
dictating cmd-shift-right - "said" sent 0
dictating cmd-shift-up - "said" sent 0
dictating cmd-shift-down - "said" sent 0
dictating ctrl-shift-a - "said" sent 0
dictating ctrl-shift-e - "said" sent 0
dictating cmd-a - "said" sent 0
dictating cmd-c - "said" sent 0
dictating cmd-x - "said" sent 0
dictating cmd-v - "said" sent 0
dictating cmd-z - "said" sent 0
dictating cmd-shift-z - "said" sent 0
dictating up - "said" sent 0
dictating down - "said" sent 0
dictating shift-up - "said" sent 0
dictating shift-down - "said" sent 0
dictating pageup - "said" sent 0
dictating pagedown - "said" sent 0
dictating tab skyelab_root::Tab "said" sent 0
dictating shift-tab skyelab_root::TabPrev "said" sent 0
dictating x - "said" sent 0
dictating shift-enter - "said" sent 0
dictating/mod-enter enter - "said" sent 0
dictating/mod-enter shift-enter - "said" sent 0
dictating enter - "said" sent 0
dictating cmd-enter skyelab::SendAlternate "" sent 1
"#;
