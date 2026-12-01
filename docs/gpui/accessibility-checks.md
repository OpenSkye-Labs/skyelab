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
  tab the app opens a menu on says so with `Panel::tab_menu`, which both the kit's id and `attach_tab_bar` read, so
  they can't disagree; a closed dock's tabs get none. The rule is per file: a second menu in a file that already sets
  one id passes, so give each new menu its own id and check it live. AXShowMenu is a right press and release at the
  node's centre: on markdown, only a left or middle release follows a link, so it can't open one (#168).
- **Every virtualized list registers a scroll area (static audit, #190).** A file that builds a GPUI `list` or
  `uniform_list` puts `.a11y_list_area(&state)` (`_inset` for what floats over its edges) or
  `.a11y_uniform_list_area()` on the list's wrapper, so Tab and AXScrollToVisible can bring a row's control into
  view; `LIST_NO_STOPS` names the few that never scroll. See keyboard.md for the reveal itself.
