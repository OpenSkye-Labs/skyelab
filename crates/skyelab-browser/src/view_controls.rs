//! The tab's own commands: zoom, find in page and the ⋯ menu.

use futures::channel::oneshot;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _, px,
};
use skyelab_ui::{
    ActiveTheme as _, Button, SkyeIcon, TextField, TextInput, TextInputEvent, h_flex,
};

use super::BrowserView;
use crate::controls::{self, *};

/// Duplicate tab, or a private tab's popup: the host opens a user tab on this URL (`None`: a blank one), never an
/// agent tab, and a private one when this tab is private.
pub struct DuplicateTab(pub Option<String>);

impl EventEmitter<DuplicateTab> for BrowserView {}

pub(super) struct Find {
    input: Entity<TextInput>,
    missed: bool,
    /// The query last searched: a Change that leaves it as it was doesn't start over.
    searched: String,
    _sub: Subscription,
    _menu: Subscription,
}

impl Find {
    pub(super) fn menu_open(&self, cx: &gpui::App) -> bool {
        self.input.read(cx).menu_open()
    }
}

impl BrowserView {
    /// The page zoom, 1.0 being the page's own size.
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// The zoom chip's label, when the page isn't at its own size.
    pub fn zoom_label(&self) -> Option<String> {
        ((self.zoom - 1.0).abs() > 1e-6).then(|| format!("{:.0}%", self.zoom * 100.0))
    }

    fn set_zoom(&mut self, zoom: f64, cx: &mut Context<Self>) {
        // No page (it couldn't be built, or the pane closed): nothing to zoom, and its error stays on screen.
        if self.engine.is_none() {
            return;
        }
        if let Some(page) = &self.webview
            && let Err(e) = page.read(cx).set_zoom(zoom)
        {
            return self.report(Err(e.into()), cx);
        }
        self.zoom = zoom;
        cx.notify();
    }

    pub(super) fn zoom_in(&mut self, _: &BrowserZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(controls::zoom_step(self.zoom, true), cx);
    }

    pub(super) fn zoom_out(&mut self, _: &BrowserZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(controls::zoom_step(self.zoom, false), cx);
    }

    pub(super) fn zoom_reset(
        &mut self,
        _: &BrowserZoomReset,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_zoom(1.0, cx);
    }

    /// The URL of the page on screen: the one that committed last, never a pending load.
    fn page_url(&self, _: &gpui::App) -> Option<String> {
        self.committed_url.clone()
    }

    /// A new page committed: the find bar's last answer was about the old one.
    pub(super) fn page_changed(&mut self) {
        self._find_task = gpui::Task::ready(()); // a search still running on the old page answers about it
        if let Some(find) = &mut self.find {
            find.missed = false;
            find.searched.clear();
        }
    }

    /// What the URL bar shows.
    pub fn url_bar_text(&self, cx: &gpui::App) -> String {
        self.url_bar.read(cx).value().to_string()
    }

    pub(super) fn duplicate(
        &mut self,
        _: &BrowserDuplicate,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(DuplicateTab(self.page_url(cx)));
    }

