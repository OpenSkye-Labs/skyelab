# GPUI rules: SkyeLab's own UI kit

Part of [docs/gpui.md](../gpui.md). SkyeLab draws every control from its own kit in `crates/skyelab-app/src/ui/`, which
we design and improve ourselves. gpui-component and gpui-base are on their way out, stage by stage
(`.agent/plans/2026-11-27-own-ui-kit.md`): when one of their pieces falls short, replace it with ours rather than
patching around it.

## How a kit component is built

- **Stateless controls are `RenderOnce` builders** (`Button::new(id).label(..).on_click(..)`), as Zed's `crates/ui`.
  Anything that owns state across frames (an open dialog stack, a menu's highlighted row, a text buffer, a dock
  layout) is an `Entity` that implements `Render`, made with `cx.new`, and calls `cx.notify()` only when its state
  changed.
- **Ids:** an element that is interactive or holds state has an `ElementId`, unique among its siblings; a list item
  takes its index or its own key (`.id(("row", key))`). Ids never come from display text alone: two siblings showing
  the same text would share an a11y node id (accessibility.md, "Groups of the same placeholder").
- **Keyboard:** each keyboard behavior is an `actions!` action bound in the component's own key context
  (`KeyBinding::load` for `secondary-` keys), handled with `.on_action(..)`; focus goes through `FocusHandle`s
  (`track_focus`, `Focusable`) and `focus_handle.dispatch_action`. Name the context after the component
  (`SkyeDialog`), not after a gpui-base one, which binds its own keys.
- **Overlays** draw through `deferred(..).with_priority(..)` and `anchored(..)`: SkyeLab's own overlays 1–2, dialogs 50,
  popups and toasts 100. Nothing positions an overlay by hand from window coordinates it guessed.
- **Accessibility** is part of the component: role, name, state, a Click action (accessibility.md). Register what tests
  read with `gpui_base::TestSupportExt::test_support()` (before `track_focus`) until stage 8 brings our own helper.
- **Tests** are `#[gpui::test]` with `TestAppContext` / `VisualTestContext`. Behavior is tested through the keystroke or
  the action, never by calling the handler. A behavior a test guards is shown to fail once by breaking it (a mutation
  probe) before the test counts.
- **References:** GPUI's own source and examples (Apache-2.0) for how; Zed's `ui`, `workspace` and `editor` crates are
  patterns to learn from, not to copy (GPL-3.0); T3 Code for the look (CLAUDE.md). gpui-component's source may be read
  for behavior details; nothing is pasted from it.

## Theme (`ui/theme.rs`, `ui/theme_load.rs`, `ui/themes.rs`, `ui/theme_bridge.rs`)

- Views read colors, fonts and sizes from `crate::ui::ActiveTheme` (`cx.theme()`), which is our `ui::Theme`. Never
  import gpui-component's `ActiveTheme` or `Theme`: `kit_boundaries_test` fails on it.
- `theme_load::resolve(json, dark, settings)` builds a `Theme` from a family file with the accent and sizes written in
  (`themes::adjust`). Colors are hex (`#rgb`, `#rrggbb`, `#rrggbbaa`); anything else is a load error naming the theme
  and key, never a silent default. A field a view needs and the files lack goes into every family file first.
- `theme_bridge.rs` is the only writer of gpui-component's theme, fed the same adjusted files, so that crate's widgets
  still in use match ours (`theme_match_test` checks every family, mode and accent). It never reads that theme back.
