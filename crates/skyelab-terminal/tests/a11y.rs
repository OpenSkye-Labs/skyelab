//! Acceptance (#36): the terminal is in the accessibility tree as a terminal (a text area on macOS) whose value is
//! the visible screen, so a screen reader can read what the shell printed.
#![cfg(unix)]

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::{Role, TestAppContext};
use skyelab_terminal::{SpawnOptions, Terminal, TerminalView};
use skyelab_ui::test_support::snapshots;

#[gpui::test]
fn the_terminal_is_a_named_node_holding_its_screen(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        skyelab_ui::bind_keys(cx);
        skyelab_terminal::init(cx);
    });
    let (term, rx) = Terminal::spawn(SpawnOptions {
        cwd: std::env::temp_dir(),
        command: Some((
            "/bin/sh".into(),
            vec!["-c".into(), "echo hello-from-shell; sleep 30".into()],
        )),
        env: HashMap::new(),
        cols: 80,
        lines: 24,
    })
    .expect("spawn");
    let (_view, cx) = cx.add_window_view(|_, cx| TerminalView::new(term, rx, cx));
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let node = cx
            .update(|window, _| snapshots(window))
            .into_iter()
            .find(|s| s.role() == Some(Role::Terminal));
        if let Some(node) = &node
            && node.value().is_some_and(|v| v.contains("hello-from-shell"))
        {
            assert!(
                node.label().is_some_and(|l| l.starts_with("Terminal")),
                "named: {:?}",
                node.label()
            );
            return;
        }
        assert!(
            Instant::now() < deadline,
            "no terminal node holding the screen: {:?}",
            node.map(|n| (n.label().map(str::to_owned), n.value().map(str::to_owned)))
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
