# Fitting content to a width: names that must stay distinguishable

Part of [fitting.md](fitting.md); the same rules apply.

- **Cut a name where it differs, not at its end**: `text_ellipsis_start()` for branches and paths (the status bar's path lost its folder name to an end cut, #227; the end is what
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
  past it (the account chip's "Claude" drew over Local checkout); give the account's slot `flex_shrink_0` and let the
  machine name truncate. After the first send the composer footer's checkout is one word ("Local", "Worktree") that
  never collapses to its icon: a bare folder said nothing (#261), so its floor is the word and the branch gives way
  to its own floor before it.
- **A list row whose names share a prefix gives the name its own line** (#247, T3's device list): beside the
  version and state chips, the Devices panel at 291 pt cut every simulator to "iPhone…" / "iPad…", six letters that
  pass the stub rule and still tell no row apart. The name now spans its row (`shown_text::label`, end cut) with the
  chips on the line below; `devices_names_test` checks each real-length name draws whole at that width. The row
  is a `Group` named by the device, and each action names it too (`Boot iPhone 17 Pro`, accessibility.md's repeated-button rule).
- **A stub of a label says nothing.** The footer's machine chip cut to "All…" and Local checkout to "Lo…" at 900 pt
  (#175). Decide from the measured room whether the whole label fits (a long name: a capped share of it). A bare icon
  says little more than a stub (#252: at 1100 pt the footer was icons and "9%"), so a low-priority chip without room
  for its label moves into the strip's "…" menu (T3's "More composer controls"), named after what it holds
  ("More footer controls (Machine: …)"), and the fit holds the "…"'s width whenever a chip may move into it, or the
  row flips back and forth (`workspace/composer_footer_fit.rs`). Measure the row and the parts that never give way,
  never the chip's own slot: a moved chip has no slot, so it would never report room for the label again.
- **The stub rule (#184): a cut label keeps `ui::shown_text::MIN_SHOWN` (6) letters, or shows its short form.** "● …",
  "…" and "…tics" slipped through because every check asked whether the text stayed in its box, never whether it
  still said anything, and each surface's floor was a few pixels ("its dot and a few letters", 32 px). Each label
  needs a short form for when the six letters don't fit:
  - an account in a sidebar row: `AccountBadge::dot_only`, its color, with the name in the tooltip and accessible
    name. The composer's chip, the window's only one, has none: it always keeps six letters (fitting.md, #69);
  - a chip: its icon;
  - a folder name or a folder chain's head: nothing (a one-line `flex_wrap` box whose 20 px spacer holds line one,
    so a label with no room wraps out of sight).
  A floor is the label's readable width (`AccountBadge::readable`, `shown_text::readable_prefix`), measured, and the
  short form is chosen from what the row's other items need at their floors. A short form must free its own floor:
  an icon-only checkout kept a 48 px floor and starved the account. `narrow_stress_fit_test` fails on any recorded
  label that is a stub (`STUB_GAPS` lists the known ones, each with its issue), and `stub_labels_test` runs the
  reporter's windows (1940 with the 291 px panel, 1100, 900) with real Claude's context meter, which the fake
  doesn't report, over **every** recorded label of both composers (#198: it filtered to the account and folder
  keys, and the model chip's name was a plain div no check could see, so "Op…" shipped). A chip's label must be
  recorded: a kit `Button` records its `.label()` (`button:<id>`); a label built by hand goes through
  `shown_text::label`.
- **The model chip gives way as T3's picker does** (#198, `composer_model_chip.rs`): its slot is a zero-basis
  `flex_1` box (its width is the room the row's fixed controls leave, whatever the chip draws), and from that the
  chip drops the provider's logo first, then its name (logo alone, the name in the tooltip and accessible name).
  It keeps `flex_shrink(1.)`: a kit button doesn't shrink, so a chip whose form is a frame late would draw over the
  mode chip instead of being cut, and the stub test sees the cut. Test data that leaves out an item the real app draws (the meter) leaves the account room it
  never has.
- **Dividers in a wrapping row go inside a group that doesn't wrap**: `flex_wrap` can break after any child, so a
  divider ended line one. Make each run of `item | item | item` one `h_flex` whose items truncate, and let the row
  wrap only between groups (the next group `ml_auto()`).
- **To test what a label shows, read the text GPUI laid out**: `StyledText::layout().text()` returns the cut text
  after a draw (`ui::shown_text` records it per key in tests, the kit's labels too, and only where its clip shows it). Also check its line width against the
  label's own `debug_bounds`: a label that only clips its overflow records the whole text and passes a text check.
- **A relative cap needs a parent with room, not one sized by its content** (#104): the Changes name pair capped its
  last part at `relative(0.8)` of an `h_flex` only as wide as that part, so a lone folder (`scripts`) was cut to 80%
  of itself (`sc…s`). The pair spans the row (`flex_1().min_w_0()`), and a lone name only truncates.
- **Where every pixel of a meta line is spoken for, show the part that differs, not a cut of the whole** (#104): the
  sidebar row's account keeps its room (#69), so `feature/alpha-one` shows `alpha-one`, cut at its start; the hover
  card and accessible name keep the whole branch.
- **A tooltip is at least as wide as its longest word** (#238): GPUI's line breaker (ICU) breaks after `/` and `-`,
  so a path or host in the 360 px tooltip wrapped inside a name (`…/orbit-pla` / `nner`). The tooltip shapes its longest
  whitespace-free run and widens to it, capped at the window less its margins (`Tooltip::max_width`).
- **A floor that keeps a name readable is measured from the text it keeps** (#238): the footer's branch chip had a
  fixed 60 px floor, which held a 5-letter stub in a wide font. Its floor is now the icon, the gap and
  `shown_text::readable_suffix` (an ellipsis and the last six letters) shaped at the chip's size.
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
- **A strip that scrolls says so** (#179, T3's scroll fade; the kit's `ui::edge_fade`, which every sideways scroller uses, #199): `Tabs::tab_bar` lays a 24 px gradient (the bar's color
  to transparent, no wider than what hides) over each edge with tabs past it. It has no id, role or listener, so
  the tree keeps every tab and the mouse reaches them. Its width comes from the `ScrollHandle`'s last layout; a scroll
  set during layout (`scroll_to_item` on a new active tab, a resize) is seen by a paint-time `canvas`, which notifies
  the view from `on_next_frame` when the fade drawn is stale (within 0.01 px, so a wobble can't redraw every frame).
  Every change of the active tab scrolls it fully in, and so does a change of the strip's width (#201: narrowing left
  the active tab cut under the fade), a click too: a click can land on the visible part of a cut tab,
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
- **A list too narrow for its names moves, it doesn't shrink further** (#201): under 640 px the Changes tab stacks
  its file list above the diff, across the tab, scrolling in a third of its height (`changes_fit.rs`). The switch
  keeps every behaviour of the side layout: ticks, a jump scrolling its file into the list, keyboard rows. The layout
  comes from `ui::by_width`, which builds the content at prepaint from the box's laid-out width, so even the first
  frame is right. Reading the width at paint and laying out again next frame drew one frame side by side (#213), and a
  test that drew a single frame then measured that wrong layout without knowing.
  A file's stem keeps its readable first letters (`readable_prefix`), never a fixed 16 px.
- A row's names on lines that share its width (the sidebar's three-line thread rows) all decide from the one width the
  row measured last frame (`MetaWidth`): each keeps `readable_prefix` letters or drops to its short form (the
  project's monogram, the machine's icon), in priority order (the account first). Without that, a line whose floors
  add up past the row overflows it: flex floors are never broken, so the line's last items (the provider's logo) ran
  past the row's edge at a narrow sidebar.