- Before `install_theme` (a test that doesn't need one), `Theme::global` is the default family's light theme.

## Layout and icons (`ui/layout.rs`, `ui/icon.rs`, `ui/icons.rs`)

- Rows and columns are `crate::ui::h_flex()` (centers children on the cross axis) and `ui::v_flex()` (stretches
  them). Never import gpui-component's or gpui-base's: `kit_boundaries_test` fails on it.
- Icons are `ui::Icon::new(SkyeIcon::…)`: the text size and text color around it unless `.size_*()` / `.text_color()`
  say otherwise, and it never shrinks in a crowded row. Size steps: `size_3` (12 px, was `xsmall()`), `size_3p5`
  (14 px, was `small()`), `size_4`. A new glyph is an SVG in `icons/ui/` plus a line in `icons.rs`.
- `SkyeIcon` implements gpui-component's `IconNamed` only in tests, for the parity tests that draw theirs.

## Headless button (`ui/pressable.rs`)

- `ui::Pressable` is what presses like a button under `ui::Button`, `Switch`/`Checkbox`, `SegmentedControl`/`Tabs`
  items and the Appearance cards: role (Button unless `.role(..)`), name, a focus handle keyed under its id (or the
  caller's, `.track_focus(..)`, which `settings::scroll::track_button` passes), a tab stop, and Enter/Space and the
  a11y Click through GPUI's own `on_click` (keyboard clicks fire on key-up). Build a new pressable control on it.
- Disabled: no click, a left press stops at it (a row around it gets none), no hover or active style (its `hover` /
  `active` are kept apart for that; `group_hover`/`group_active` are not, so add them the same way before using
  them), and the a11y node is marked disabled. A disabled button that holds focus keeps tracking it until focus
  moves, or Tab and Shift-Tab would have nowhere to start from.
- Its own centering and line height of 1 go first and the caller's style last, so a column card or a start-aligned
  switch overrides them. `pressable_parity_test` checks all of this against gpui-base's headless `Button`.

## Menus and popovers (`ui/menu.rs`, `ui/menu_render.rs`, `ui/dropdown.rs`, `ui/popover.rs`)

- A menu is a `ui::PopupMenu` entity (`PopupMenu::build(window, cx, |menu, window, cx| ..)`): rows from `item`,
  `menu` (dispatches an action to `action_context`), `menu_with_check`, `menu_with_icon`, `label`, `separator`,
  `submenu`; `checks_right()` moves checks to the row's end. `PopupMenuItem::element(name, ..)` draws its own row and
  must be named. It emits `DismissEvent` when it closes and gives focus back to what had it when it was built,
  unless a pick moved focus on.
- Keys live in the `SkyeMenu` context (`ui::bind_keys`): Up/Down skip labels, separators and disabled rows and wrap;
  Right opens a submenu (a hover opens it too), Left closes only it; Enter picks; Escape closes the whole chain.
- `Button::dropdown_menu(..)` / `dropdown_menu_with_anchor(..)` open a menu from a button through `ui::Popover`,
  which keeps the menu while open and gives focus back to what had it before the press (a press on a button never
  takes focus, so a pick leaves you typing where you were).
- `ui::Popover::new(id).trigger(|open| ..).content(|window, cx| ..)` draws its content in a deferred layer at
  priority 100 (`menu::POPUP_PRIORITY`, above dialogs), anchored to the trigger with an 8 px window margin; a click
  toggles it, a press outside or Escape closes it. `ui::HoverCard` opens after its open delay on hover and stays
  while the pointer is on the trigger or the card.
- GPUI has no `aria_disabled`: wrap the element last with `a11y_disabled(el, disabled)` (`ui/a11y_disabled.rs`).
- Never import gpui-component's or gpui-base's menu, popover or hover card: `kit_boundaries_test` fails on it.

## Dock (`ui/dock/`)

- One entity, `ui::dock::DockArea`, for the one shape SkyeLab has: a center plus a left, right and bottom dock, one
  tab group each, nothing dragged between them. `area.rs` holds panels, shown tabs, open docks, zoom and the lock;
  `resize.rs` the sizes; `group.rs` draws the structure and has the renderer traits; `Skin` is the look. The app imports
  every dock name from `ui::dock`, never from gpui-base or gpui-component (`kit_boundaries_test`).
- The resize handle (`handle.rs`) is ours: a 5 px band inside the dock's inner edge (the 1 px hairline is the dock's
  outermost pixel, 4 px of grab room inward), occluding, `ResizeColumn` / `ResizeRow` cursor. Its state (idle,
  hovered, pressed, dragging: the pill) is keyed element state (`window.use_keyed_state`), so it drops with the band
  and a dock closed mid-hover reopens at rest; it is read from the band's own hitbox, so a sheet over the band hides it. The band only starts GPUI's drag; the skin's window listeners resize, and a move
  with no button held ends a drag whose mouse-up the window never got. Mouse-only, as in T3: no role or keyboard.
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
- Sizes follow gpui-component's, so the app looks the same: the toolbar buttons are 1.25 rem (the app's rem is under
  16 px, so a pixel size moves them), tabs 32 px. `dock_engine_parity_test` draws gpui-base's
  engine under gpui-component's skin beside ours at a 14 px rem; stage 8 retires it with those crates.
