//! A command list's rows: the pick guard and one row's element.

use super::{CommandListState, ListIx, OnConfirm, Row};
use crate::ActiveTheme as _;
use crate::TestSupportExt as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

/// One pick per shown set of rows: a double-click or a held Enter must not also pick from the rows the first pick
/// showed (Add project's account page would bind the folder).
pub(super) fn confirm(
    state: &Entity<CommandListState>,
    on_confirm: &Option<OnConfirm>,
    ix: ListIx,
    window: &mut Window,
    cx: &mut App,
) {
    if state.update(cx, |s, _| std::mem::replace(&mut s.picked, true)) {
        return;
    }
    if let Some(f) = on_confirm.clone() {
        window.defer(cx, move |window, cx| f(ix, window, cx));
    }
}

pub(super) fn row_element(
    n: usize,
    row: &Row,
    state: &Entity<CommandListState>,
    on_confirm: &Option<OnConfirm>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    match row {
        // T3's group label: `px-2 py-1.5 text-xs`, with `pt-1.5` more above all but the first.
        Row::Heading(label, first) => div()
            .debug_selector(|| "command-heading".into())
            .w_full()
            .px(px(8.))
            .pt(px(if *first { 6. } else { 12. }))
            .pb(px(6.))
            .text_size(crate::META)
            .line_height(px(16.))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .child(label.clone())
            .into_any_element(),
        Row::Item(ix, item) => {
            let ix = *ix;
            let selected = state.read(cx).selected == Some(ix);
            // Foreground at 9% (T3's command-item highlight), not the theme's accent: that is a step of 2-4% on a
            // popover in most themes, too faint to find the selected row by.
            let fill = theme.foreground.opacity(0.09);
            let (hover, click, on_confirm) = (state.clone(), state.clone(), on_confirm.clone());
            let (press, pressed, label) = (state.clone(), item.label.clone(), item.label.clone());
            div()
                .id(("command-row", n))
                .test_support()
                .role(Role::MenuItem)
                .aria_label(item.label.clone())
                .aria_selected(selected)
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .text_size(crate::BODY)
                .rounded(crate::RADIUS_SM)
                .when(selected, |r| r.bg(fill))
                .cursor_default()
                .on_hover(move |hovered, _, cx| {
                    if *hovered {
                        hover.update(cx, |s, cx| s.hover(ix, cx));
                    }
                })
                .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                    press.update(cx, |s, _| s.pressed = Some(pressed.clone()));
                })
                .on_click(move |event, window, cx| {
                    // A row replaced between the press and the release must not be picked.
                    let pressed = click.update(cx, |s, _| s.pressed.take());
                    if matches!(event, gpui::ClickEvent::Mouse(_))
                        && (pressed.as_ref() != Some(&label) || event.click_count() > 1)
                    {
                        return;
                    }
                    click.update(cx, |s, cx| s.hover(ix, cx));
                    confirm(&click, &on_confirm, ix, window, cx);
                })
                .child((item.render)(window, cx))
                .into_any_element()
        }
    }
}