    pub(super) fn copy_url(&mut self, _: &BrowserCopyUrl, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(url) = self.page_url(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(url));
        }
    }

    pub(super) fn open_external(
        &mut self,
        _: &BrowserOpenExternal,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_private() {
            return self.report(
                Err(anyhow::anyhow!(
                    "a private tab never opens in your browser; copy its URL instead"
                )),
                cx,
            );
        }
        match self
            .page_url(cx)
            .as_deref()
            .and_then(controls::external_url)
        {
            Some(url) => cx.open_url(url.as_str()),
            None => self.report(
                Err(anyhow::anyhow!(
                    "only http and https pages open in your browser"
                )),
                cx,
            ),
        }
    }

    pub(super) fn dev_tools(
        &mut self,
        _: &BrowserDevTools,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // wry has DevTools only in debug builds (its `devtools` feature calls private API on macOS); release builds
        // never register this handler.
        #[cfg(debug_assertions)]
        if let Some(page) = &self.webview {
            page.read(cx).raw().open_devtools();
            // WebKit docks the inspector across the whole host window (over the GPUI views), and a `detach` before
            // its frontend has loaded does nothing: try again a little later, in case the first was too early.
            #[cfg(target_os = "macos")]
            {
                let page = page.downgrade();
                cx.spawn(async move |_, cx| {
                    for wait in [500, 1500] {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(wait))
                            .await;
                        let detached = page.read_with(cx, |page, _| {
                            skyelab_webkit_sys::detach_inspector(&wry::WebViewExtMacOS::webview(
                                page.raw(),
                            ))
                        });
                        if detached.is_err() {
                            break;
                        }
                    }
                })
                .detach();
            }
        }
        let _ = cx;
    }

    fn set_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.menu_open = open;
        self.apply_visibility(cx);
        cx.notify();
    }

    pub(super) fn open_find(
        &mut self,
        _: &BrowserFind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.find.is_none() {
            let input = cx.new(|cx| TextInput::new(window, cx).placeholder("Find in page"));
            let sub = cx.subscribe(&input, |this, _, e: &TextInputEvent, cx| match e {
                TextInputEvent::Change => {
                    if this.find_query(cx) != this.find.as_ref().map(|f| f.searched.clone()) {
                        this.run_find(false, true, cx)
                    }
                }
                TextInputEvent::PressEnter { .. } => this.run_find(false, false, cx),
                _ => {}
            });
            let menu = cx.observe(&input, |this, _, cx| this.field_menu_changed(cx));
            self.find = Some(Find {
                input,
                missed: false,
                searched: String::new(),
                _sub: sub,
                _menu: menu,
            });
        }
        if let Some(find) = &self.find {
            find.input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
        }
        cx.notify();
    }

    pub(super) fn close_find(
        &mut self,
        _: &BrowserCloseFind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(find) = self.find.take() {
            self._find_task = gpui::Task::ready(());
            // Clear only our own match: with nothing searched, the selection is the user's.
            if !find.searched.is_empty()
                && self.loaded
                && let Ok(engine) = self.engine()
            {
                let _ = engine.find("", false, false, Box::new(|_| {}), cx);
            }
            self.field_menu_changed(cx);
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// The find bar's query, while it is open.
    pub fn find_query(&self, cx: &gpui::App) -> Option<String> {
        Some(self.find.as_ref()?.input.read(cx).value().to_string())
    }

    /// The last search found nothing.
    pub fn find_missed(&self) -> bool {
        self.find.as_ref().is_some_and(|f| f.missed)
    }

    /// Types `query` into the open find bar and searches for it.
    pub fn set_find_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = &self.find else { return };
        find.input
            .update(cx, |input, cx| input.set_value(query, window, cx));
        // set_value emits no Change.
        self.run_find(false, true, cx);
    }

    fn run_find(&mut self, backwards: bool, restart: bool, cx: &mut Context<Self>) {
        let Some(query) = self.find_query(cx) else {
            return;
        };
        // Before the first load wry queues scripts for whatever page comes next.
        if !self.loaded {
            return;
        }
        if let Some(find) = &mut self.find {
            find.searched = query.clone();
        }
        let (tx, rx) = oneshot::channel();
        let started = self.engine().and_then(|engine| {
            engine.find(
                &query,
                backwards,
                restart,
                Box::new(move |hit| _ = tx.send(hit)),
                cx,
            )
        });
        if let Err(e) = started {
            return self.report(Err(e), cx);
        }
        // A newer search replaces this task, so only the latest answer lands.
        self._find_task = cx.spawn(async move |this, cx| {
            let hit = rx.await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                if let Some(find) = &mut this.find {
                    find.missed = !hit && !query.is_empty();
                    cx.notify();
                }
            });
        });
    }

    pub(super) fn render_zoom_chip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.zoom_label().map(|label| {
            Button::new("zoom")
                .label(label)
                .xsmall()
                .ghost()
                .tooltip("Reset zoom")
                .on_click(cx.listener(|this, _, _, cx| this.set_zoom(1.0, cx)))
                .into_any_element()
        })
    }

    pub(super) fn render_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let focus: FocusHandle = self.focus.clone();
        let reopen = this.clone();
        Button::new("browser-menu")
            .icon(SkyeIcon::Ellipsis)
            .accessibility_label("Browser menu")
            .xsmall()
            .ghost()
            .square()
            .dropdown_menu_with_anchor(gpui::Anchor::TopRight, move |menu, _, cx| {
                let url = this.upgrade().and_then(|b| b.read(cx).page_url(cx));
                let no_page = url.is_none();
                let private = this.upgrade().is_some_and(|b| b.read(cx).is_private());
                let no_web = private || url.as_deref().and_then(controls::external_url).is_none();
                let menu = menu
                    .action_context(focus.clone())
                    .menu("Reload", Box::new(BrowserReload))
                    .menu("Duplicate tab", Box::new(BrowserDuplicate))
                    .menu_with_disabled("Copy URL", Box::new(BrowserCopyUrl), no_page)
                    .menu_with_disabled(
                        "Open in system browser",
                        Box::new(BrowserOpenExternal),
                        no_web,
                    )
                    .separator()
                    .menu("Find in page", Box::new(BrowserFind))
                    .menu("Zoom in", Box::new(BrowserZoomIn))
                    .menu("Zoom out", Box::new(BrowserZoomOut))
                    .menu("Actual size", Box::new(BrowserZoomReset));
                #[cfg(debug_assertions)]
                let menu = menu
                    .separator()
                    .menu("Open DevTools", Box::new(BrowserDevTools));
                menu
            })
            .on_open_change(move |open, _, cx| {
                let _ = reopen.update(cx, |b, cx| b.set_menu_open(*open, cx));
            })
            .into_any_element()
    }

    pub(super) fn render_find(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let find = self.find.as_ref()?;
        let theme = cx.theme();
        let step = |id: &'static str, icon: SkyeIcon, name: &'static str, backwards: bool| {
            Button::new(id)
                .icon(icon)
                .accessibility_label(name)
                .xsmall()
                .ghost()
                .square()
                .disabled(find.missed)
                .on_click(cx.listener(move |this, _, _, cx| this.run_find(backwards, false, cx)))
        };
        Some(
            h_flex()
                .key_context(controls::FIND_CONTEXT)
                .gap_1()
                .px_1()
                .py_1()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div().w(px(260.)).child(
                        TextField::new(&find.input)
                            .small()
                            .accessibility_label("Find in page"),
                    ),
                )
                .when(find.missed, |row| {
                    row.child(div().text_xs().text_color(theme.danger).child("No matches"))
                })
                .child(step(
                    "find-prev",
                    SkyeIcon::ChevronUp,
                    "Previous match",
                    true,
                ))
                .child(step(
                    "find-next",
                    SkyeIcon::ChevronDown,
                    "Next match",
                    false,
                ))
                .child(
                    Button::new("find-close")
                        .icon(SkyeIcon::Close)
                        .accessibility_label("Close find")
                        .xsmall()
                        .ghost()
                        .square()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_find(&BrowserCloseFind, window, cx)
                        })),
                )
                .into_any_element(),
        )
    }
}
