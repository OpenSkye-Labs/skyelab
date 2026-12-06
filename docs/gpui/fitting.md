# Fitting content to a width

Lessons from the sidebar's update pill (`workspace/update_notice.rs`).

## The stress test every surface goes into

- **A fix for one surface's overflow is not done until `narrow_stress_fit_test.rs` covers it.** Overflow kept
  coming back (#104 twice, #122, #155, #156, #163, PR #150) because each fix came with its own fit test using its
  own short data, so the next surface or the next long name broke the same way. That test opens every main
  surface (sidebar, thread, composer, status bar, Changes, Files, details card) in a 900 px window (the minimum is
  800) with every name as long as real ones get. It fails when an observed node leaves its nearest observed ancestor
  or the window, when a named node is squeezed under 4 px (#150's checkout was drawn 0 px wide, which no "inside"
  check sees), or when a `shown_text` label draws wider than its box. A new surface or a new kind of name (a
  status, a label) goes in there, and the text it draws goes through `shown_text::label` or `.test_support()` so
  the test can see it.
- **Tests see one long machine name on every host** (`composer_machine::TEST_MACHINE`): a test that read the real
  Computer Name passed locally on a short one and failed on CI's long one (PR #150). Never let a fit test read a
  value that differs between machines.
- **Every item of a one-row strip needs its own floor, the last one too**: the composer footer's branch had
  `min_w_0` and absorbed every squeeze, so a long account label (an inline `AccountBadge` doesn't cap its name;
  only `.chip()` does) left it 0 px wide. It keeps 60 px now, and the footer caps the badge at 200 px.
- **`StatusBar` regions clip, so their automatic minimum width is 0 and they shrink in proportion to their
  content.** A right item that never shrinks (the account chip) then spills out of a narrow bar. `.left_floor(px)`
  makes the left side give way first, down to that floor.

- **A layout that depends on a container's width** (the sidebar's update pill: label, short label or icon-only
  circle) reads it from a `canvas(..).absolute().size_full()` child that stores the width in a cell kept by
  `window.use_keyed_state` and calls `cx.defer(move |cx| cx.notify(view))` only when the width crosses the line that changes the layout (a
  plain notify from prepaint, mid-draw, was sometimes lost and the pill stayed collapsed until the next redraw).
  The value is one frame old, so the first frame draws the narrow form; ride a `ui::motion::spring` over a 0..100 px
  "fraction" (not over the width, which moves on every resize drag) so that first expand animates and Reduce
  Motion snaps it.
- **Whether a label fits** is `window.text_system().shape_line(text, size, &[window.text_style().to_run(len)],
  None).width` (+1 px for rounding), checked in render against the measured room; truncation alone turned
  "Downloading… 42%" into "Downlo…". Keep a short form to fall back to (`update_notice::fit`).
