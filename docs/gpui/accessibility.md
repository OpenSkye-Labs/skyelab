# GPUI rules: Accessibility

Part of [docs/gpui.md](../gpui.md); the same rules apply. Every interactive control, landmark, heading, status message, and text input in SkyeLab must be legible to macOS VoiceOver and `agent-desktop`.

## 1. Use `crate::ui` primitives first

Always build controls from `crates/skyelab-ui/src/` ([components guide](../design/components.md)):
`Button`, `icon_button`, `Switch`, `Checkbox`, `SegmentedControl`, `Tabs`, `TextField`, `ui::row` / `row_surface`, `page_title`, `section_title`, `SectionHeader`, `EmptyState`, `ui::Dialog` (named by its `title`), and `ui::toast`.

These primitives automatically attach `.id(...)`, semantic AccessKit `.role(...)`, `.accessibility_label(...)` / `.aria_label(...)`, state attributes (`aria_selected`, `aria_expanded`, `toggled`, `disabled`), and click handling. Drop to raw `div()` only for pure layout or custom composite widgets that explicitly wire the full accessibility contract below.

## 2. How GPUI `0.3.14` exposes AccessKit nodes

- **Both `.id(...)` and `.role(...)` are required.** GPUI only emits an AccessKit node when an element has *both* an `ElementId` and an AccessKit `Role`. Plain strings and un-roled `div`s emit zero accessibility nodes.
- **Every interactive control needs a non-empty name.** `ui::Button`, `ui::Switch`, `ui::Checkbox`, `ui::SegmentedControl`, and `ui::Tabs` enforce this in debug builds via `debug_assert!`. Provide `.label(...)`, `.accessibility_label(...)`, or `.tooltip(...)` on every button, toggle, and choice item.
- **Stable identifiers vs spoken names:** use `.accessibility_id(...)` for stable automation/test IDs (`author_id`), and `.accessibility_label(...)` (or `.aria_label(...)` on raw `Div`) when the accessible name must differ from or clarify visible text. Use `.aria_description(...)` for secondary context (such as an account or model subtitle).

## 3. Click handlers vs `on_mouse_down` & dropdown triggers

