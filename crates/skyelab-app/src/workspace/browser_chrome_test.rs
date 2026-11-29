//! The browser tab's chrome as a user and an accessibility client reach it, on a fake page engine.

use crate::ui;
use gpui::{
    AppContext as _, Entity, Focusable as _, Modifiers, Role, TestAppContext, VisualTestContext,
};
use gpui_base::test_support::{ElementSnapshot, snapshots};
use skyelab_browser::{BrowserView, Engine, EvalDone, FindDone};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Page {
    url: RefCell<String>,
    loads: RefCell<Option<flume::Sender<String>>>,
}

impl Engine for Page {
    fn load(&self, url: &str, _: &gpui::App) -> anyhow::Result<()> {
        *self.url.borrow_mut() = url.to_owned();
        if let Some(loads) = &*self.loads.borrow() {
            loads.send(url.to_owned())?;
        }
        Ok(())
    }
    fn url(&self, _: &gpui::App) -> anyhow::Result<String> {
        Ok(self.url.borrow().clone())
    }
    fn eval(&self, _: &str, _: EvalDone, _: &gpui::App) -> anyhow::Result<()> {
        anyhow::bail!("not used here")
    }
    fn find(
        &self,
        query: &str,
        _: bool,
        _: bool,
        done: FindDone,
        _: &gpui::App,
    ) -> anyhow::Result<()> {
        done(query == "hello");
        Ok(())
    }
}

fn tab<'a>(
    url: Option<&str>,
    cx: &'a mut TestAppContext,
) -> (Entity<BrowserView>, Rc<Page>, &'a mut VisualTestContext) {
    ui::test_support::setup(cx);
    cx.update(skyelab_browser::bind_keys);
    let page = Rc::new(Page::default());
    let (tx, rx) = flume::unbounded();
    *page.loads.borrow_mut() = Some(tx);
    let engine = page.clone() as Rc<dyn Engine>;
    let browser = Rc::new(RefCell::new(None));
    let made = browser.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| BrowserView::with_engine(engine, rx, window, cx));
        *made.borrow_mut() = Some(view.clone());
        ui::window_root(view.into(), window, cx)
    });
    let browser = browser.borrow().clone().expect("the window built the tab");
    vcx.run_until_parked();
    if let Some(url) = url {
        browser
            .update(vcx, |b, cx| b.navigate(url, cx))
            .expect("the fake page loads");
        vcx.run_until_parked();
    }
    browser.update_in(vcx, |b, window, cx| b.focus_handle(cx).focus(window, cx));
    vcx.run_until_parked();
    (browser, page, vcx)
}

fn tree(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| snapshots(window))
}

fn node(vcx: &mut VisualTestContext, label: &str) -> ElementSnapshot {
    tree(vcx)
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .unwrap_or_else(|| panic!("a visible node named {label}"))
}

/// Not `node`: the toolbar has a Reload button too.
fn menu_item(vcx: &mut VisualTestContext, name: &str) -> ElementSnapshot {
    tree(vcx)
        .into_iter()
        .find(|s| s.label() == Some(name) && s.visible() && s.role() == Some(Role::MenuItem))
        .unwrap_or_else(|| panic!("a menu item named {name}"))
}

fn menus(vcx: &mut VisualTestContext) -> usize {
    tree(vcx)
        .iter()
        .filter(|s| s.role() == Some(Role::Menu) && s.visible())
        .count()
}

fn click(vcx: &mut VisualTestContext, label: &str) {
    let at = node(vcx, label).bounds().center();
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
}

fn keys(vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    vcx.run_until_parked();
}

fn browser_focused(browser: &Entity<BrowserView>, vcx: &mut VisualTestContext) -> bool {
    vcx.update(|window, cx| browser.read(cx).focus_handle(cx).is_focused(window))
}

const ROWS: [&str; 8] = [
    "Reload",
    "Duplicate tab",
    "Copy URL",
    "Open in system browser",
    "Find in page",
    "Zoom in",
    "Zoom out",
    "Actual size",
];