- **A `ui::Popover` trigger is a closure of the open state** (`.trigger(|open| ..)`), so it can be any element, our
  own `RenderOnce` included. A custom one is still a control (#284: the pill was missing from the macOS tree): build
  it on `ui::Pressable` with a keyed focus handle (`track_focus`), a label, `aria_expanded(open)`, and
  `on_a11y_action(Click)` sending `ui::TogglePopover` to that handle. Never its `on_click`: the popover host toggles
  on mouse down, so a click handler toggles a second time on mouse up. Keep no button inside it (the pill's old
  Retry was a nested control and a second retry beside the popover's Try again).
  A `ui::Button` trigger has no `on_click`, so it gets no AX Click (#290's Scheduler settings answered only ScrollTo
  and SetFocus): open a popover from a button with `Button::dropdown_popover`, which wires one
  (`no_button_is_a_bare_popover_trigger` guards the source; headless tests build no AX tree).
- **GPUI wraps a line after a hyphen**, so a popover title broke "0.1.9-" / "nightly.20261204". Text that must stay
  whole (a version) swaps `-` for U+2011, the non-breaking hyphen (`update_notice::nowrap_version`).
- **Hide a trigger's tooltip while its popover is open** (`.when(!open, |d| d.tooltip(..))`): it stayed up over the
  status bar, saying what the popover already says.
- **`theme.muted` can equal the sidebar's background** in light themes (the pill vanished at rest). For a control
  surface on the sidebar, wash the sidebar's own ink over it (`sidebar_foreground.opacity(0.06)`, 0.1 hovered): it
  contrasts in every theme.

- **`line_clamp(n)` alone cuts with no "…"**: it limits the lines laid out, and only `text_overflow` (`.text_ellipsis()`)
  adds the ellipsis. Appearance's theme blurbs (`line_clamp(2)`) showed "…midnight slate by ni" (#254). Let short
  copy wrap in full; clamp only with an ellipsis and the whole text in a tooltip.
- **Measure a wrap in a test with `text_system().line_wrapper(font, size).wrap_line(..)`, never `shape_text`**: the
  shaped-line cache keys on text, size and wrap width but not the clamp, so `shape_text` answered with the clamped
  layout the view had just drawn and the test passed against the bug. Test text metrics differ from macOS's, so
  pick a size where the copy wraps past the clamp under any font (`appearance_fit_test` sets an 18 pt rem).

## Paged content in one scroll view

- **A scroll view's offset outlives the content swapped into it.** Onboarding showed each step in the same
  `overflow_y_scroll` div, so a step opened at the scroll position the last one was left at, its title off the top.
  Give the div a `ScrollHandle` (`track_scroll`) and `set_offset(Point::default())` when the page changes.
- **Actions that end a page go in a footer outside the scroll view**, not at the bottom of the scrolled column: on a
  short window they fall below the fold with nothing saying there is more. Where the column can still overflow, lay a
  short `linear_gradient` fade (background with alpha 0 → background) over its bottom padding: it covers only empty
  space when nothing is hidden, and a div without listeners takes no mouse.

## Docks on a narrow window

- **A side dock's set size has no maximum** (`set_dock_size`; only a drag is clamped): a saved 560 px right dock on a 760 px window left the
  center (the thread) 0 px wide. Fit it yourself from the viewport (`dock_fit.rs`): on restore, on
  `observe_window_bounds` and after a toggle, shrink the dock to leave the center its minimum, and close it (or hide
  the other dock) when even its own minimum doesn't fit.

## Rows that must never draw text over text

- **A child's `min_w(..)` overflows a `flex_1().min_w_0()` parent instead of shrinking it**: the thread header's title
  (min 72 px) spilled over the account chip once the breadcrumb itself reached 0. Put the floor on the shrinking
  container (`min_w(px(72.)).overflow_hidden()`) and let the text inside truncate to 0. A `flex_shrink_0` chip is
  safe beside it only with its own width capped (the account chip's 160 px name, #69); uncapped, it was the other
  half of the overlap.
- **A one-line banner with buttons wraps them under the text when there's no room**: `flex_wrap()` on the row and a
  `flex_1().min_w(px(160.))` text group (the min is what decides the wrap; `flex_1`'s zero basis alone never wraps).
- **A meta line that can't fit moves its last item to a second line**: `flex_wrap()` with `gap_x_*`, and the item
  keeps `min_w_0().truncate()` as the last resort. Its hypothetical width is its content, so it wraps before it truncates.
- **A one-row strip of chips (the composer footer, #142) gives each item its own floor**, directly in the row: two
  nested groups each `min_w_0` let one collapse to 0 under the other, and a group without `min_w_0` takes the
  min-content of its no-wrap text (the full name) as its floor. An item that must keep a letter or two gets `min_w(..)`.
- **To make an item give way strictly last, hand room out by measured widths, not by shrinking** (#178): the
  composer footer measures the account chip, the machine chip and the git state on the right alone
  (`layout_as_root` at max-content, in the theme's font and the footer's size) and gives each slot its floor as basis,
  its measured width as `max_w`, no shrink, and grow weights in the order they get room (account, git state, machine,
  checkout; each 1,000× the next). Taffy freezes a slot at its max and passes the rest on, so the account is whole
  whenever it can be; before, its `flex_shrink_0` slot ran 26 px past a 900 px window in a side chat. Every slot that
  shares the row must join the order: left on an `auto` basis, the git state took its whole width first and left the
  account at its floor. A group's floor is built, not measured at min-content: taffy counts a truncating label's
  whole text there (the branch's floor is a 60 px stand-in in the floor copy).
- **Shrink weights never make an item "last to give way"**: shrinking is proportional to weight × basis, so the item
  you protect still loses a few px (a branch lost its first two letters), and a weight under 1 is worse: when the
  unfrozen items' weights sum below 1, CSS (taffy) removes only that fraction of the overflow, so the row spills. Give
  the least important slot a zero basis instead (`flex_basis(px(0.)).flex_grow(1.)`, the footer's checkout): it takes
  only the room left over, so nothing else shrinks while there is room. Give that slot a small floor (`min_w`) and cap any
  item whose text comes from outside (the machine's Computer Name, 160 px like the account chip): CI's long runner
  name took the whole row and left the checkout 0 px wide, which a short local name never shows. Check such rows
  with `SKYELAB_VERIFY_MACHINE=<a long name>`.
- **A kit `Button` ellipsizes its label only when it can shrink**: give it `.min_w_0()`, and every wrapper between it
  and the row too (the kit popover's trigger host has it). Without that, a menu or popover chip in a shrinking row is
  clipped under its neighbour instead of cut.
- **Size a narrow-layout test from a real window**: at 1,000 px with the sidebar and tools panel open the thread's
  composer footer is only 88 px wide, which proves nothing. Use the live check's window (1,400 × 900).
- **Tiles that should span a fixed-width card**: `div().grid().grid_cols(n)` spreads them evenly; `flex_wrap` leaves a
  ragged gap on the right.

## Making room for a floating card (#42)

- **Rows that center a `max_w` column inside `px_6` move together when their common parent gets extra `pl`/`pr`**: the
  thread page pads the timeline and the composer area by the same `chat_lane::Lane`, so the column lands left of the
  details card without touching each row. Pad the cached timeline's wrapper, not its rows: the cached view re-lays out
  once per change, not per frame.
- **Feed the lane math the page's unpadded width** (a `canvas` on the root, which padding never changes), or the
  narrowed width moves the lane again next frame and the page oscillates. Notify only when the lane changes.

## Shrink order in a row of text and a chip (#33)

- **A `flex_1` item has a zero basis**: beside a content-sized chip it gets only what the chip leaves. The thread
  header's breadcrumb (flex_1) went to 0 px while the account chip kept its width; a `min_w` measured from the folder's
  text (`shape_line` at the row's weight, capped so the row's fixed items still fit its narrowest width) is the floor
  that kept the folder visible; since #69 the chip doesn't shrink at all (below). Inside it, the title truncates before the folder with `flex_shrink(100.)` and
  `min_w(40)`, not `flex_1`: growing would push what follows it (a fork's source link) to the row's far end.
- **One view in two windows needs a measurement per window**: the thread page's width is kept per `WindowId`
  (`chat_lane::Widths`); one shared cell made each window lay out with the other's width and notify it back.
- **Every path that opens a dock must fit it**: `fit_right_dock` ran on the toggle and on resize, but opening a tool
  (Changes, a preview) opened the dock directly and left the page 336 px wide, under its 360 px minimum.

## The account chip gives way last (#69)

- **The account is the one thing a narrow composer must still say.** Since the bottom bars redesign the composer
  footer's chip is the window's only one (the header's and the status bar's are gone), so it never drops to its dot:
  `composer_footer_fit::choose` always leaves it its readable name (`MIN_SHOWN` letters) and takes the room from the
  machine and checkout labels first. It caps its name at 160 px (`AccountBadge`); the provider word is left out when
  the name already says it (`Provider::named_in`). The chip itself
  stays shrinkable: making it `flex_shrink_0` in the kit pushed the narrow Changes panel's "Pushes and opens PRs as"
  chip past the window (`account_chip_fit_test`). The breadcrumb's floor (#33) still keeps 40 px of title; the title
  and the folder truncate before the chip.
- **`MIN_CENTER` is the composer's full row, not the header's**: 608 px, the composer card's `COMPACT_BELOW` (560)
  plus the chat lane's 24 px padding each side (T3 keeps 640). At 360 the header fit, but the composer went compact
  and the chip shrank to "C…". With the 256 px sidebar and a 280 px panel, the sidebar now auto-hides when a tool
  opens on a window under 1192 px (was 944).
- **Everything with a short form takes it before the account is cut** (#236, an escape of #233): the context meter
  arrived after the footer's fit and took the room the account needed, so a docked side chat drew "Claude…". The fit
  now gives the account its whole name against the meter's short form ("12%") and the Changes button's (its count),
  and a side chat leaves out its thread's checkout as it does the branch. A test of a footer's fit draws every part a
  real turn draws (the meter included: `side_chat_account_cut_test::with_meter`), and the ratchet
  (`stub_labels_test`) fails on a cut account while anything else in its footer still shows its long form.
- **A row that names accounts wraps rather than truncates** (the details card's usage rows): two names of one
  provider must stay tellable apart, and an ellipsis cut "Claude Home" and "Claude Work" to the same "Cla…".

## Names that must stay distinguishable (#78, #83)

Cut names, stubs, scroll cues and the stub rule (#184): see [fitting-names.md](fitting-names.md).

## A badge in a dock tab's title

A crowded strip shrinks each tab to its floor and clips the title from the right, so anything `flex_shrink_0` in the
title (a remote terminal's "On <machine>" pill) pushes the tab's own × out of it. Give the badge `min_w_0`,
`overflow_hidden` and a truncating text, the title a small floor (`min_w(px(28.))`, a few letters), and the ×
`flex_shrink_0` (`terminal_tab.rs`; `eight_remote_tabs_each_keep_their_close_button` measures all 8).

## A measured floor comes from the chip as drawn

A floor measured from a stand-in (the composer footer's branch: icon plus the name's last six letters) must use the
drawn chip's chrome. When the branch became a `Button` with a caret after a send (#287), a floor measured from the
plain label left the name a few letters short of six. Build the floor from the same helper that draws the chip
(`ThreadView::branch_button`), with only the label swapped, and a layout change keeps them equal.

A `flex_wrap` row of items joined by "·" (an account card's `provider · id · status`) puts each separator in one
`h_flex` with the item after it, never as its own child. As separate children, a status too long for the line wraps
alone and leaves the line above ending on a bare "·" (#300, `settings/status_separator_test.rs`).