- The tab bar (`tabs.rs`) is ours since stage 8f, built on `ui::TabList` (below). A plain wheel scrolls the strip
  sideways through `wheel.rs`'s `SidewaysWheel`: an invisible sibling over the strip that takes only a wheel's
  vertical lines, in the capture phase (a list above the bar would take them first), never under an occluding layer
  (an open tab menu), and lets them go on at the strip's edge. Trackpads and horizontal wheels are the strip's own
  scroll (`restrict_scroll_to_axis`). There is no edge fade, as on main. A shown tab scrolls into view instantly
  (`scroll_to_item`). `dock_tabs_parity_test` draws main's bar (a frozen gpui-base copy) beside ours.

## Tab list (`ui/tab_list.rs`)

- `TabList::new(id, len, selected, window, cx)` per frame, then `root(div)` for the list and `tab(ix, label)` per
  tab. It is the ARIA tabs keyboard with manual activation: one tab stop (the focused tab, else the
  selected one, else the first), Left/Right wrap, Home/End, Enter/Space click (GPUI's keyboard click), and moving the
  focus never selects. A press focuses the tab and stops there; a handled key stops at the list.
- The stop is picked at render, not synced in prepaint as gpui-base did: `Window::focus` refreshes the window, so the
  next frame sees the move. `id` keys the focus handles, so two lists need two ids (the dock uses the placement).
- A tab's `flex items_center justify_center line_height(1)` come first, so styles set after `tab()` win.
- A new row of tabs uses `TabList`. `ui::Tabs` (`choice.rs`, Settings) still makes every tab its own tab stop with
  no arrow keys; moving it onto `TabList` is its own change.

## Diff viewer (`workspace/diff_viewer.rs`, `workspace/diff_viewer_select.rs`)

- A whole change to read is a `DiffViewer` entity (`DiffViewer::new(path, lines, breaks, cx)`; the approval's View all):
  the approval card's rows (`diff_view::row_frame`), every line, nothing folded, only the rows in view built. Give it a
  bounded height and the focus.
- Keys live in the `SkyeDiff` context: arrows, Page Up / Down, Home, End, select all, copy. Copy gives code alone,
  tabs as tabs.
- Syntax is parsed in the background, each MultiEdit edit on its own, lines over 1,000 bytes not at all.
- Never import gpui-component's `diff`: `kit_boundaries_test` fails on it.

## Motion (`ui/motion.rs`, `ui/motion_spring.rs`)

- Springs and timed moves are ours: `ui::motion::spring(id, target, SPRING_PX, ..)` (on GPUI's `SpringConfig`) and
  `transition(id, f32, Transition::new(FADE_FAST).ease(ease_out_quad_bezier), ..)`, each keyed element state. A
  retarget carries the spring's velocity; a transition sent back to where its running move began returns in the share
  of the time it had covered (CSS's rule). Never import gpui-base's `spring`, `Spring`, `transition`, `Transition` or
  `Easing`: `kit_boundaries_test` fails on it, and on a renamed crate (`use gpui_base as ..`).
- `theme_bridge.rs` converts `SPRING` and `EASE_OUT_QUAD_POINTS` into gpui-base's types for gpui-component's
  `MotionTokens`, until its widgets go (stage 8j). `Spring`'s `Debug` prints as gpui-base's did, so `motion_test`
  still compares them.
- Tests retarget one frame after the last draw (`motion_own_test`'s `Rig::retarget`): a retarget at zero elapsed time
  can't tell a spring stepped toward the old target from one stepped toward the new.

## Small leftovers (stage 8c)

- Ours, not gpui-component's or gpui-base's: `ui::color::mix_oklab(a, b, factor)` (GPUI's own `Hsla::opacity` covers
  the rest of `Colorize`), `ui::Kbd`'s key spelling (`kbd::format_on`, both platforms, Escape always "Esc"),
  `ui::on_prepaint(callback)` (a child; it reports the parent's box inside its border), `ui::CursorBlink`
  (`theme_bridge::cursor_blink` hands it to gpui-component's inputs), `FontWeight::MEDIUM` instead of `StyledExt`.
  `leftovers_parity_test` compares each with theirs; `kit_boundaries_test`'s "8c leftovers" row bans the old names.

## Markdown skin

See [kit-markdown.md](kit-markdown.md): `ui::markdown`, `ui::HighlightTheme`, code fence colors, the markdown model.

## Small pieces (`ui/spinner.rs`, `ui/copy_button.rs`, `ui/status_bar.rs`, `ui/toast.rs`)

- `ui::Spinner` turns `SkyeIcon::Loader` through `with_animation` and `Icon::transform`; GPUI holds it still under
  reduce motion, so it needs no check of its own.
- Parity tests render at a 14 px rem (`window.set_rem_size`), as gpui-component's `Root` does in the app: a fixed
  `px` size can match theirs at the test's default 16 px rem and still be off by 2.5 px on screen.
- `ui::CopyButton` keeps its copied flag in `window.use_keyed_state` under its id, so give each one an id unique among
  its siblings; one flag picks the check icon and the "Copied" description.
- `ui::StatusBar` centers its middle children only when both ends hold items, pushes them to the end after a left
  alone, and starts them otherwise.
- OS notifications: GPUI keeps one response handler for the whole app, the last one registered. `ui::init` registers
  ours (`toast::init_system`) after `gpui_component::init`, and `lib.rs` calls only `ui::init`; a test reads `lib.rs`
  for it. Our tags start `skyelab/notification/`; a click on any other tag runs nothing, and only the newest 100 are
  remembered.
- Never import gpui-component's or gpui-base's spinner, clipboard, status bar or notification: `kit_boundaries_test`
  fails on it.

## Command list (`ui/command_list.rs`)

- `ui::CommandList::new(&state)` is built each frame by its owner, which keeps a `ui::CommandListState` entity. Rows
  come in `CommandGroup`s (an optional heading) or flat `items`; each `CommandItem` is named by its label and drawn by
  its `child`. The owner ranks the rows; the list never filters.
- The owner owns the query field and puts it in `header` (the palette's large one) or `search(&field)` (the file
  picker's, gpui-component's medium `Input` with a search icon), so the list's `SkyeCommandList` keys (Up, Down, Enter)
  reach it: the field's own bindings propagate, and GPUI then tries the next binding for the key.
- When the query changes, call `select_first()` (it picks from the rows drawn next): a redraw keeps the highlight on
  an item that still exists, so nothing else puts it back on the best row. Escape is the dialog's (`ui::DismissDialog`); capture it to go back.
- Rows sit in GPUI's `list` with `ListSizingBehavior::Infer` and `max_h` on the list itself (the measured height is
  capped there, and its padding works as scroll padding).
- `ListState` traps: an unmeasured row counts as 0 px in `scroll_to_reveal_item`, so Up from the first of 200 rows
  revealed nothing until `.measure_all()`; new rows go in with `reset` (which measures again; `splice` doesn't), the
  scroll top moved by as many rows as the highlight moved, then a reveal one draw later, once measured.
  `bounds_for_item` and the scrollbar's content size both leave out the list's padding (`PaddedList` adds it, or the
  wheel stops short of the end). Test long lists (over the 1000 px overdraw), not 30 rows.
- One pick per gesture and per shown set of rows: a click with `click_count() > 1` picks nothing, Enter picks on
  its key-down only when it isn't an auto-repeat (`Confirm` notes the row and lets the key go on, because an action
  can't see `is_held`), and after a pick nothing more picks until other rows are shown. A double-click on Add
  project's "Add <folder>" once bound the folder on the account page the first click opened.
- Hover highlights without scrolling (revealing a clipped edge row under a resting pointer would loop); keys
  reveal the highlighted row. `on_confirm` runs deferred, after the key press or click.
- Still theirs inside it: gpui-component's `Scrollbar` and gpui-base's `ScrollBounce` (stage 8), and the `Input`
  (stage 6) with its search glyph (`SkyeIcon::SearchField`, kept only for that field's look; use `Search` elsewhere). Never import gpui-component's `command` module or `IndexPath`: `kit_boundaries_test` fails on it.

## Text input

In [text-input.md](text-input.md): `ui::TextInput` / `ui::TextField`, text areas, inline tokens, read-only, the paste hook.

## Windows

Every window, test windows included, is built with `ui::window_root(content, window, cx)`: gpui-component's `Root`
(until stage 8) around our `WindowRoot`, which draws the window's content and our layers over it.

## Text selection (`ui/selection.rs`, `ui/selection/`)

- One selection per window: `selection::new_state` (kept by `WindowRoot`), `Layer` (drawn first: starts each frame,
  takes left presses), `SelectableText`, `DialogTexts` (the dialog layer draws dialogs in it, so while one is open a
  selection lives only among dialog texts), and `KeepSelection`. `band.rs` holds gpui-base 0.11's band, word and line
  rules with no window; `selection_parity_test` runs a behavior table against gpui-base's `SelectableText` at 14 px.
- A press goes to ours on our text, to gpui-base's on its text (`TextSelection::is_selectable_at`), and in blank space
  to ours while ours holds text. Known limit until 8g-2: with app text on both engines, a drag from blank space in the
  diff viewer selects timeline text.
- Not built yet (their only users are still on gpui-base): drag auto-scroll, `reveal_range`, highlights and a custom
  colour (7d-2); virtualized-row keys, `copy_with` / `clear_with` (8g-2); touch handles, the edit menu and
  gpui-component dialog scopes (8j).

## Dialogs (`ui/dialog.rs`, `ui/dialog_layer.rs`)

- Open one with `ui::open_dialog(window, cx, |dialog, window, cx| dialog.title(..).w(..).child(..).footer(..))`; the
  closure runs every frame while it is open. Close the top one with `ui::close_dialog`; `ui::has_active_dialog` says
  whether one is up. Clippy refuses gpui-component's `Dialog` and its `WindowExt` dialog calls.
- The window's `DialogLayer` owns the backdrop (a click closes the top dialog), Esc, the focus trap (Tab / Shift-Tab step
  the window's tab stops until focus is back inside), focus moved in on open and given back on close, clearing a text
  selection behind it, and the fade (`motion::FADE` in, `FADE_OUT` out; `DialogEntrance::None` for none).
- A dialog is a `Role::Dialog` node named by its title, and its ✕ is "Close <title>".
- Closing never runs the dialog's build closure: it is often closed from inside an update of the entity that closure
  reads. `on_close` and the entrance come from the dialog's last frame, so a dialog closed before it ever drew doesn't
  call its `on_close`.
