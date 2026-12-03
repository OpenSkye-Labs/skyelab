use super::popover::Popover;
use super::{Button, PopupMenu};
use gpui::{
    Anchor, App, Context, ElementId, Focusable as _, IntoElement, RenderOnce, SharedString, Window,
};
use std::rc::Rc;

type Build = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;
type Content = Rc<dyn Fn(&mut Window, &mut App) -> gpui::AnyElement>;

#[derive(IntoElement)]
pub struct DropdownMenu {
    button: Button,
    anchor: Anchor,
    build: Build,
    on_open_change: Option<super::popover::OnOpenChange>,
}

impl DropdownMenu {
    /// Called with the new state each time the menu opens or closes (a pick, Escape, a press outside or on the button).
    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }
}

impl Button {
    /// Opens the menu `build` fills, below the button's left edge. The menu is built each time it opens.
    pub fn dropdown_menu(
        self,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> DropdownMenu {
        self.dropdown_menu_with_anchor(Anchor::TopLeft, build)
    }

    /// Like [`Self::dropdown_menu`], with the menu's `anchor` corner against the button.
    pub fn dropdown_menu_with_anchor(
        self,
        anchor: Anchor,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> DropdownMenu {
        DropdownMenu {
            button: self,
            anchor,
            build: Rc::new(build),
            on_open_change: None,
        }
    }
}

/// A button that opens `content` (a picker with its own field and rows) anchored to it, as a dropdown menu opens.
#[derive(IntoElement)]
pub struct DropdownPopover {
    button: Button,
    anchor: Anchor,
    content: Content,
    on_open_change: Option<super::popover::OnOpenChange>,
}

impl DropdownPopover {
    /// Called with the new state each time it opens or closes (Escape, a press outside or on the button).
    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }
}

impl Button {
    /// Opens `content` in a popover with its `anchor` corner against the button. Content closes it by dispatching
    /// [`super::ClosePopover`] from inside.
    pub fn dropdown_popover<E: IntoElement>(
        self,
        anchor: Anchor,
        content: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> DropdownPopover {
        DropdownPopover {
            button: self,
            anchor,
            content: Rc::new(move |window, cx| content(window, cx).into_any_element()),
            on_open_change: None,
        }
    }
}

impl RenderOnce for DropdownPopover {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id: ElementId =
            SharedString::from(format!("dropdown-popover:{:?}", self.button.element_id())).into();
        let (button, content) = (self.button, self.content);
        Popover::new(id)
            .anchor(self.anchor)
            .on_open_change_rc(self.on_open_change)
            .trigger(move |open| button.menu_open(open))
            .content(move |window, cx| content(window, cx))
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id: ElementId =
            SharedString::from(format!("dropdown-menu:{:?}", self.button.element_id())).into();
        let (button, build) = (self.button, self.build);
        Popover::new(id)
            .anchor(self.anchor)
            .on_open_change_rc(self.on_open_change)
            .bare()
            .trigger(move |open| button.menu_open(open))
            .content_with_state(move |state, window, cx| {
                if let Some(menu) = state.read(cx).menu.clone() {
                    return menu.into_any_element();
                }
                let build = build.clone();
                let menu = PopupMenu::build_unclaimed(window, cx, move |m, window, cx| {
                    build(m, window, cx)
                });
                menu.focus_handle(cx).focus(window, cx);
                state.update(cx, |s, cx| s.hold_menu(menu.clone(), window, cx));
                menu.into_any_element()
            })
    }
}
