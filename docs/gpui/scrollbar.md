# Scrollbar and scroll bounce

- Ours since stage 8e, like for like with gpui-base 0.11.0's: `Scrollbar::vertical(&handle)` overlays the right edge
  of the handle's viewport (`.viewport_from_layout()` takes its own bounds, as the diff viewer's overlay does). A
  `ScrollbarHandle` is a `ListState`, `PaddedList` (command list), the text area's `Scroll` or a plain div's
  `ScrollHandle` (every page through `edge_fade::with_vertical_fades`, #286: a fade alone read as a card clipped by the
  modal's edge). Only vertical bars: no call needs another axis.
- A bar's state is keyed by its call site (`ElementId::CodeLocation`) under its ancestors' ids. A helper that builds
  bars for several scrollers drawn at once (the Settings nav and page) wraps each in a div whose `.id()` is that
  scroller's name, or they share one hover/fade state.
- Mode (`ScrollbarMode`) comes from the system once at `ui::init`: macOS auto-hide → Scrolling, else Hover. Shows
  for 2 s after a scroll, drag or hover; fades in 300 ms linear, out 500 ms ease-in-cubic, a reversal scaled by the
  distance left. In Hover mode the hovered thumb slides in. A hidden Scrolling-mode bar ignores the pointer.
- Times come from `cx.background_executor().now()` (theirs read wall time), so tests step the fade with
  `advance_clock`. Asks for frames only while a fade or width change runs; the 2 s hold ends on one timer.
- `ScrollBounce` owns its child's vertical wheel: the innermost under the pointer takes it, line deltas and Reduce
  Motion only scroll, and on macOS a trackpad stretches past the ends (0.075 tracking, 36 px limit) and springs back.
- Colors are `Theme::scrollbar` (the track, the background by default), `scrollbar_thumb` and `scrollbar_thumb_hover`.
- GPUI snaps each quad edge to device pixels (halves toward zero): a test that reads painted thumbs snaps its
  expected values the same way. `scrollbar_parity_test` and `scroll_bounce_parity_test` check ours against frozen records of gpui-base's;
  `scrollbar_motion_test` steps ours against a frozen copy of their motion (`scrollbar_reference.rs`).
