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

/// A second update that starts before the first one's timer fires has a later deadline: it is drawn too.
#[test]
fn a_second_update_started_before_the_first_timer_fires_is_drawn_too() {
    let (terminal, _events, feed, _inputs) = Terminal::remote(80, 24, "/w/app".into());
    // The first update's timer is armed for 150 ms from now.
    feed.output(b"\x1b[?2026hFIRST");
    std::thread::sleep(Duration::from_millis(60));
    // It ends, and a second one starts with a deadline past the first timer's.
    feed.output(b"\x1b[?2026l\x1b[?2026hSECOND");
    let until = Instant::now() + Duration::from_secs(3);
    while !terminal.text().contains("SECOND") {
        assert!(Instant::now() < until, "never drawn: {:?}", terminal.text());
        std::thread::sleep(Duration::from_millis(20));
    }
}
