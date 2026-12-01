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
  a menu must give the pressed node an accessibility id starting with `ui::MENU_ID_PREFIX`, as sidebar thread rows
  and Files rows do. Files still waiting are in the audit's `MENU_GAPS`, each with its issue (#168). The rule is per
  file: a second menu in a file that already sets one id passes, so give each new menu its own id and check it live.
