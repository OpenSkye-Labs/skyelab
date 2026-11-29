//! Test helpers other crates' tests share (skyelab-app's gallery, a11y and keymap tests), built for the kit's own
//! tests and with the `test-support` feature. Moved here from `button_test.rs` and `dialog_test.rs`, which re-export them.

use crate::{self as ui, Button};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, accesskit, div, px,
};
use gpui_base::test_support::{ElementSnapshot, snapshots};

/// gpui-component's init, the bundled themes and the kit's keys: what a kit test window needs.
pub fn setup(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        ui::bind_keys(cx);
    });
}

/// The window's content: one tab stop, "Behind", and a line of selectable text.
pub struct Behind {
    pub focus: FocusHandle,
}

impl Render for Behind {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_4()
            .child(
                div()
                    .id("behind")
                    .role(accesskit::Role::Button)
                    .aria_label("Behind")
                    .track_focus(&self.focus)
                    .on_click(|_, _, _| {})
                    .child("Behind"),
            )
            .child(div().debug_selector(|| "behind-text".into()).child(
                gpui_base::SelectableText::new("behind-text", "Text behind the dialog"),
            ))
    }
}

/// A window built the way SkyeLab builds every window (`ui::window_root`), holding [`Behind`].
pub fn window(cx: &mut TestAppContext) -> (Entity<Behind>, &mut VisualTestContext) {
    setup(cx);
    let behind = cx.update(|cx| {
        cx.new(|cx| Behind {
            focus: cx.focus_handle().tab_stop(true),
        })
    });
    let content = behind.clone();
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.run_until_parked();
    (behind, vcx)
}

/// Opens a dialog titled `title`: a line of text, Cancel and Rename.
pub fn open(vcx: &mut VisualTestContext, title: &'static str) {
    vcx.update(|window, cx| {
        ui::open_dialog(window, cx, move |dialog, _, _| {
            dialog
                .title(title)
                .w(px(420.))
                .child(div().child("Name it."))
                .footer(
                    ui::dialog_footer()
                        .child(ui::dialog_cancel("cancel"))
                        .child(Button::new("ok").label("Rename").on_click(|_, _, _| {})),
                )
        })
    });
    vcx.run_until_parked();
}

/// Lets a closing dialog's fade run out.
pub fn settle(vcx: &mut VisualTestContext) {
    vcx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    vcx.run_until_parked();
}

pub fn tree(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| snapshots(window))
}

/// The labels of the dialog nodes in the tree, sorted (snapshots come in no particular order).
pub fn dialogs(vcx: &mut VisualTestContext) -> Vec<String> {
    let mut labels: Vec<String> = tree(vcx)
        .iter()
        .filter(|s| s.role() == Some(accesskit::Role::Dialog))
        .map(|s| s.label().unwrap_or_default().to_owned())
        .collect();
    labels.sort();
    labels
}
