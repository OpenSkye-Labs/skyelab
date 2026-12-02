//! Every SkyeLab window's root view: the window frame, Tab and Shift-Tab, then the window's content and the layers
//! our kit draws over it (dialogs, the selection).

use super::ActiveTheme as _;
use super::dialog_layer::DialogLayer;
use super::{focus_trap, selection, window_border};
use gpui::{
    Action, AnyView, App, AppContext as _, Context, Entity, Global, IntoElement, KeyBinding,
    Render, Styled as _, Subscription, Window, actions, div, prelude::*,
};

actions!(skyelab_root, [Tab, TabPrev]);

/// The root's key context: Tab and Shift-Tab, under every other context in the window.
pub const CONTEXT: &str = "SkyeRoot";

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Tab, Some(CONTEXT)),
        KeyBinding::new("shift-tab", TabPrev, Some(CONTEXT)),
    ]);
}

pub struct WindowRoot {
    content: AnyView,
    pub(super) dialogs: Entity<DialogLayer>,
    selection: Entity<selection::State>,
    _unfocused_tab: Subscription,
    _modal_guard: Subscription,
}

impl WindowRoot {
    /// What the window shows, under our layers.
    #[cfg(any(test, feature = "test-support"))]
    pub fn content(&self) -> &AnyView {
        &self.content
    }
}

impl Render for WindowRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        window.set_rem_size(theme.font_size);
        // AccessKit registers its node class when a client first reads the tree: patch it then (#125).
        if window.is_a11y_active() {
            skyelab_ax_sys::patch_nodes();
        }
        let selection = self.selection.clone();
        let surface = div()
            .id("root")
            .key_context(CONTEXT)
            .on_action(|_: &Tab, window, cx| focus_trap::advance_dir(window, cx, false))
            .on_action(|_: &TabPrev, window, cx| focus_trap::advance_dir(window, cx, true))
            .relative()
            .size_full()
            .font_family(theme.font_family.clone())
            .bg(theme.background)
            .text_color(theme.foreground)
            .when(is_rtl(cx), |d| d.text_right())
            // First, before any control: whether the focus moved since the last frame (`a11y_scroll`'s reveal).
            .child(
                gpui::canvas(
                    |_, window, cx| super::a11y_scroll::note_frame_focus(window, cx),
                    // A window listener, not the root's capture handler: that one runs only while the root's
                    // hitbox is hovered, and a dialog, popover or tab strip (`occlude`) covers it.
                    |_, _, window, _| {
                        window.on_mouse_event(|_: &gpui::MouseDownEvent, phase, window, _| {
                            if phase.capture() {
                                super::keyboard_ring::pressed(window, false);
                            }
                        })
                    },
                )
                .absolute()
                .size_0(),
            )
            .child(
                div()
                    .key_context(selection::CONTEXT)
                    .on_action(|_: &selection::Copy, window, cx| selection::copy(window, cx))
                    .size_full()
                    .child(selection::Layer {
                        state: selection,
                        active_layer: self.dialogs.read(cx).is_open().into(),
                    })
                    .child(selection::focus_target(&self.selection, cx))
                    // Behind an open dialog: drawn, but out of the accessibility tree (#125).
                    .child(super::a11y_hidden(
                        "window-content",
                        self.dialogs.read(cx).is_open(),
                        self.content.clone(),
                    ))
                    .child(self.dialogs.clone()),
            )
            .into_any_element();
        window_border::window_border(surface, window, cx)
    }
}

/// A window's root, as every window (tests included) builds it: `cx.new(|cx| window_root(content, window, cx))`.
pub fn window_root(
    content: AnyView,
    window: &mut Window,
    cx: &mut Context<WindowRoot>,
) -> WindowRoot {
    forward_hit_tests(window, cx);
    let handle = window.window_handle();
    // With nothing focused GPUI dispatches a key from the window's root node, above our key context, so the
    // bindings match nothing there: run a Tab no binding took, in this window, from here. A focus on a handle that
    // is no longer drawn dispatches from there too, so it counts as none and the walk starts at the top (#225).
    let unfocused_tab = cx.observe_keystrokes(move |_, event, window, cx| {
        if window.window_handle() == handle {
            super::keyboard_ring::pressed(window, true);
        }
        if event.action.is_some() || window.window_handle() != handle || focus_is_live(window, cx) {
            return;
        }
        let back = match tab_key(&event.keystroke, cx) {
            Some(back) => back,
            None => return,
        };
        window.blur(cx);
        focus_trap::advance_dir(window, cx, back);
    });
    WindowRoot {
        content,
        dialogs: cx.new(|_| DialogLayer::new()),
        selection: selection::new_state(window, cx),
        _unfocused_tab: unfocused_tab,
        _modal_guard: super::modal_guard::install(window, cx),
    }
}

/// Whether the focused element was drawn in the last frame. A handle that wasn't takes keys from the window's root,
/// above every key context, so none of the window's bindings match (#225).
pub fn focus_is_live(window: &Window, cx: &App) -> bool {
    window.focused(cx).is_some_and(|f| f.is_rendered(window))
}

/// `Some(back)` when `keystroke` is bound to Tab (`false`) or Shift-Tab (`true`).
pub fn tab_key(keystroke: &gpui::Keystroke, cx: &App) -> Option<bool> {
    let bound_to = |action: &dyn Action| {
        cx.key_bindings()
            .borrow()
            .bindings_for_action(action)
            .any(|b| b.match_keystrokes(std::slice::from_ref(keystroke)) == Some(false))
    };
    if bound_to(&Tab) {
        Some(false)
    } else if bound_to(&TabPrev) {
        Some(true)
    } else {
        None
    }
}

/// Text starts on the right when the system's language reads right to left (elements that set their own alignment
/// keep it). Read once at start-up; test runs stay left to right.
pub(super) struct Rtl(pub(super) bool);

impl Global for Rtl {}

pub(super) fn init_direction(cx: &mut App) {
    let rtl = !cx.background_executor().is_test()
        && sys_locale::get_locale().is_some_and(|locale| locale_is_rtl(&locale));
    cx.set_global(Rtl(rtl));
}

pub(super) fn is_rtl(cx: &App) -> bool {
    cx.try_global::<Rtl>().is_some_and(|r| r.0)
}

/// Whether a BCP 47 locale (`ar-EG`, `he`, `en_US`) is written right to left.
pub(super) fn locale_is_rtl(locale: &str) -> bool {
    const RTL: [&str; 12] = [
        "ar", "ckb", "dv", "fa", "he", "iw", "ks", "ps", "sd", "ug", "ur", "yi",
    ];
    let language = locale.split(['-', '_', '.']).next().unwrap_or_default();
    RTL.iter().any(|rtl| language.eq_ignore_ascii_case(rtl))
}

/// macOS: Accessibility hit tests on GPUI's windows answer with the window itself unless forwarded to its content
/// view (`skyelab_ax_sys`). The first window patches GPUI's class; if even that one adds nothing, GPUI changed.
fn forward_hit_tests(window: &Window, cx: &App) {
    static FIRST: std::sync::Once = std::sync::Once::new();
    let added = skyelab_ax_sys::forward_hit_tests(window);
    FIRST.call_once(|| {
        if cfg!(target_os = "macos") && !added && !cx.background_executor().is_test() {
            tracing::warn!("accessibility hit tests: GPUI's window class wasn't patched");
        }
    });
}
