//! Acceptance (#238.5): in the Changes panel at its default width the GitHub sign-in note reads on at most two lines,
//! with the Sign in button under it (it wrapped to four lines of two words beside the button).

use super::git_menu_signin_test::node;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use super::GhBin;
use gpui::{TestAppContext, px, size};
use std::path::Path;

#[gpui::test]
fn the_sign_in_note_sits_above_its_button_on_two_lines_at_most(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    let fake_gh = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(GhBin(fake_gh)));
    cx.simulate_resize(size(px(1940.), px(1290.)));
    send(cx);
    wait_until(cx, "thread row", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "the login read", |cx| changes.read_with(cx, |c, _| c.gh_out.is_some()));
    super::side_chat_account_cut_test::resize_dock(&ws, px(291.), cx);
    let note = cx.debug_bounds("changes-gh-note").expect("the sign-in note is drawn");
    let line = cx.update(|window, _| crate::ui::META.to_pixels(window.rem_size()) * 1.6);
    // GPUI's line height is a touch over 1.6: two lines, never three.
    assert!(note.size.height < line * 2.5, "WRAPPED: the note is {note:?}, over two lines of {line:?}");
    let button = node(cx, "Sign in to GitHub").bounds();
    assert!(button.top() >= note.bottom() - px(0.5), "the button {button:?} sits beside the note {note:?}, not under it");
}
