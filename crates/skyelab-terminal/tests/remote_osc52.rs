//! Another machine's output is drawn by the same emulator, but it can never reach this machine's clipboard: OSC 52
//! (copy or paste) is off for a remote terminal.

use skyelab_terminal::{Event, Terminal};

#[test]
fn a_remote_shell_cannot_touch_the_clipboard() {
    let (terminal, mut events, feed, _inputs) = Terminal::remote(80, 24, "/w/app".into());
    // Copy "hi", then ask for the clipboard back.
    feed.output(b"\x1b]52;c;aGk=\x07\x1b]52;c;?\x07after");
    let mut seen = Vec::new();
    while let Ok(ev) = events.try_recv() {
        seen.push(format!("{ev:?}"));
        assert!(
            !matches!(ev, Event::ClipboardStore(..) | Event::ClipboardLoad(..)),
            "{seen:?}"
        );
    }
    assert!(terminal.text().contains("after"), "the rest still draws");
}
