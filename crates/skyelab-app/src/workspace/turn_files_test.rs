//! A finished turn lists the files its checkpoint diff changed, under its reply; a file opens the Changes tab on that
//! turn. Dividers map to checkpoint turns only while their counts line up.

use super::changes_model::Scope;
use super::thread_items::ItemsView as _;
use super::thread_model::Item;
use super::turn_files::turn_of;
use super::worktree_thread_test::{fixture, open_thread, open_thread_on, send, wait_until};
use gpui::TestAppContext;

fn done() -> Item {
    Item::Done {
        is_error: false,
        duration_ms: 1,
        cost_usd: 0.,
        total_usd: 0.,
        usage: None,
        at_ms: None,
        error: None,
        copied: false,
    }
}

#[test]
fn turn_numbers_need_matching_counts() {
    let items = vec![
        Item::Prompt("a".into()),
        done(), // 1
        Item::Prompt("b".into()),
        done(), // 3
    ];
    assert_eq!(turn_of(&items, 1, 2, 2), Some(1));
    assert_eq!(turn_of(&items, 3, 2, 2), Some(2));
    assert_eq!(
        turn_of(&items, 3, 1, 1),
        Some(2),
        "the newest divider may wait for its checkpoint"
    );
    assert_eq!(
        turn_of(&items, 1, 1, 2),
        None,
        "a divider that had no checkpoint at the last load never gets one (a turn before the repo existed)"
    );
    assert_eq!(
        turn_of(&items, 1, 3, 2),
        None,
        "a checkpoint without a divider shifts the numbers"
    );
    assert_eq!(turn_of(&items, 1, 0, 0), None);
    assert_eq!(turn_of(&items, 0, 2, 2), None, "not a divider");
}

#[test]
fn a_file_with_no_lines_to_count_says_what_it_is() {
    use skyelab_git::{ChangeKind, FileDiff, Hunk, Line};
    let file = |name: &str, kind, binary, lines: Vec<Line>| FileDiff {
        old_path: None,
        new_path: Some(name.into()),
        kind,
        binary,
        too_large: None,
        hunks: vec![Hunk {
            old_start: 0,
            old_lines: 0,
            new_start: 1,
            new_lines: lines.len() as u32,
            header: String::new(),
            lines,
        }],
    };
    let mut big = file("big.rs", ChangeKind::Added, false, vec![]);
    big.too_large = Some(6_000);
    let stats = super::turn_files::stats(
        std::path::Path::new("/repo"),
        vec![
            big,
            file("empty.txt", ChangeKind::Added, false, vec![]),
            file("logo.png", ChangeKind::Added, true, vec![]),
            file("new.rs", ChangeKind::Added, false, vec![Line::Added("x".into())]),
            file("old.rs", ChangeKind::Modified, false, vec![Line::Removed("x".into())]),
        ],
    );
    let notes: Vec<_> = stats.iter().map(|s| (s.rel.as_str(), s.note)).collect();
    assert_eq!(
        notes,
        [
            ("big.rs", Some("too large to show")),
            ("empty.txt", Some("new file")),
            ("logo.png", Some("binary")),
            ("new.rs", None),
            ("old.rs", None),
        ]
    );
}

#[gpui::test]
fn turn_files_list_each_turns_checkpoint_diff(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join(".fake-agent-edits"), "").expect("marker");
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    let files = |cx: &mut gpui::VisualTestContext| {
        thread.read_with(cx, |t, _| {
            let done = t
                .items
                .iter()
                .position(|i| matches!(i, Item::Done { .. }))?;
            let (turn, files) = t.turn_files(done)?;
            Some((
                turn,
                files
                    .iter()
                    .map(|f| (f.rel.clone(), f.added, f.removed))
                    .collect::<Vec<_>>(),
            ))
        })
    };
    wait_until(cx, "turn 1's files", |cx| files(cx).is_some());
    assert_eq!(
        files(cx),
        Some((1, vec![("agent-edit.txt".to_owned(), 1, 0)]))
    );
    assert!(cx.debug_bounds("turn-files").is_some(), "the card is drawn");

    // Opened, a file row opens Changes on turn 1 at that file.
    let key = thread.read_with(cx, |t, _| {
        let done = t.items.iter().position(|i| matches!(i, Item::Done { .. }));
        super::timeline_fold::files_key(&t.items, done.expect("divider"))
    });
    thread.update(cx, |t, cx| t.toggle_tool(&key, cx));
    cx.run_until_parked();
    // A click on the file row (not a direct call): the row itself must take it.
    let row = cx.debug_bounds("turn-file").expect("file row");
    eprintln!("PROBE before row={row:?} card={:?} mode={:?} items={}", cx.debug_bounds("turn-files"), thread.read_with(cx, |t, _| t.mode), thread.read_with(cx, |t, _| t.items.len()));
    cx.simulate_mouse_down(row.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    eprintln!("PROBE after-down views={} row={:?} card={:?} footer={:?} focused={:?}", ws.read_with(cx, |ws, _| ws.changes_views.len()), cx.debug_bounds("turn-file"), cx.debug_bounds("turn-files"), cx.debug_bounds("composer-footer"), cx.update(|w, cx| w.focused(cx).is_some()));
    cx.simulate_mouse_up(row.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    eprintln!("PROBE after-click views={} row={:?}", ws.read_with(cx, |ws, _| ws.changes_views.len()), cx.debug_bounds("turn-file"));
    cx.run_until_parked();
    eprintln!("PROBE parked views={} row={:?} items={} working={}", ws.read_with(cx, |ws, _| ws.changes_views.len()), cx.debug_bounds("turn-file"), thread.read_with(cx, |t, _| t.items.len()), thread.read_with(cx, |t, _| t.working()));
    for (i, it) in thread.read_with(cx, |t, _| t.items.iter().map(|i| format!("{:.80}", format!("{i:?}"))).collect::<Vec<_>>()).iter().enumerate() { eprintln!("PROBE item {i}: {it}"); }
    let changes = ws
        .read_with(cx, |ws, _| {
            ws.changes_views.last().and_then(|c| c.upgrade())
        })
        .expect("changes tab");
    wait_until(cx, "turn 1's diff", |cx| {
        changes.read_with(cx, |c, _| {
            c.scope == Scope::Turn(1) && c.changes.as_ref().is_some_and(|c| c.files.len() == 1)
        })
    });
    changes.read_with(cx, |c, _| {
        assert_eq!(
            c.active_file.as_deref(),
            Some(std::path::Path::new("agent-edit.txt")),
            "revealed at the file"
        )
    });
}

/// Real claude keeps its session between turns: the card shows while it is still up, not only after a reload (QA:
/// it appeared only after a restart).
#[gpui::test]
fn turn_files_show_while_the_session_lives(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join(".fake-agent-edits"), "").expect("marker");
    let (_ws, thread, cx) = open_thread_on(&f, false, "fake-claude-delegate.sh", cx);
    send(cx);
    wait_until(cx, "the turn's end", |cx| {
        thread.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Done { .. })))
    });
    wait_until(cx, "turn 1's files", |cx| {
        thread.read_with(cx, |t, _| {
            let done = t.items.iter().position(|i| matches!(i, Item::Done { .. }));
            done.and_then(|d| t.turn_files(d)).is_some_and(|(_, f)| !f.is_empty())
        })
    });
    assert!(
        thread.read_with(cx, |t, _| t.session.is_some()),
        "the agent still runs"
    );
    cx.run_until_parked();
    assert!(cx.debug_bounds("turn-files").is_some(), "the card is drawn");
}
