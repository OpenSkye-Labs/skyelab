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
  own `RenderOnce` included. A smaller clickable inside it (the pill's Retry) needs
  `on_mouse_down(Left, |_, _, cx| cx.stop_propagation())`, or the press also toggles the popover.
- **`theme.muted` can equal the sidebar's background** in light themes (the pill vanished at rest). For a control
  surface on the sidebar, wash the sidebar's own ink over it (`sidebar_foreground.opacity(0.06)`, 0.1 hovered): it
  contrasts in every theme.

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

- **The account is the one thing a narrow header must still say.** The thread header's and the status bar's account
  chips sit in `flex_shrink_0` wrappers, and the chip caps its name at 160 px (`AccountBadge`), so the wrapper's width
  is bounded; the provider word is left out when the name already says it (`Provider::named_in`). The chip itself
  stays shrinkable: making it `flex_shrink_0` in the kit pushed the narrow Changes panel's "Pushes and opens PRs as"
  chip past the window (`account_chip_fit_test`). The breadcrumb's floor (#33) still keeps 40 px of title; the title
  and the folder truncate before the chip.
- **`MIN_CENTER` is the composer's full row, not the header's**: 608 px, the composer card's `COMPACT_BELOW` (560)
  plus the chat lane's 24 px padding each side (T3 keeps 640). At 360 the header fit, but the composer went compact
  and the chip shrank to "C…". With the 256 px sidebar and a 280 px panel, the sidebar now auto-hides when a tool
  opens on a window under 1192 px (was 944).
- **A row that names accounts wraps rather than truncates** (the details card's usage rows): two names of one
  provider must stay tellable apart, and an ellipsis cut "Claude Home" and "Claude Work" to the same "Cla…".

## Names that must stay distinguishable (#78, #83)

- **Cut a name where it differs, not at its end**: `text_ellipsis_start()` for branches and paths (the end is what
  differs). GPUI's middle cut counts characters, so it cuts `name-one.ts` and `name-one.test.ts` to the same
  `name-o….ts`: split the label instead. A file name is its stem (`flex_shrink(100.)`, a 16 px floor, cut in the
  middle) and its extension chain; a folder chain is its head and its last folder. The second part is
  `flex_shrink_0()` with `max_w(relative(0.8))`, not merely shrinkable: GPUI cuts a text even a fraction of a pixel
  short, and with a shrink factor of 1 it took a share of every overflow. Put the full text in a tooltip.
- **A cut can't save a column that holds no name, nor a pane it starves**: at the file list's old 140 px floor a
  label got 69 px beside its tick and badge, so `name-one.test.ts` lost its extension; at 180 px the diff beside it
  in the 288 px tools panel held one character a line. 160 px (T3's 40% share above it) keeps the extension chain
  whole and leaves the diff 128 px.
- **A relative `max_w` on the title of a shrinking row** (`max_w(relative(0.6))` inside a `flex_1().min_w_0()`)
  takes 60% of what's left, which at 288 px cut "Changes" to "Ch…". Let the secondary text give way first
  (`flex_shrink(100.)`) and make a labelled button icon-only (with a tooltip and an accessible name) before the
  title shrinks.
- **In a group that doesn't wrap, say who gives way first and how far**: a slot with `min_w_0` lets its item draw
  past it (the account chip's "Claude" drew over Local checkout); give the account's slot `flex_shrink_0`, let the
  machine name truncate, and give Local checkout `flex_shrink(100.)` so it goes first.
- **A stub of a label says nothing.** The footer's machine chip cut to "All…" and Local checkout to "Lo…" at 900 pt
  (#175). Decide from the measured room whether the whole label fits (a long name: a capped share of it), and draw the
  icon alone otherwise, with the full text kept in the tooltip and the accessible name
  (`workspace/composer_footer_fit.rs`). Measure the row and the parts that never give way, never the chip's own slot:
  an icon-only chip shrinks its slot, so the slot would never report room for the label again.
- **Dividers in a wrapping row go inside a group that doesn't wrap**: `flex_wrap` can break after any child, so a
  divider ended line one. Make each run of `item | item | item` one `h_flex` whose items truncate, and let the row
  wrap only between groups (the next group `ml_auto()`).
- **To test what a label shows, read the text GPUI laid out**: `StyledText::layout().text()` returns the cut text
  after a draw (`workspace/shown_text.rs` records it per key in tests). Also check its line width against the
  label's own `debug_bounds`: a label that only clips its overflow records the whole text and passes a text check.
- **A relative cap needs a parent with room, not one sized by its content** (#104): the Changes name pair capped its
  last part at `relative(0.8)` of an `h_flex` only as wide as that part, so a lone folder (`scripts`) was cut to 80%
  of itself (`sc…s`). The pair spans the row (`flex_1().min_w_0()`), and a lone name only truncates.
- **Where every pixel of a meta line is spoken for, show the part that differs, not a cut of the whole** (#104): the
  sidebar row's account keeps its room (#69), so `feature/alpha-one` shows `alpha-one`, cut at its start; the hover
  card and accessible name keep the whole branch.
- **Names on one crowded line split it evenly, each capped at its own width** (#104, T3's `sidebarRowLayout`): a zero
  basis, `flex_grow(100.)` (a spacer's 1 gets only the leftovers) and `max_w(<measured width>)`, since GPUI has no
  `max-content` cap. Shrink weights can't do this: `flex_shrink(100.)` with a 40 px floor cut the project to `alph…`
  on every row while the branch kept the rest.
- **Tabs shrink to a floor before a strip scrolls one out of sight** (#104): a tab's floor is the narrower of its own
  title and 40 px of it, plus its padding and borders (a floor wider than the tab widens it). The title's own width
  comes from a second copy laid out alone (`layout_as_root` at `AvailableSpace::min_size()`) inside the tab's text
  style; outside it, the measure was a pixel off. Above the floor, tabs split a crowded strip evenly, each capped at
  that width (the meta line's rule above): with shrink weights a long terminal title cut "Changes" to "Chan…".
- **A text that is itself a flex item never ellipsizes**: its automatic minimum is its min-content width, which GPUI
  measures uncut, so a shrinking box only clips it ("Chang"). Put it in a box that can shrink
  (`div().min_w_0().overflow_hidden()`), and test the drawn text, not the box (a tab's box shrank while its title
  stayed whole, #104).
- **A strip that scrolls says so** (#179, T3's scroll fade): `Tabs::tab_bar` lays a 24 px gradient (the bar's color
  to transparent, no wider than what hides) over each edge with tabs past it. It has no id, role or listener, so
  the tree keeps every tab and the mouse reaches them. Its width comes from the `ScrollHandle`'s last layout; a scroll
  set during layout (`scroll_to_item` on a new active tab, a resize) is seen by a paint-time `canvas`, which notifies
  the view from `on_next_frame` when the fade drawn is stale (within 0.01 px, so a wobble can't redraw every frame).
  Every change of the active tab scrolls it fully in, a click too: a click can land on the visible part of a cut tab,
  and a key can pick one out of view; `scroll_to_item` leaves a whole tab where it is.
- **A scroll cue has to cover content, not padding** (#186). At rest the active tab sits flush with the edge, so the
  24 px fade lay over the next tab's 12 px padding and dimmed almost nothing. The fade reaches past that padding
  (`EDGE_FADE + TAB_PAD_X`). `dock_tab_edge_cue_test` checks how much of the edge tab's *title* the fade covers, at
  the reporter's 291 px strip, not just that a fade exists.
- **Accessibility bounds are layout bounds** (`element.rs`), so a tab scrolled under the header buttons read as
  on-screen. `ui::a11y_clipped` reports only the part the clip shows, using last frame's clip.
- **GPUI's AXPress falls back to a click at the node's centre**, so a tab scrolled out of the strip couldn't be
  pressed. A control that can be scrolled out gets its own `on_a11y_action(Click)`, plus `A11yPress` in tests.
- **A cut keeps what tells a label apart from its neighbours.** Dock tabs cut in the middle (`text_ellipsis_middle`):
  with an end cut, "Side chat" and "Side chat 2" both drew "Side…" at the floor (#174). Fit tests include neighbours
  that differ only at the end (`dock_tab_apart_test`), and a test of the drawn text reads the narrowest layout: the
  tab also lays its title out alone, uncut, to measure it.
