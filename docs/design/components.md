# SkyeLab components

SkyeLab draws its controls with its own components in `crates/skyelab-ui/src/` (the `skyelab-ui` crate; the app reaches
them as `crate::ui::`); no desktop crate depends on gpui-component, gpui-base or gpui-kit-assets any more. The UI Gallery lives in the app (its `src/ui/gallery.rs`).
Each looks like its T3 counterpart ([t3-reference.md §6](t3-reference.md#6-primitives)). Each is built the way Zed's
`crates/ui` builds components: a stateless `RenderOnce` builder with size and variant enums (only a tooltip is a
view, built when the pointer rests). Colors come from the theme
and geometry from `ui::Size` and the `ui` constants, so a redesign changes tokens, not call sites.

**The gallery.** In a debug build, or with Developer mode on (Settings → General), open the palette and run **Open UI Gallery** (`skyelab::OpenUiGallery`). It opens a
window showing every component, variant, size and state in the current theme and family. Redesign from there:
change a token, rebuild, and check both appearances with `SKYELAB_VERIFY_THEME=light|dark`.

The old kit these replaced is out of the code: `kit_boundaries_test` fails on any file under `crates/` but a
`Cargo.toml` dependency line that names it, so new code reaches for these.

## Sizes (`ui::Size`)

| Size | Height | Text | Icon | Use |
|---|---|---|---|---|
| `Xs` (`.xsmall()`) | 24 | 12 | 14 | dense rows, cards, inline actions, hover buttons |
| `Sm` (`.small()`, default) | 28 | 13 | 14 | toolbars, headers, the composer, settings rows |
| `Md` (`.medium()`) | 32 | 13 | 16 | page actions, forms, a TextField's default |

`Size` also gives each control's side padding, gap and radius (6 for `Xs`, 8 otherwise). A disabled `Button` has its
own colors (`button::disabled_colors`, #57): filled variants grey to the muted fill, Outline keeps its fill with the
plain border, Ghost stays clear, and the label and icon take the faintest muted ink still 3:1 on that fill; no hover,
no fade (`disabled_look_test`). Switches, checkboxes and fields do the same (`control_colors.rs`, #95): `toggle_colors`
greys an on switch or checkbox to that ink with a background-colored thumb or check at least 3:1 apart (on and
off still read apart), an off one to the
muted fill; `field_colors` greys a framed field to the muted fill with a fainter border, and its text and placeholder
take the faintest ink still 3:1 there. No disabled control fades with `.opacity`: GPUI fades each painted piece alone,
so a fade kept an on switch's accent (`disabled_look_controls_test`).

## Components

- **`Button`** (`ui/button.rs`, on the headless `ui::Pressable`). Variants:
  - `primary`: the one main action of a surface (Send, Save, Create).
  - `secondary`: a quieter filled action beside a primary one.
  - `ghost`: toolbar and row actions, with no box until hovered.
  - `outline`: a standalone neutral action (Cancel, Choose…, Log in). This is the default.
  - `danger`: destroys or ends something.
  - `warning`: asks for a second look (Re-confirm).
  - `DangerOutline` (`.variant(Variant::DangerOutline)`): ends something but isn't the row's main action, so it stays
    quiet: danger ink on a faint tint (Devices' Shut down beside Screenshot, #260).

  Builders: `label`, `icon` (leading), `icon_end`, `loading` (spinner, clicks swallowed), `disabled`, `selected` (a toggle
  that is on or a trigger whose menu is open), `toggled` (screen-reader toggle state), `aria_expanded`, `aria_selected`,
  `aria_description`, `accessibility_label`, `accessibility_id`, `role`, `dropdown_caret`, `key_hint`
  (the bound key inside the button), `tooltip` / `tooltip_with_action`, `on_click`. `.dropdown_menu(..)` opens a
  `ui::PopupMenu` below it (the trigger exposes expanded state and handles `Action::Click`). A press never takes focus from the field you were typing in. Every interactive `Button`
  must have an accessible name (`label`, `accessibility_label`, or `tooltip`).
- **`icon_button(id, icon)`**: a ghost, square, icon-only `Button`. Always give it a tooltip (or `accessibility_label`).
- **`Switch` / `Checkbox`** (`ui/toggle.rs`): `checked`, `label`, `accessibility_label` (when there is no visible
  label), `accessibility_id`, `disabled`, `xsmall`. `on_click` gets the value the control flips to. Each is a tab stop that
  Space and Enter flip, and a press keeps the focused field focused. When a row is clickable itself and renders a `Checkbox`
  only as its visual indicator, call `.decorative()` on `Checkbox` so it does not emit a duplicate or unnamed interactive
  control ([docs/gpui/accessibility.md](../gpui/accessibility.md)).
- **`SegmentedControl` / `Tabs`** (`ui/choice.rs`): `item`, `icon_item`, `items`, `selected(Some(ix))`, `with_size`,
  `accessibility_label`, `accessibility_id`. `on_click` gets the clicked index. Every item must have a label or `tooltip`,
  which is forwarded as its button's accessible name. Use a segmented control to pick one setting from a few (merge method,
  appearance) and tabs to switch between sections of a page. Wrap a segmented control in an `h_flex` inside a
  `v_flex`, or it stretches. `.wrap()` (segmented only) lets segments with long names (accounts) go on to the next
  line instead of running past a dialog's edge.
- **`TextField`** (`ui/text_field.rs`): a single-line field with our chrome around our `TextInput`
  (`small`, `xsmall`, `prefix`, `suffix`, `cleanable`, `disabled`, `invalid`, `accessibility_label`, `accessibility_id`).
  Inside a chrome of its own (the settings search, find-in-thread) it is `.bare()`, in the palette `.bare_large()`.
  Over a `TextInput::new(..).auto_grow(min, max)` it is a text area (commit message, PR body, comments, prompts) in
  a text-area look. `.bare()` on a text area drops the fill, border and ring: the composer's prompt.
- **`CodeEditor`** (`ui/code_editor.rs`): a code file over a `TextInput::new(..).code_editor()`: line numbers, soft
  wrap, syntax colors (`set_language`), indent guides, find matches (`set_search`, `search_step`), auto-closing pairs,
  brace folding with gutter chevrons (`toggle_fold`), `read_only`. It
  fills its parent; give it a bounded height. The Gallery's Code editor section shows both looks.
- **`Pill`**: T3's badge and SkyeLab's chip, neutral or tinted with `color`, with an optional `icon`. Keep its text
  short (a state, not a sentence): a pill cut with "…" and its rest only in a tooltip read as a bug (#156). Put the
  long part on a wrapping line under it, as the sharing status does (`remote::status_details`).
  **`AccountBadge`**, **`StatusDot`**, **`SectionHeader`**, **`EmptyState`**, **`KeyHint`** are in `ui/components.rs`.
- **`body_text(id, text)`** (`ui/components.rs`): text a screen reader must read, such as a dialog's explanation: a
  `Label` node named by its text. A bare string makes no accessibility node, so a dialog of plain strings exposed
  only its title and buttons (#125).
- **`provider_logo(provider, size, cx)`** (`ui/provider_logo.rs`): a provider's own logo file drawn as an image in
  its official colors (OpenAI's black or white file by theme). Never draw a provider logo any other way, and never put
  an account color on it. **`settings::provider_mark`** puts it on a neutral 32 px tile with the account's color as a
  corner dot. Rules: [third-party-marks.md](third-party-marks.md).
- **`CommandRow`** (`ui/command_row.rs`): a command palette row after T3's: icon, title with `strong` byte ranges
  (matched letters, a project name), an optional `subtitle` (a 16 px line in muted 70% right under the 20 px title, so
  a two-line row is 48 tall), then a toggle's tick (`checked`), the `shortcut` as plain text and a chevron for a
  `submenu` row. The file picker's rows are `CommandRow`s too: the Files tree's type icon, the name over its path.
- **`CommandList`** (`ui/command_list.rs`): the palette's and file picker's list over a `CommandListState`: headed
  groups of `CommandItem`s the caller draws (`CommandRow` in the palette), Up/Down that wrap, Enter or a click to pick,
  hover to highlight, the highlight kept in view and clear of the edge fades. T3's measures: the list pads 8, rows
  8/6 with radius 4, headings 12 px in 8/6 (6 more above all but the first), the selected row on foreground 9% (not
  the theme's accent, too faint on a popover), a 24 px fade on an edge with more to scroll. The caller owns and ranks
  the query and puts its field in `header` (the palette's and the picker's: `palette::search_field`), and calls
  `select_first()` on each new query. `accessibility_label` names the list ("Commands"); rows are menu items, so
  macOS reports the highlighted one selected. See [docs/gpui/kit.md](../gpui/kit.md).
- **`tree_item`** (`ui/tree_item.rs`): a tree's row (`TreeItem`, its level, a folder's open state, and those spoken
  in its description for macOS) inside a `Role::Tree`: the Files tree and the Changes file list.
- **`Kbd`** (`ui/kbd.rs`): a key cap, `Kbd::for_action(action, context, window)` / `for_action_in(action, focus,
  window)`; `.bare()` drops the cap inside a row or button; `.with_label("Enter")` writes words instead of the symbol (the palette footer); `.strong()` is the footer's cap,
  foreground text on an 8% fill. Escape reads "Esc", as in T3: macOS's ⎋ looks like refresh at 12 px.
- **`Tooltip`** (`ui/tooltip.rs`): `Tooltip::new(text).action(..).build(window, cx)`, or
  `.tooltip(Tooltip::text("Copy"))` on any stateful element. Buttons take `.tooltip(..)` directly.
- **`Card` / `Divider`** (`ui/surface.rs`): a card is radius 12 with a hairline border on the muted fill. Use `raised()`
  for one floating over the page and `flush()` for one holding `group_row`s. A divider is a 1 px hairline, `vertical()`
  inside a row.
- **`SystemDivider`** (`ui/system_divider.rs`): T3's timeline lifecycle line, hairlines either side of a small centered
  pill: `SystemDivider::new(("divider", key), label).icon(..).action(button)`. The words are a named label node; an
  action (Retry) sits after a "·" and stays its own control.
- **`Dialog`** (`ui/dialog.rs`, `ui/dialog_layer.rs`): ours. `ui::open_dialog(window, cx, |d, _, _| d.title(..).w(..)
  .child(..).footer(dialog_footer().child(dialog_cancel(id)).child(action)))`; `title` is text (the heading and the
  dialog's accessible name). The layer brings the backdrop, Esc, the focus trap, the fade and a ✕ named
  "Close <title>". See [docs/gpui/kit.md](../gpui/kit.md).
- **`Toast`** (`ui/toast.rs`): `ui::toast::push(window, Toast::success(msg).title(..), cx)`. Kinds `new` (plain),
  `info`, `success`, `warning`, `error`; `action(label, f)` adds one button (and stops autohide unless
  `.autohide(true)`), `on_click`, and `key` (a newer toast with the same key replaces it). Fades in over 150 ms, leaves
  at once, hides after 5 s unless hovered. `push_system` sends an OS notification for a background window.
- **`h_flex` / `v_flex`** (`ui/layout.rs`): a row centering its children, a column stretching them.
- **`Icon`** (`ui/icon.rs`): `Icon::new(SkyeIcon::…)`, at the text size and color around it unless `.size_3()` (12
  px), `.size_3p5()` (14 px), `.size_4()` or `.text_color()` say otherwise; it never shrinks in a crowded row.
- **`PopupMenu` / `PopupMenuItem`** (`ui/menu.rs`): dropdowns (`Button::dropdown_menu`) and right-click menus. Rows,
  checks, icons, labels, separators, one level of submenu, key hints; colored by the theme's `popover`, `accent` and
  `border`. See [docs/gpui/kit.md](../gpui/kit.md).
- **`Popover` / `HoverCard`** (`ui/popover.rs`): content anchored to a trigger, opened by a click or by resting the
  pointer on it.
- **`Spinner`** (`ui/spinner.rs`): `Spinner::new().size(px).color(..)`, the loader glyph turning (`.icon(..)` turns
  another glyph: the sidebar's Working badge turns its loader circle); a loading `Button` draws it. It turns in the
  scene, so no view re-renders for it. Held still under reduce motion.
- **`CopyButton`** (`ui/copy_button.rs`): `CopyButton::new(id).value(text).tooltip("Copy")`, a 1.25 rem ghost square that
  copies its text and shows a check for 2 s ("Copied" to a screen reader). Name it per item with
  `.accessibility_label("Copy reply: …")`.
- **`Scrollbar`** and **`ScrollBounce`** (`ui/scrollbar.rs`, `ui/scroll_bounce.rs`): the overlay bar over a list, text
  area or diff, and the macOS stretch past a list's ends. See docs/gpui/kit.md.
- **`StatusBar`** (`ui/status_bar.rs`): `.left(..)`, `.right(..)` and children for the center, in the theme's
  `status_bar` colors. The workspace's bottom bar. `.left_floor(px)` makes the left side give way first, so right
  items that never shrink stay inside a narrow bar.

## Restyling

- **Colors**: change the theme JSON (`crates/skyelab-ui/themes/*.json`; hex colors only, read by `ui::theme_load`). A button's look is one function,
  `ui::button::colors(variant, selected, theme)` (`ui/button_colors.rs`), which maps each variant to theme fields. Change that function to
  change which fields a variant uses.
- **Sizes**: change `ui::Size` (heights, text, icons, padding, gap, radius). Every control follows it.
- **Type and radius**: change the constants in `crates/skyelab-ui/src/lib.rs` (`META`, `CODE`, `BODY`, `RADIUS_*`).
- Check the change in the gallery in light and dark, then in the real pages with `/loop-verify-ui`.
