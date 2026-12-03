# Kit: dock

Part of [kit.md](kit.md).

## Dock (`ui/dock/`)

- One entity, `ui::dock::DockArea`, for the one shape SkyeLab has: a center plus a left, right and bottom dock, one
  tab group each, nothing dragged between them. `area.rs` holds panels, shown tabs, open docks, zoom and the lock;
  `resize.rs` the sizes; `group.rs` draws the structure and has the renderer traits; `Skin` is the look. The app imports
  every dock name from `ui::dock`.
- The resize handle (`handle.rs`) is ours: a 5 px band inside the dock's inner edge (the 1 px hairline is the dock's
  outermost pixel, 4 px of grab room inward), occluding, `ResizeColumn` / `ResizeRow` cursor. Its state (idle,
  hovered, pressed, dragging: the pill) is keyed element state (`window.use_keyed_state`), so it drops with the band
  and a dock closed mid-hover reopens at rest; it is read from the band's own hitbox, so a sheet over the band hides it. The band only starts GPUI's drag; the skin's window listeners resize, and a move
  with no button held ends a drag whose mouse-up the window never got. Mouse-only, as in T3: no role or keyboard.
- A closed dock draws nothing (`closed_dock_extent` is 0; the status bar's Terminal item reopens the drawer). The
  resize listeners are registered when the dock paints, so a dock dragged down to 0 px stays drawn while the drag is
  live (`DockArea::is_resizing`). Dropping it then also drops the listeners: the release is lost and the next drag
  does nothing.
- `set_overlay(Some(name))` floats the right dock over the page (`overlay.rs`, T3's right-panel sheet): the page keeps
  the whole width under a backdrop named `name` (a `Role::Button` with `on_click` and an a11y Click, since its centre
  can sit under the sheet), the page goes under `ui::a11y_hidden`, the sheet is a `focus_trap` (Tab and Shift-Tab stay in it, as in Settings)
  and carries `OVERLAY_CONTEXT` for the app's Esc binding. The app decides when (`workspace/dock_fit.rs`) and moves the focus in and back (`sync_floating`
  runs on every `LayoutChanged`, because the backdrop closes the dock on its own). The bounds a test or a fit reads
  (`dock_size`) are the sheet's width too. It slides and fades in with a dimmed backdrop; every close goes through
  `toggle_dock`, which calls the renderer's `start_close` and keeps the sheet over the page (backdrop plain, page
  back in the tree) while `closed_dock_extent` says the close still runs (#180).
- A panel implements `BasePanel` (behavior) and `Panel` (`title`, `title_suffix`, `dropdown_menu` on
  `ui::PopupMenu`, `zoom_control`, `title_bar`) and is installed with `ui::dock::panel_handle(entity)`.
- `set_active` arrives on the next tick, net of everything one update did, because a native webview shown and hidden
  in one update flashes. A removed panel hears `on_removed` instead, and a focus move made there is kept; otherwise
  the focus follows to the tab that shows next. Only a tab click moves the focus: adding, selecting and toggling
  never do, so an agent opening a browser tab can't take the keys from the composer.
- A group gets its `TabGroupRenderer` once and keeps it, because it holds the tab bar's scroll: one made per render
  snaps a wheeled bar back, one shared by groups scrolls their bars together.
- Each group is a `RenderOnce` component, not built inside `DockArea::render`: GPUI renders it once that returns, so a
  panel's title, toolbar, `focus_handle` and `closable` may read the dock while it draws. `closable` and `zoomable`
  are also asked while a close or a zoom updates the dock, so a panel must not read the dock there yet (none does). Built inline it panics ("cannot read … while it is already being updated").
- Groups are drawn by one entity, so anything keyed by element id carries the group's placement
  (`("tab-panel", placement)`), or two groups share a menu's open state.
- The "…" menu's Zoom and Close are sent as `ToggleZoom` / `ClosePanel` from the shown panel's focus handle, so a
  panel's own handler (an unsaved preview) runs before the group's. A locked dock (the workspace's) offers no Close.
- Sizes follow gpui-component's (the dock it replaced), so the app looks the same: the toolbar buttons are 1.25 rem (the app's rem is under
  16 px, so a pixel size moves them), tabs 32 px. `dock_engine_parity_test` checks ours at a 14 px rem
  against the bounds gpui-base's engine under gpui-component's skin produced (frozen records, [kit-frozen.md](kit-frozen.md)).
- The tab bar (`tabs.rs`) is ours since stage 8f, built on `ui::TabList` ([kit.md](kit.md)). A plain wheel scrolls the strip
  sideways through `wheel.rs`'s `SidewaysWheel`: an invisible sibling over the strip that takes only a wheel's
  vertical lines, in the capture phase (a list above the bar would take them first), never under an occluding layer
  (an open tab menu), and lets them go on at the strip's edge. Trackpads and horizontal wheels are the strip's own
  scroll (`restrict_scroll_to_axis`). There is no edge fade, as on main. A shown tab scrolls into view instantly
  (`scroll_to_item`). `dock_tabs_parity_test` checks ours against what main's bar (gpui-base's) drew, from frozen records.
- A panel offers Maximize as a toolbar button by default (`PanelControl::Both`); it showed only on the one panel that
  asked for it, so the button came and went as tabs changed (#260). A panel that can't zoom says so with `zoomable`.
- A closable tab draws a close × after its title (`tab.rs`). It is always laid out (the tab's width counts it), and
  only its opacity changes: shown on the active tab, and through `group_hover` on the hovered one. A hover style
  that changed display or size never lays out ([elements.md](elements.md)'s rule on
  `group_hover`). It is out of the Tab walk (`tab_stop(false)`): the strip is one roving stop, and the tab's menu and
  the close key close it from the keyboard. Its click stops propagation, or the tab's own click would select it first.
  A tab's width is its title's plus `chrome`, so `chrome` must count every pixel around the title, the tab's `gap`
  included: a 4 px gap it missed cut "Changes" to "Cha…s" in a roomy strip. `dock_tab_close_test` reads the drawn
  title back.
  In a locked area (the app's dock always is) the × closes nothing itself: it emits `DockEvent::CloseRequested`, and
  the workspace closes the tab the way its menu's Close tab does, so a busy shell or an unsaved Preview asks first. A
  kit test whose rig never locks can't see a dead ×: `tab_close_locked_test` clicks it in the app.
- The app opens right-panel tabs before the "+" tab (`Workspace::add_right_panel`), so "+" stays last; tests that
  find a tab by `dock-tab-<ix>` count from the first tool, not from "+".
