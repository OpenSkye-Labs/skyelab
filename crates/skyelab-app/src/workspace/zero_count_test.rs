//! Acceptance (#252): a zero in a diff count (`+0`, `−0`) is drawn muted, not in its green or red: a red "−0" read
//! as something removed. The changed-files card, its file rows, the approval diff and Thread details share the rule.

use crate::ui::ActiveTheme as _;
use gpui::TestAppContext;

#[gpui::test]
fn a_zero_count_is_muted_and_a_count_keeps_its_colour(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::ui::init(cx);
        let t = cx.theme();
        assert_eq!(crate::ui::count_ink(t, 0, t.danger), t.muted_foreground, "−0");
        assert_eq!(crate::ui::count_ink(t, 0, t.success), t.muted_foreground, "+0");
        assert_eq!(crate::ui::count_ink(t, 3, t.danger), crate::ui::ink(t, t.danger), "−3");
        assert_eq!(crate::ui::count_ink(t, 16, t.success), crate::ui::ink(t, t.success), "+16");
    });
}
