# GPUI rules: Accessibility checks across surfaces

Per-screen fixes kept repeating on the next screen (#106, #125, #157). These checks run over every main surface;
the basics are in [accessibility.md](accessibility.md).

- **Every surface's names, at runtime (`workspace/a11y_surfaces_test.rs`).** #106, #125 and #157 each fixed names on
  the screens they were about, and PR #162 checked Settings only, so the next screen repeated the mistake. That test
  runs `ui::test_support::name_problems` over the sidebar, thread page, composer, details card, Changes, Files and
  the Connect dialog. It sees only observed nodes (`.test_support()`): the reply and prompt nodes are observed,
  but timeline tool rows are not (they would pass vacuously), and only the Connect dialog stands for dialogs. It fails on two shown controls with one role and name (the sidebar's and Changes' "Refresh"
  both read "Refresh") and on a control named only by its value. A new surface goes in there. A problem that waits
  on an issue goes in its `KNOWN` list with the issue number, and an entry that no longer matches fails the test.
- **A right-click menu needs AXShowMenu (static audit).** A file whose `.on_mouse_down(MouseButton::Right, ..)` opens
  a menu must give the pressed node an accessibility id starting with `ui::MENU_ID_PREFIX`, as sidebar thread rows,
  Files rows, replies (their markdown Document), prompts (a `Label` named "Prompt: <first words>"), text fields
  (`menu:<their id>`) and dock tabs do. `MENU_GAPS` is empty since #168. When the node is drawn in another file (the
  kit draws dock tabs), list the pair in `MENU_ELSEWHERE`; the audit checks that file sets the id. A dock panel whose
  tab the app opens a menu on says so with `Panel::tab_menu`: the kit's id reads it, and `attach_tab_bar` needs it as
  well as its Terminal or Surfaces panel; a closed dock's tabs get none. The rule is per file: a second menu in a file
  that already sets one id passes, so give each new menu its own id and check it live. AXShowMenu is a right press and release at the
  centre of the node's part on screen (its frame cut by its AX ancestors' and its window's: a reply taller than the
  timeline has its own centre off screen, where a press opens nothing, #194): on markdown, only a left or middle release follows a link, so it can't open one (#168).
- **Every virtualized list registers a scroll area (static audit, #190).** A file that builds a GPUI `list` or
  `uniform_list` puts `.a11y_list_area(&state)` (`_inset` for what floats over its edges) or
  `.a11y_uniform_list_area()` on the list's wrapper, so Tab and AXScrollToVisible can bring a row's control into
  view. A list area records the list's own viewport, not the wrapper (which may hold a find bar). See keyboard.md for
  the reveal itself. One level only: a control in an inner scroll box that has itself scrolled out of the timeline
  gets the inner box scrolled, not the timeline.
- **No unnamed group (#201).** macOS reads `Group`, `Paragraph`, `ListItem` and `Document` as AXGroup, and an unnamed
  one is an empty stop for a screen reader (each table link sat in one). Name the node (a markdown text with links is
  named by its text, `markdown/own/text.rs`) or give it no role. `ui::test_support::name_problems` reports
  `UNNAMED_GROUP` on every surface `a11y_surfaces_test` draws; a custom element (no `test_support`) needs its own test.
- **Every Tab stop, on every main surface (`workspace/focus_walk_test.rs`).** Tab and Shift-Tab walk the sidebar, a
  thread, the empty tools sheet and Settings closed with Esc until a stop repeats; each stop must be a named kit
  control drawn inside the window, and the focus is never empty. Its `KNOWN` list works as the names test's does. The
  rules it checks: [keyboard.md](keyboard.md), "Focus model".
- **A ring only a person sees.** `focus_visible(|s| s.border_color(ring))` (the `focusable` row helper) recolors a
  border; on an element with no border width it draws nothing, and no test reads paint. The Changes file rows and diff
  gutters passed every walk with no ring until a live check looked (#231): give such a row `.border_1()` with a
  transparent color, and check a new roving stop's ring in a screenshot.
- **`.test_support()` before `.track_focus(..)`.** The observed wrapper records an element's focus handle only when
  `track_focus` is called on it; `el.track_focus(&h).test_support()` draws and focuses fine but its snapshot never
  says `focused`, so `focused_node` finds nothing (Providers' rows, 2026-12-06). Write `el.test_support().track_focus(&h)`.
