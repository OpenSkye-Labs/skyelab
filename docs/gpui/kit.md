# GPUI rules: SkyeLab's own UI kit

Part of [docs/gpui.md](../gpui.md). SkyeLab draws every control from its own kit in `crates/skyelab-ui/src/`, which
we design and improve ourselves. It replaced gpui-component, gpui-base and gpui-kit-assets stage by stage, and
stage 8k removed them; `scripts/check-kit-crates.sh` (CI and the local gate) keeps them out of the desktop tree
(gpui-base comes in only through gpui-webview, for the browser pane). A missing piece is built here, in the kit.

## The kit is its own crate

- `skyelab-ui` holds the kit; the app's `src/ui/mod.rs` is `pub use skyelab_ui::*;` plus what names app code (the UI
  Gallery, `themes::ansi` for the terminal, the tests that draw Settings or read the keymap). Local items there shadow
  the glob, which is how the app's `ui::themes` and `ui::install_theme` add to the kit's. Kit code never names the app;
  it calls back through a global hook instead (`themes::OnShow`, which the app's `install_theme` sets).
- **`cfg(test)` stops at the crate line:** app tests link the kit built without it. A kit branch an app test relies on
  (`motion::follow_reduce_motion` skipping the host's Reduce Motion, a text input always building its a11y runs, the
  test-only accessors app tests call, `debug_renders`' per-thread counts) is `cfg(any(test, feature = "test-support"))`,
  and the app's dev-dependency turns `test-support` on. Normal builds never do. Keep a kit-only test record
  `cfg(test)`: under the feature alone it is written and never read, a dead-code error with `-D warnings`.
- Helpers app tests share with kit tests live in `skyelab-ui/src/test_support.rs` (`setup`, the dialog test window).
- No file under `crates/` but a `Cargo.toml` dependency line names the old kit's crates, in any spelling (code,
  comments, `clippy.toml`, records): `kit_boundaries_test` fails on one.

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
  (`SkyeDialog`).
- **Overlays** draw through `deferred(..).with_priority(..)` and `anchored(..)`: SkyeLab's own overlays 1–2, dialogs 50,
  popups and toasts 100. Nothing positions an overlay by hand from window coordinates it guessed.
- **Accessibility** is part of the component: role, name, state, a Click action (accessibility.md). Register what tests
  read with `ui::TestSupportExt::test_support()` (before `track_focus`) and `ui::test_support::snapshots(window)`. An
  entry lives in the element's element state: it leaves once the element is no longer drawn and stays while a cached
  view is reused, so nothing clears it per frame (a per-frame registry would lose a reused view's entries). In a
  normal build `.test_support()` returns the element itself.
- **Tests** are `#[gpui::test]` with `TestAppContext` / `VisualTestContext`. Behavior is tested through the keystroke or
  the action, never by calling the handler. A behavior a test guards is shown to fail once by breaking it (a mutation
  probe) before the test counts.
- **Frozen records** (stage 8j): the old parity tests compare our kit with recorded reference output;
  [kit-frozen.md](kit-frozen.md).
- **References:** GPUI's own source and examples (Apache-2.0) for how; Zed's `ui`, `workspace` and `editor` crates are
  patterns to learn from, not to copy (GPL-3.0); T3 Code for the look (CLAUDE.md). gpui-component's source (0.11) may be read
  for how a piece behaved before it was ours; nothing is pasted from it, except the client window frame (`ui::window_border`, ported in 8j
  from its `window_border.rs`, Apache-2.0, credited in NOTICE.md).

## Theme (`ui/theme.rs`, `ui/theme_load.rs`, `ui/themes.rs`)

- Views read colors, fonts and sizes from `crate::ui::ActiveTheme` (`cx.theme()`), which is our `ui::Theme`. There is no
  other theme in the app.
- `theme_load::resolve(json, dark, settings)` builds a `Theme` from a family file with the accent and sizes written in
  (`themes::adjust`). Colors are hex (`#rgb`, `#rrggbb`, `#rrggbbaa`); anything else is a load error naming the theme
  and key, never a silent default. A field a view needs and the files lack goes into every family file first.
- `theme_match_test` holds every family, mode and accent at the colors the old kit's theme resolved (frozen records).
- Before `install_theme` (a test that doesn't need one), `Theme::global` is the default family's light theme.

## Layout and icons (`ui/layout.rs`, `ui/icon.rs`, `ui/icons.rs`)

- Rows and columns are `crate::ui::h_flex()` (centers children on the cross axis) and `ui::v_flex()` (stretches
  them).
- Icons are `ui::Icon::new(SkyeIcon::…)`: the text size and text color around it unless `.size_*()` / `.text_color()`
  say otherwise, and it never shrinks in a crowded row. Size steps: `size_3` (12 px, was `xsmall()`), `size_3p5`
  (14 px, was `small()`), `size_4`. A new glyph is an SVG in `icons/ui/` plus a line in `icons.rs`.
- `AppAssets` serves only our own files (icons, provider logos, brand marks): a path nothing of ours draws loads
  nothing (`assets_own_test`).

## Headless button (`ui/pressable.rs`)

- `ui::Pressable` is what presses like a button under `ui::Button`, `Switch`/`Checkbox`, `SegmentedControl`/`Tabs`
  items and the Appearance cards: role (Button unless `.role(..)`), name, a focus handle keyed under its id (or the
  caller's, `.track_focus(..)`, which `ui::focus_scroll::track_button` passes), a tab stop, and Enter/Space and the
  a11y Click through GPUI's own `on_click` (keyboard clicks fire on key-up). Build a new pressable control on it.
- Disabled: no click, a left press stops at it (a row around it gets none), no hover or active style (its `hover` /
  `active` are kept apart for that; `group_hover`/`group_active` are not, so add them the same way before using
  them), and the a11y node is marked disabled. A disabled button that holds focus keeps tracking it until focus
  moves, or Tab and Shift-Tab would have nowhere to start from.
- Its own centering and line height of 1 go first and the caller's style last, so a column card or a start-aligned
  switch overrides them. `pressable_parity_test` checks all of this against frozen records of gpui-base's headless `Button`.

## Menus and popovers (`ui/menu.rs`, `ui/menu_render.rs`, `ui/dropdown.rs`, `ui/popover.rs`)

- A menu is a `ui::PopupMenu` entity (`PopupMenu::build(window, cx, |menu, window, cx| ..)`): rows from `item`, `menu`
  (dispatches an action to `action_context`), `menu_with_disabled`, `menu_with_check`, `menu_with_icon`, `label`,
  `separator`, `submenu`; `checks_right()` moves checks to the row's end. `PopupMenuItem::element(name, ..)` draws its
  own row and must be named. It emits `DismissEvent` when it closes and gives focus back to what had it when it was
  built, unless a pick moved focus on.
- Keys live in the `SkyeMenu` context (`ui::bind_keys`): Up/Down skip labels, separators and disabled rows and wrap;
  Right opens a submenu (a hover opens it too), Left closes only it; Enter picks; Escape closes the whole chain.
- `Button::dropdown_menu(..)` / `dropdown_menu_with_anchor(..)` open a menu from a button through `ui::Popover`,
  which keeps the menu while open and gives focus back to what had it before the press (a press on a button never
  takes focus, so a pick leaves you typing where you were). `.on_open_change(|open, window, cx| ..)` on the
  `DropdownMenu` hears every open and close (a pick, Escape, a press outside or on the button again): it is called
  from the popover's `set_open`, never from the menu's dismiss, which misses the last two.
- `.context_menu(|menu, window, cx| ..)` (`ui/context_menu.rs`, `ContextMenuExt`) opens a menu at the pointer on a right
  press inside any element with an id (the open menu is kept under it), which keeps its own layout. Its listener goes in
  before the children paint, so a child that stops the press (the terminal handing it to a program that reads the mouse)
  keeps it. The menu is built after the press is dispatched, so it gives focus back to what the press focused; a dismiss
  of an older menu (the press outside that opened this one) leaves the new one open.
- `ui::Popover::new(id).trigger(|open| ..).content(|window, cx| ..)` draws its content in a deferred layer at
  priority 100 (`menu::POPUP_PRIORITY`, above dialogs), anchored to the trigger with an 8 px window margin; a click
  toggles it, a press outside or Escape closes it. `ui::HoverCard` opens after its open delay on hover and stays
  while the pointer is on the trigger or the card.
- One open at a time (`ui/one_open.rs`, #253): `Popover::set_open(true)` and `PopupMenu::build` claim the window's
  popup record, which closes every open menu or popover that doesn't contain the new one's opener (its trigger, else
  the pointer), so a field's menu inside a picker keeps the picker. Don't rely on `on_mouse_down_out` for this: an
  accessibility press (VoiceOver, AXPress) dispatches the trigger's `Toggle` with no mouse-down at all, which is how
  Saved views and Projects stacked. Submenus and a dropdown's own menu use `build_unclaimed`.
- `menu_danger(label, action)` (or `PopupMenuItem::danger()`) draws a row in the danger color; put it last, behind a
  separator, as T3 does with Delete.
- GPUI has no `aria_disabled`: wrap the element last with `a11y_disabled(el, disabled)` (`ui/a11y_disabled.rs`).

## Dock (`ui/dock/`)

See [kit-dock.md](kit-dock.md).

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

## Motion (`ui/motion.rs`, `ui/motion_spring.rs`)

- Springs and timed moves are ours: `ui::motion::spring(id, target, SPRING_PX, ..)` (on GPUI's `SpringConfig`) and
  `transition(id, f32, Transition::new(FADE_FAST).ease(ease_out_quad_bezier), ..)`, each keyed element state. A
  retarget carries the spring's velocity; a transition sent back to where its running move began returns in the share
  of the time it had covered (CSS's rule). `Spring`'s `Debug` prints as the old kit's did
  (frozen).
- Tests retarget one frame after the last draw (`motion_own_test`'s `Rig::retarget`): a retarget at zero elapsed time
  can't tell a spring stepped toward the old target from one stepped toward the new.

## Small leftovers (stage 8c)

- Ours, not the old kit's: `ui::color::mix_oklab(a, b, factor)` (GPUI's own `Hsla::opacity` covers
  the rest of `Colorize`), `ui::Kbd`'s key spelling (`kbd::format_on`, both platforms, Escape always "Esc"),
  `ui::on_prepaint(callback)` (a child; it reports the parent's box inside its border), `ui::CursorBlink`,
  `FontWeight::MEDIUM` instead of `StyledExt`. `leftovers_parity_test` holds each at theirs (frozen).

## Markdown skin

See [kit-markdown.md](kit-markdown.md): `ui::markdown`, `ui::HighlightTheme`, code fence colors, the markdown model.

## Small pieces (`ui/spinner.rs`, `ui/copy_button.rs`, `ui/status_bar.rs`, `ui/toast.rs`)

- Toasts (`ui/toast.rs`): every toast has a lifetime, `AUTOHIDE` (5 s) or `ACTION_LIFETIME` (10 s, T3's visible
  time for its git action toasts) when it has an action; `autohide(false)` is the only sticky one. The clock counts
  only while `cx.active_window()` is the toast's window (T3 pauses on blur), and a hovered toast waits past its time.
  `live_while(f)` closes it once `f` turns false (an Undo whose change was overtaken, #67). `layer_at(window, right,
  cx)` keeps the stack `right` in from the edge: the workspace passes its right dock and the details card, so a toast
  never covers their controls.

- `ui::Spinner` turns its glyph (`SkyeIcon::Loader`, or `.icon(..)`) as a scene animation through `Icon::timed`
  (`TimedTransformation::rotation`), so no view re-renders while it turns; GPUI draws it still under reduce motion, so
  it needs no check of its own (docs/gpui/animation.md).
- Parity tests render at a 14 px rem (`window.set_rem_size`), as `WindowRoot` does in the app: a fixed
  `px` size can match theirs at the test's default 16 px rem and still be off by 2.5 px on screen.
- `ui::CopyButton` keeps its copied flag in `window.use_keyed_state` under its id, so give each one an id unique among
  its siblings; one flag picks the check icon and the "Copied" description.
- `ui::StatusBar` centers its middle children only when both ends hold items, pushes them to the end after a left
  alone, and starts them otherwise.
- OS notifications: GPUI keeps one response handler for the whole app, the last one registered. `ui::init` registers
  ours (`toast::init_system`), and `lib.rs` calls `ui::init`; a test reads `lib.rs` for it. Our tags start `skyelab/notification/`; a click on any other tag runs nothing, and only the newest 100 are
  remembered.

## Command list (`ui/command_list.rs`)

In [command-list.md](command-list.md): `ui::CommandList`, its rows, `ListState` traps, one pick per gesture.

## Sideways scrollers (`ui/edge_fade.rs`)

- **Every sideways scroller draws an edge cue** (#199, T3's `scrollFade`): `ui::edge_fade::edge_fades(handle, past,
  color, window)` gives a fade for each edge with hidden content and a paint-time check that redraws when they are
  stale. Track the scroller with a `ScrollHandle` (kept across frames: `window.use_keyed_state` where the element
  is rebuilt each frame, as a markdown table) and lay the fades in a `relative` box around it, inside any border.
  `edge_fade_rule_test` fails on a file that calls `overflow_x_scroll`/`overflow_scroll` without `edge_fades`,
  unless its short exception list names it with the reason (the zoomed image viewer).
- **A one-line text clipped at its box fades out too** (#211, a Changes diff line with wrap off):
  `ui::edge_fade::cut_fade(text, color)` in a `relative` box the text fills shapes it at paint and draws the right
  fade only when it is cut. `color` is what is under the text (the page blended with a row tint), never the tint
  alone, or the fade reads as a lighter band.
- **A tall column cut at the window's foot fades too** (#254, the Settings nav at 900 × 720 cut "Connected apps" in
  half with Privacy and About below it, no sign of more): `ui::edge_fade::vertical_fades(handle, color, window)` is
  the same cue top and bottom, up to 48 px (`VERTICAL_FADE`): a 24 px fade sat wholly in the gap between nav groups
  and dimmed nothing. Wrap the scroller in a `relative` box with the fades and the check beside it; the
  overlay scrollbar alone fades out when idle, so it doesn't count as a cue. Settings' nav and body use it. A `ListState`
  list uses `list_bottom_fade` (#253) instead.
- **A dock tab scrolled out sideways answers ScrollIntoView** by scrolling the strip to it (#201): its clipped AX
  bounds are zero-wide there, and a client such as agent-desktop scrolls a control in before it presses it. The
  kit's generic handler turns only a vertical wheel. The strip itself is a TabList named by its side
  ("Right panel tabs").

## Scrollbar and bounce (`ui/scrollbar.rs`, `ui/scroll_bounce.rs`)

In [scrollbar.md](scrollbar.md): `ui::Scrollbar`, `ui::ScrollBounce`, the mode, the fade, their tests.

## Text input

In [text-input.md](text-input.md): `ui::TextInput` / `ui::TextField`, text areas, inline tokens, read-only, the paste hook.

## Windows

Every window, test windows included, is built with `cx.new(|cx| ui::window_root(content, window, cx))`: our
`WindowRoot` is the window's root view, with nothing around it. It draws the client-side frame when GPUI gives the
window client decorations (`ui::window_border`, Linux Wayland without server decorations: shadow, 1 px border,
resize bands; keeps the `window-backdrop` > `root` ids either way), binds Tab (keyboard.md), sets the rem to the
theme's font size, right-aligns text under a right-to-left system language, and on macOS patches GPUI's window class
once so Accessibility hit tests reach the content (windows.md). Its content, then the selection and dialog layers,
sit inside. `DialogLayer::of` reads `window.root::<WindowRoot>()`.

## Text selection

In [kit-selection.md](kit-selection.md).

## Dialogs (`ui/dialog.rs`, `ui/dialog_layer.rs`)

- Open one with `ui::open_dialog(window, cx, |dialog, window, cx| dialog.title(..).w(..).child(..).footer(..))`; the
  closure runs every frame while it is open. Close the top one with `ui::close_dialog`; `ui::has_active_dialog` says
  whether one is up.
- The window's `DialogLayer` owns the backdrop (a click closes the top dialog), Esc, the focus trap (Tab / Shift-Tab step
  the window's tab stops until focus is back inside), focus moved in on open and given back on close, clearing a text
  selection behind it, and the fade (`motion::FADE` in, `FADE_OUT` out; `DialogEntrance::None` for none).
- A dialog is a `Role::Dialog` node named by its title, and its ✕ is "Close <title>". One with no heading (the palette's
  card) names itself with `accessibility_label`: the layer's fallback "Dialog" says nothing (#201).
- Closing never runs the dialog's build closure: it is often closed from inside an update of the entity that closure
  reads. `on_close` and the entrance come from the dialog's last frame, so a dialog closed before it ever drew doesn't
  call its `on_close`.