#[gpui::test]
fn the_toolbar_and_address_bar_are_named(cx: &mut TestAppContext) {
    let (_, _, vcx) = tab(Some("http://localhost:3000/"), cx);
    for name in ["Back", "Forward", "Reload", "Browser menu"] {
        assert_eq!(
            node(vcx, name).role(),
            Some(Role::Button),
            "{name} is a button"
        );
    }
    let address = node(vcx, "Address");
    assert_eq!(address.role(), Some(Role::TextInput));
    assert_eq!(address.value(), Some("http://localhost:3000/"));
    assert_eq!(node(vcx, "Browser menu").expanded(), Some(false));
}

#[gpui::test]
fn enter_in_the_address_bar_loads_what_was_typed(cx: &mut TestAppContext) {
    let (browser, page, vcx) = tab(None, cx);
    assert!(
        tree(vcx)
            .iter()
            .any(|s| s.label() == Some("Address") && s.value() == Some("")),
        "a blank tab's bar is empty"
    );
    click(vcx, "Address");
    vcx.simulate_input("localhost:4000/x");
    keys(vcx, "enter");
    assert_eq!(*page.url.borrow(), "http://localhost:4000/x");
    assert_eq!(
        browser.read_with(vcx, |b, cx| b.url_bar_text(cx)),
        "http://localhost:4000/x",
        "the bar shows the committed page"
    );
}

#[gpui::test]
fn the_menu_opens_named_hides_the_page_and_picks_by_keys(cx: &mut TestAppContext) {
    let (browser, _, vcx) = tab(Some("http://localhost:3000/"), cx);
    assert!(!browser.read_with(vcx, |b, _| b.menu_open()));
    click(vcx, "Browser menu");
    assert_eq!(menus(vcx), 1, "a click opens one menu");
    assert_eq!(node(vcx, "Browser menu").expanded(), Some(true));
    assert!(
        browser.read_with(vcx, |b, _| b.menu_open()),
        "the native page hides under the open menu"
    );
    for name in ROWS
        .iter()
        .chain(cfg!(debug_assertions).then_some(&"Open DevTools"))
    {
        let row = menu_item(vcx, name);
        assert_ne!(
            row.disabled(),
            Some(true),
            "{name} can be picked on an http page"
        );
    }
    let to_zoom_in = ROWS.iter().position(|r| *r == "Zoom in").expect("a Zoom in row") + 1;
    keys(vcx, &vec!["down"; to_zoom_in].join(" "));
    keys(vcx, "enter");
    assert_eq!(
        browser.read_with(vcx, |b, _| b.zoom()),
        1.1,
        "Zoom in ran once"
    );
    assert_eq!(menus(vcx), 0, "a pick closes the menu");
    assert!(
        !browser.read_with(vcx, |b, _| b.menu_open()),
        "the page shows again"
    );
    assert!(browser_focused(&browser, vcx), "focus is back on the tab");
    assert_eq!(node(vcx, "Browser menu").expanded(), Some(false));

    let chip = node(vcx, "110%");
    assert_eq!(chip.role(), Some(Role::Button));
    click(vcx, "110%");
    assert_eq!(
        browser.read_with(vcx, |b, _| b.zoom()),
        1.0,
        "the chip resets the zoom"
    );
    assert!(
        !tree(vcx)
            .iter()
            .any(|s| s.label() == Some("110%") && s.visible()),
        "no chip at 100%"
    );
}