- **Never fake clicks with `.on_mouse_down(...)`.** AccessKit registers `Action::Click` (`AXPress` in macOS Accessibility) only from `.on_click(...)` or `.on_a11y_action(Action::Click, ...)`. Elements driven only by mouse-down cannot be triggered by `agent-desktop click` or assistive technology.
- **Dropdown and popover triggers:** a `ui::Button` with `.dropdown_menu(...)` (no `.on_click`) exposes `aria_expanded(open)` and registers `Action::Click` to dispatch `popover::Toggle` to its keyed `FocusHandle`, which bubbles to the `Popover` root. Custom dropdown triggers (composer or git pickers) must likewise expose `.aria_expanded(open)` and handle click actions cleanly.
- **Dispatch only to the handle the element actually tracks.** `FocusHandle::dispatch_action` silently does nothing for a handle that isn't in the last frame's dispatch tree, and a wrapper's later `track_focus` replaces an earlier one: `ui::focus_scroll::track_button` tracks its own handle on every `ui::Button` unless given one with `.focus(..)`, which once left the dropdown's AXPress sending `Toggle` nowhere while mouse and keyboard still worked. Pass the handle down instead of making a second one, and test the press through the same closure (`dropdown_keys_test`'s `A11yPress`).

- **Disabled is a look, not only a state:** a disabled `ui::Button` draws `button::disabled_colors` (muted fill on
  filled variants, a muted ink held at 3:1, no hover) and its node is marked disabled; never fade a control to dim it
  (gpui/elements.md, #57).
- **A press with no `on_a11y_action` is a fake mouse click.** GPUI answers an AXPress on a node that registered no
  Click listener with a mouse down and up at the node's centre. That works for a control on top, but a small control
  inside another pressable one (a terminal tab's ✕ inside its dock tab) loses the click to its parent. Such a control
  handles `Action::Click` itself, calling what its `on_click` does (`terminal_tab.rs`, #36).
- **Text drawn by hand (no element per link) adds its links as synthetic nodes.** The markdown `Text` element gets an
  id and `Role::Paragraph` only when it has links, pushes one `Role::Link` per link in `a11y_synthetic_children`
  (named by its text, at its glyphs' bounds) and registers each node's Click with `window.on_a11y_action` in paint
  (`markdown/own/link_nodes.rs`). GPUI builds these only while a client is attached, so a test can't see them: check
  them live with agent-desktop.

- **Modals, focus, disclosure and row menus:** see [accessibility-modal.md](accessibility-modal.md) (#125).

## 4. `Checkbox::decorative()` inside clickable rows

When an entire row owns `.on_click(...)` (for example selectable list rows in import dialogs or file pickers) and displays a checkbox only as its visual indicator, call `.decorative()` on `ui::Checkbox`:

- Without `.decorative()`, GPUI emits a nested unnamed checkbox inside a button, and clicking the checkbox toggles the row twice (once on the checkbox, once on the row).
- `.decorative()` renders the checkbox chrome inside an un-roled layout flex so the row stays the single accessible control (and the row's label describes checked state).
- Reserve `.decorative()` strictly for visual-only checkboxes inside an already-accessible clickable parent.

## 5. Roles, states, landmarks, and labeled inputs

- **Landmarks:** wrap major regions with semantic roles and concise `aria_label`s (`Navigation` for primary rails and settings nav, `Complementary` for sidebars, `Main` for workspace center, `Region` for panels like the composer, `Search` for find bars, `Toolbar` for the status bar (never `Status` on a region holding controls: `Status` is a live region, so a screen reader re-reads all of it on every change), and `List` for structured collections like `"Threads"`).
- **Headings, status, and alerts:** mark page/section/dialog headings with `Role::Heading` (`page_title`, `section_title`, `SectionHeader`, a `ui::Dialog`'s title), empty states and non-clickable summary rows with `Role::Status`, and blocking error banners/toasts with `Role::Alert`.
- **States:** expose `.aria_selected(selected)` on tabs and selectable rows (`Role::Tab`, `Role::MenuItem`, `ui::row_surface`), `.aria_expanded(open)` on collapsibles and dropdown triggers, and `.toggled(...)` on toggle controls.
- **Names an agent can act on:** never name a control `Close`, `Minimize` or `Full Screen`; the window's traffic lights already use those names in the same tree, so `agent-desktop` can hit the wrong one (the toast's ✕ is `Dismiss notification`). A control whose visible text is its value (a dropdown showing `Every 5 minutes`, the composer's `Ask`, the footer's `No changes`) gets `.accessibility_label("What: {value}")` (`Permissions: Ask`, `Open Changes (No changes)`); the audit asks it of every dropdown trigger with a label. In Settings, `settings::widgets::setting` makes each row a `Role::Group` named by its title instead. A button repeated per item (a reply's copy and fork, a sidebar row's snooze) names its item: `Copy reply: <first words>`, `Fork from turn 3`, `Snooze: <title>, <branch>`. Settings rows do the same (`Remove binding: <folder>`, `Copy path: <path>`, `Edit account <account>`), and two
  segmented controls that share an item ("System") name theirs apart with `SegmentedControl::accessibility_prefix`
  (`Color mode: System`, `Motion: System`); `settings::a11y_names_test` holds every Settings page to it. A Settings
  dropdown (`Settings::dropdown`) takes its setting's name and reads `<setting>: <value>` (`Claude model: Default
  model`, `Fetch remote: Every 5 minutes`); `settings::a11y_text_test` fails on any dropdown named only by its value
  and on two controls sharing a role and name, with a Claude and a Codex account and connected apps on screen (#157).
- **Text a person must read is a node.** Plain text adds no node, so a screen reader never reaches it: Privacy's consent
  text was missing (#157). Settings descriptions (`widgets::heading` and `widgets::label`) are named `Role::Label`
  nodes; do the same for any paragraph a user agrees to or acts on.
- **Groups of the same placeholder:** an id derived from text (`empty-state:{title}`, `heading:{text}`) collides when siblings show the same text (every project group's `Loading…`), and GPUI's debug build panics on the duplicate a11y node id while an accessibility client is attached. Give each repeated group its own `.id(..)` (`gh-group-{id}`), so its children's ids are scoped to it. Tests never see this (GPUI's test window has accessibility off): only a live agent-desktop pass does.
- **Roles macOS reads as static text:** AccessKit's macOS adapter maps `ListBoxOption` to AXStaticText (and `ListItem`,
  `Paragraph` and `Document` to an unnamed AXGroup), so a pickable row with one of those roles reads as text and
  clients that skip unnamed groups show nothing. A row you pick is a `Role::Button` with `aria_selected`
  (`ui::row`), and a text body that must be read gets a name (#36).
- **Selected and expanded state on macOS:** AccessKit's macOS bridge reports `aria_selected` only on item roles
  (`MenuItem`, `Tab`, `TreeItem`, `RadioButton`…), never on a `Button`, and drops `aria_expanded` and `aria_level`
  altogether (accesskit_macos 0.26). So a list whose highlight matters uses item rows: `CommandList` rows are
  `MenuItem`s in a `ListBox` named by its caller (`accessibility_label`: the palette's "Commands"), which macOS reads
  as selected. A tree is a `Role::Tree` of `ui::tree_item` rows (AXOutline / AXRow, pressable and selectable): level
  and open state are set for Windows and Linux and also spoken in the row's description ("folder, expanded, level
  1"), since macOS drops them. agent-desktop doesn't print that description (AXHelp); `ElementSnapshot::level` and
  `description` test it (#106).
- **A live region holds no controls:** a row that carries a button (an MCP server's Sign in) is a named `Group`, not
  `Status`; a `Status` row is re-read whole on every change. A repeated button names its item (`Sign in to <server>`).
- **Builder names:** SkyeLab's components (`ui::Button`, `Switch`, `TextField`, `SegmentedControl`…) take `accessibility_*` (`accessibility_label`, `_id`, `_description`, `_expanded`, `_selected`); raw GPUI elements (`div()`, `h_flex()`) take GPUI's own `aria_*`. `aria_toggled` takes `bool.into()`.
- **Inputs:** every `ui::TextField` (the composer's prompt too) must call `.accessibility_label(...)` (and `.accessibility_id(...)` when helpful) so the control has a clear name independent of ephemeral placeholder text.

## 6. Never duplicate `GlobalElementId` in the same frame

GPUI (`window/a11y.rs`) panics in debug builds via `debug_assert!` if two accessible elements in the same frame share the same `GlobalElementId` (identical `.id(...)` under the same parent).

- Parameterize repeated controls, rows, cards, and tool/script items with a unique domain identifier (thread id, path, account id, section key, or tuple index) rather than a static string literal.

## 7. Verifying in the running app with `agent-desktop`

Run a throwaway debug instance with fake CLIs so real `accounts.toml`, logins, and history stay untouched:

```sh
export HOME=$(mktemp -d)
SKYELAB_CLAUDE_BIN=$PWD/crates/skyelab-app/tests/fixtures/fake-claude.sh \
SKYELAB_GH_BIN=$PWD/crates/skyelab-git/tests/fixtures/fake-gh.sh \
SKYELAB_VERIFY_THEME=dark \
  ./target/debug/skyelab
```

- **Do NOT set `SKYELAB_VERIFY_TOPMOST=1` when using `agent-desktop`.** Topmost mode opens a floating `WindowKind::PopUp` / `NonactivatingPanel`, which macOS Accessibility does not return from `agent-desktop list-windows --app skyelab`. Reserve `SKYELAB_VERIFY_TOPMOST=1` strictly for `screencapture` + `SKYELAB_VERIFY_ACTIONS`.
- Typical `agent-desktop` inspection loop:
  1. `agent-desktop list-windows --app skyelab` — capture `window_id` and confirm `accessible: true`.
  2. `agent-desktop snapshot --window-id <id> -i --compact` — confirm every interactive element has a non-empty `name`, expected role (`AXButton`, `AXCheckBox`, `AXTextField`, `AXPopUpButton`, `AXRadioButton`, `AXTab`, etc.), state, and `AXPress` (`"Click"`) action.
  3. `agent-desktop snapshot --window-id <id> --compact` — verify landmarks (`Navigation`, `Main`, `Complementary`, `Status`), headings, alerts, and status nodes.
  4. `agent-desktop click @<ref>` scrolls a control into view first (`ScrollIntoView`). GPUI `0.3.14` drops that request, so `ui::a11y_scroll` answers it: every primitive (`Button`, `Switch`, `Checkbox`, `SegmentedControl`/`Tabs` items, `ui::row`) records where it was drawn, every scroll container calls `.a11y_scroll_area()` right after `.overflow_*_scroll()` (the audit checks), and the control sends one vertical wheel event into the frontmost area spanning its columns (the area's recorder is a zero-size absolute child, so it adds no scroll range). Vertical only: a synthetic horizontal wheel event would also reach every vertical page around it, which GPUI scrolls vertically by it, so the audit refuses `.overflow_x_scroll()` / `.overflow_scroll()` outside the image viewer (which holds no controls) and a table frame (#187). A raw `div` control outside the primitives doesn't get this: build it from a primitive, or wrap it with `ui::a11y_scroll::scrolls_into_view`. Scroll areas also answer `ScrollDown` / `ScrollUp` by a page.
  5. Type with `agent-desktop set-value @<ref> "text"`: GPUI text fields expose `SetValue`, not the press-and-type `type` uses. Then click the send button by name.
     Headless `type` fails with "semantic action is unavailable": it inserts through a settable `AXSelectedText`, which
     accesskit_macos 0.26 doesn't implement. That is left unpatched on purpose (one runtime patch on the pinned bridge
     is enough to maintain), so `set-value` is the way to type into a SkyeLab field (#157).
  6. **Cached views:** GPUI `0.3.14` doesn't re-emit a reused cached view's a11y nodes, so a frame that redraws only some views would send a tree missing the rest. SkyeLab caches views only through `ui::cached_view` (no cache while an accessibility client is attached; the audit bans a bare `.cached(`), and `workspace::cached_workspace` draws the whole workspace at an opacity that alternates between 1 and the next f32 below it every frame while a client is attached. A cached view is reused only at the same opacity, so no cache under it (the dock caches every panel through `ui::cached_view`) is ever reused then, and no pixel changes. Measured on a 30 s streamed reply: p50 3.7 ms and p95 5.5 ms with agent-desktop snapshotting every 2 s, against 3.7 / 5.8 ms without; idle stays idle.
  7. **The dock** (`ui/dock/`): each tab is a Tab named by the panel (its `tab_name`, else its panel name), pressable, and the panel's title inside it adds no node (`tab_context_menu::tab_title` was a Button named like the tab, from gpui-component's unnamed tabs, so each tab read twice, #106). A lone panel's title bar has no tab, so the title there is a `Group` named by the panel (not a `Label`: a terminal's title holds buttons, which static text would hide). The zoom button is named by its tooltip and the "…" button "More actions". The tab strip scrolls sideways, so the audit lets `ui/dock/tabs.rs` skip the scroll-area rule (a vertical page there would scroll the tabs). Dialogs are ours (kit.md): named by their title, the ✕ "Close <title>".
  8. `agent-desktop click @<ref>` — exercise dropdown triggers, tabs, toggles, and dialogs and re-snapshot to confirm state transitions and newly revealed menu/panel controls.

## 8. Automated tests and static audit guardrails

- **`#[gpui::test]` limitation:** `gpui::TestWindow` does not initialize a native AccessKit tree bridge, so `window.debug_a11y_tree_json()` returns `None` in headless tests.
- **Test with kit snapshots + AccessKit node probes (`ui::a11y_test`):**
  - Use `ui::test_support::snapshots(window)` (the kit's `test-support` feature, on in skyelab-app's dev-dependencies) to inspect rendered roles, labels, descriptions, placeholders, and selected/expanded/checked/disabled states, and to dispatch real clicks / confirm actions (e.g., verifying `Button::dropdown_menu` flips `expanded` from `false` to `true`).
  - Probe `Element::a11y_role` and `Element::write_a11y_info(&mut accesskit::Node)` on concrete `ui` elements to verify `author_id`, `supports_action(Action::Click)`, `Role::Heading`, `Role::Status`, `Role::Alert`, and `ui::row`.
- **Snapshot facts to know:** a `SegmentedControl` item is a `RadioButton`, so its state reads as `checked()`, not `selected()`. A field whose editor wasn't painted this frame (scrolled or clipped out) snapshots with `role() == None` and no label; it has no native node yet, so skip role-less snapshots rather than calling them unnamed. `toast::card` alone has no click: `ToastList` adds it to the same element. Only elements registered with `.test_support()` (`ui::TestSupportExt`; our primitives do it) are in the snapshot, so plain text never is: an element whose text a test must read, such as the thread header's "Delegated by …", gets `.id(..)`, `.test_support()`, `Role::Label` and its text as `aria_label`, which also lets agent-desktop and VoiceOver read it. `snapshots` comes back in no fixed order (two windows of the same view differ): sort it before comparing two trees.
- **No real accessibility actions in tests:** GPUI's test window ignores `a11y_init`, so a test can't send an `ActionRequest`. GPUI's own Click fallback is a mouse click at the node's center, which `simulate_click` at the snapshot's `bounds().center()` reproduces; probe nodes with `write_a11y_info` to assert `supports_action(Click)` / `ScrollIntoView`, and test `on_a11y_action` bodies through the code they call (`ui::a11y_scroll`'s tests feed `wheel_toward` / `area_for` real snapshot bounds).
- **Static audit (`ui::a11y_audit_test`):** scans `crates/skyelab-app/src/` and `crates/skyelab-browser/src/` to catch any custom `.on_click(...)` or left `.on_mouse_down(...)` outside known accessible primitives (unless it is a pure `cx.stop_propagation()` bubble guard or a press that only focuses a region) that omits `.role(...)` or `.aria_label(...)` / `.accessibility_label(...)`, and any `ui::row(...)` / `row_surface(...)` call missing `.aria_label(...)`. It skips only `#[cfg(test)]` items, and a primitive or role inside `.child(...)` doesn't count for the parent. In `skyelab-app` it also asks every `.overflow_*_scroll()` for `.a11y_scroll_area()`. A `.role(...)` written after `.on_click(...)` is not seen: put role and name first.
  A receiver built by a file-local helper passes when that helper's definition builds a primitive: a `fn`, a `let button = |..| Button::new(..)` closure, a `let seg = SegmentedControl::new(..)` local or a `note: Toast` parameter. A name the file doesn't define passes when every crate `fn` of that name builds one. A helper shared under a common name (`thread_details_card.rs`'s `row`) is listed in `IMPORTED_HELPERS`.
  When it flags a call that really is accessible, teach the audit (and add a probe), never rename code to dodge it. To probe it, drop a throwaway `.rs` file under `src/` with a bare `div().id(..).on_click(..)`: the audit reads files from disk, so the file needn't compile or be in the module tree. Delete it afterwards.

- **A disabled custom row**: wrap it in `ui::a11y_disabled(row, true)` and call `.test_support()` on the wrapper, after
  it: called on the row inside, the snapshot is recorded before the disabled mark and reads `disabled() == None`
  (`thread_details_git.rs`, the signed-out Push row). Give it `.aria_description(why)` so a screen reader hears the
  reason, and a click that does nothing.
- **The static audit (`a11y_audit_test`) reads a local helper's own statement** for a primitive: a closure whose body
  calls another closure that holds `Button::new` (`let gh_button = |..| { let b = button(..); .. }`) fails it. Build
  the helper on `Button::new` directly.
