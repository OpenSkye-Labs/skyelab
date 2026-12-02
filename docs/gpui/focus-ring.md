# GPUI rules: Focus rings and where focus lands

Part of [docs/gpui.md](../gpui.md), beside [keyboard.md](keyboard.md); the same rules apply.

- **A control's keyboard ring goes with a mouse press, not a mouse move** (#238). GPUI's `focus_visible` follows the
  last input, and any `MouseMove` counts as mouse input, so nudging the pointer hid the ring while the keys still
  had the control. Kit controls use `Pressable::keyboard_ring`, and other rings use `ui::keyboard_ring::ring`. A key
  press shows rings in its window and a mouse press hides them (`window_root`). `focus_ring_sites_test` fails on
  `.focus_visible(` anywhere outside `keyboard_ring.rs`. In tests each drawn ring records a `focus-ring` debug
  selector, so a test can check what the ring covers.
- **A ring covers the thing the keys act on**. The diff's line stop lives on its gutter (a11y node, focus handle),
  but the ring is drawn over the whole row (`ChangesView::diff_ring`). A ring on the gutter alone read as a
  line-number button.
- **The status bar is an F6 area and Tab's last group** (#238). It is a named Toolbar that tracks the workspace's
  `status_focus`, and it draws its own F6 ring inside itself, because a ring over it would be clipped at the window
  edge. Tab order sorts by tab-group path, so `.tab_group().tab_index(1)` puts its controls after every index-0
  stop (rail, docks, page). Without it, Tab went from the rail's Settings to the bar.
- **A surface opened from the status bar or a button puts the keys on a named stop inside it** (#235). Devices lands
  on its named group root. Sharing lands on its switch, and Changes opened by the composer's button lands on the
  Changes panel. A key-bound action used while typing (`OpenChanges` from the prompt) leaves the keys where they
  were. The focus walk test (`focus_walk_test::walk`) covers each opener.
- **A key press that opens a surface must not also work the control it lands on**. Sharing's switch gets focus as the
  panel opens, so a test opens Sharing by click and by key press and checks that the switch's state did not change.
  Only a later, deliberate press toggles it (`sharing_open_unchanged`).
