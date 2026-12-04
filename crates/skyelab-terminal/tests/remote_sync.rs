//! A synchronized update (`ESC[?2026h` … `ESC[?2026l`) that never ends must not freeze a remote pane: what it held
//! shows once its deadline passes, and at once when the terminal ends.

use std::time::{Duration, Instant};

use skyelab_terminal::Terminal;

#[test]
fn a_synchronized_update_that_never_ends_shows_after_its_deadline() {
    let (terminal, _events, feed, _inputs) = Terminal::remote(80, 24, "/w/app".into());
    feed.output(b"\x1b[?2026hHELD");
    assert!(
        !terminal.text().contains("HELD"),
        "held while the update runs"
    );
    let until = Instant::now() + Duration::from_secs(3);
    while !terminal.text().contains("HELD") {
        assert!(Instant::now() < until, "never drawn: {:?}", terminal.text());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_end_shows_what_an_open_update_held_and_its_note() {
    let (terminal, _events, feed, _inputs) = Terminal::remote(80, 24, "/w/app".into());
    feed.output(b"\x1b[?2026hHELD");
    feed.ended("gone");
    let text = terminal.text();
    assert!(text.contains("HELD") && text.contains("gone"), "{text:?}");
}