#[gpui::test]
fn a_press_outside_or_on_the_button_again_closes_the_menu(cx: &mut TestAppContext) {
    let (browser, _, vcx) = tab(Some("http://localhost:3000/"), cx);
    let closed = |vcx: &mut VisualTestContext, how: &str| {
        assert_eq!(menus(vcx), 0, "{how} closes the menu");
        assert!(
            !browser.read_with(vcx, |b, _| b.menu_open()),
            "{how}: the page shows again"
        );
        assert_eq!(node(vcx, "Browser menu").expanded(), Some(false), "{how}");
    };
    click(vcx, "Browser menu");
    assert_eq!(menus(vcx), 1);
    click(vcx, "Address");
    closed(vcx, "a press outside");
    click(vcx, "Browser menu");
    assert_eq!(menus(vcx), 1);
    click(vcx, "Browser menu");
    closed(vcx, "a second press on the button");
    assert_eq!(browser.read_with(vcx, |b, _| b.zoom()), 1.0, "nothing ran");
}

#[gpui::test]
fn escape_closes_the_menu_and_a_blank_tab_cannot_copy(cx: &mut TestAppContext) {
    let (browser, _, vcx) = tab(None, cx);
    click(vcx, "Browser menu");
    assert_eq!(menus(vcx), 1);
    assert_eq!(
        node(vcx, "Copy URL").disabled(),
        Some(true),
        "no page, no URL"
    );
    assert_eq!(node(vcx, "Open in system browser").disabled(), Some(true));
    keys(vcx, "escape");
    assert_eq!(menus(vcx), 0, "Escape closes the menu");
    assert!(!browser.read_with(vcx, |b, _| b.menu_open()));
    assert!(browser_focused(&browser, vcx), "focus is back on the tab");
    assert_eq!(browser.read_with(vcx, |b, _| b.zoom()), 1.0, "nothing ran");
}

#[gpui::test]
fn the_find_bar_is_named_and_says_when_nothing_matches(cx: &mut TestAppContext) {
    let (browser, _, vcx) = tab(Some("http://localhost:3000/"), cx);
    keys(vcx, skyelab_browser::FIND_KEY);
    let field = node(vcx, "Find in page");
    assert_eq!(field.role(), Some(Role::TextInput));
    assert_eq!(field.focused(), Some(true), "the bar opens focused");
    for name in ["Previous match", "Next match", "Close find"] {
        assert_eq!(
            node(vcx, name).role(),
            Some(Role::Button),
            "{name} is a button"
        );
    }
    vcx.simulate_input("nope");
    vcx.run_until_parked();
    assert!(
        browser.read_with(vcx, |b, _| b.find_missed()),
        "a miss shows"
    );
    assert_eq!(
        node(vcx, "Next match").disabled(),
        Some(true),
        "nothing to step to"
    );
    keys(vcx, "escape");
    assert_eq!(
        browser.read_with(vcx, |b, cx| b.find_query(cx)),
        None,
        "Escape closes the bar"
    );
    assert!(browser_focused(&browser, vcx), "focus is back on the tab");
}

/// The page is a native view over everything in its bounds: a field's right-click menu hangs over it, so the page
/// hides while that menu is open, as for the ⋯ menu.
#[gpui::test]
fn a_fields_right_click_menu_hides_the_page(cx: &mut TestAppContext) {
    let (browser, _, vcx) = tab(Some("http://localhost:3000/"), cx);
    for field in ["Address", "Find in page"] {
        if field == "Find in page" {
            keys(vcx, skyelab_browser::FIND_KEY);
        }
        let at = node(vcx, field).bounds().center();
        vcx.simulate_mouse_move(at, None, Modifiers::none());
        vcx.simulate_mouse_down(at, gpui::MouseButton::Right, Modifiers::none());
        vcx.simulate_mouse_up(at, gpui::MouseButton::Right, Modifiers::none());
        vcx.run_until_parked();
        assert_eq!(menus(vcx), 1, "{field}: its edit menu opens");
        assert!(browser.read_with(vcx, |b, _| b.menu_open()), "{field}: the page hides under it");
        keys(vcx, "escape");
        assert_eq!(menus(vcx), 0, "{field}: Escape closes it");
        assert!(!browser.read_with(vcx, |b, _| b.menu_open()), "{field}: the page shows again");
    }
}
