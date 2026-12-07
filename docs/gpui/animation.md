# GPUI rules: Animation

Part of [docs/gpui.md](../gpui.md); the same rules apply. Learned building onboarding's motion
(`workspace/onboarding/motion.rs`).

- Use `AnimationExt::with_animation(id, Animation::new(d).with_easing(..), |el, t| ..)` for motion, one-shot (never
  `.repeat()` for decoration). A one-shot animation asks for frames (`window.request_animation_frame`) only until it
  ends, so a settled page draws 0 frames. Test that with `window.simulate_next_frame(cx)`: it runs the frame callbacks
  and returns how many there were, so a count above 0 right after a change and 0 once settled proves both
  (`onboarding_idle_test.rs`).
- The animation's state is element state keyed by its id, kept only while the element draws every frame. A new id
  (the step's index in a page's id) starts it again; the same id across renders keeps it finished. So key a page by
  what it shows, and a list row by the row's own key, never by a counter that changes on every render.
- GPUI has no animation delay. To stagger rows, give each a longer duration and an easing that stays at 0 for the
  delay's share: `ease(((t - start) / (1 - start)).clamp(0., 1.))`. (Onboarding no longer staggers: Rex's crossfade
  moves the whole page at once.)
- A slide is `.relative()` plus `.left(px(..))` (or `.top`) inside the animator: an offset that doesn't move layout
  around it, so the page's height doesn't jump while it slides.
- `App::reduce_motion` makes every `with_animation` draw its end state with no frames, but GPUI never reads the OS
  setting and has no notification for it (desktop platforms emit no `on_app_lifecycle` events). On macOS SkyeLab
  reads `defaults read com.apple.universalaccess reduceMotion` off the UI thread (`ui::motion::follow_reduce_motion`)
  at launch and again on every workspace window activation, which is when a user comes back from System Settings.
  `set_reduce_motion` redraws only when the value changed. It returns at once under `cfg(test)`, or a test's window
  activation would pull the machine's setting in.
- **A looping icon (a spinner) turns in the scene, never through `with_animation(.., .repeat())`.** A repeating
  `with_animation` calls `request_animation_frame`, which notifies the view that drew it on every vsync, so the whole
  view (and, through `mark_view_dirty`, every ancestor) re-renders 60 times a second: a spinner in a sidebar row would
  rebuild the sidebar list for as long as a thread works. `Svg::with_timed_transformation(TimedTransformation::rotation(..))`
  paints the glyph once as an animated sprite, and the window moves it on each present with no view rendering
  (gpui `Scene::advance_animations`; a cached view's replay keeps it moving). It draws its start pose under
  `reduce_motion`. `ui::Spinner` (and `ui::Icon::timed`) wrap it; a test sees it as the `spinner` debug selector, and
  proves the cost by counting the drawing view's renders over simulated frames: 0 (`sidebar_spinner_test.rs`).
- **A breathing icon is the same scene animation**: `ui::Icon::pulse()` puts a `TimedTransformation` from
  `Transformation::alpha(1.)` to `alpha(0.35)`, `.alternate()`, on the glyph (a running turn's live row). GPUI can't
  mask text with a moving gradient, so T3's text shimmer is this pulse on the row's icon, at no render cost.
- A width "morph" (the current progress dot) is the animator setting `.w(px(from + (to - from) * t))`, keyed by the
  step shown: the dot that grows and the one that shrinks each get one run per change.
- A crossfade (Rex's step change, `onboarding/pages.rs::frame`) draws the old page a second time, `absolute().inset_0()`
  under the new one, fading out, with a `block_mouse_except_scroll()` layer between them (`occlude()` would also eat
  the wheel of the scroll area under it): GPUI has no pointer-events-none, and an
  element at opacity 0 still takes clicks, so the layer keeps a click during the fade off the old page while the
  new one, painted later, stays on top of it. `with_animation` has no done callback either: a `timer` task the length
  of the fade drops the old page and notifies once (one render, then 0), or it would sit there invisible, laid out and
  clickable forever. Skip the old copy entirely under `reduce_motion`. The copy sits under a new parent id, so every
  `with_animation` inside it starts over at t=0: draw its animated parts at their end state (`motion::hero`'s `still`).
- GPUI has no element transform or blur (`Transformation` exists only on `svg()`), so a zoom is the animator setting
  the element's size inside a fixed-size box (`motion::hero`): the box keeps layout still while the tile and its glyph
  scale. Put a test's `debug_selector` on the animated element, not on the fixed box, or its bounds never change.
- Fit an easing to a reference video with `ffmpeg -vf "tblend=all_mode=difference,signalstats"`: the per-frame
  difference is the motion's speed. Rex's speed falls about linearly from the first frame, which is ease-out quad
  (`1 - (1 - t)^2`); ease-out cubic front-loaded visibly more in the same measurement of our window recording
  (`screencapture -v -V 3 -l <id>`).


## App-wide motion (`ui/motion.rs`)

Measured from Rex at 60 fps (window-only `screencapture -v -V <s> -l <id>`; the capture is variable-frame-rate, so a
gap in timestamps means nothing moved). The rule: layout that moves rides one spring; things that appear fade in;
things that switch, get selected or go away change at once.

| Rex transition | Kind | Duration | Curve | SkyeLab |
|---|---|---|---|---|
| Palette open / close / selection | none | 0 | — | palette `DialogEntrance::None` |
| Sidebar hide | width collapse | ~250 ms to rest | critically damped spring, ω ≈ 41 rad/s (`Spring::new(153 ms)`) | every dock's close (`center_skin.rs`) |
| Sidebar show | width; 83% on the first frame | ~200 ms tail | same spring | the dock opens at once and its content fades in over `FADE_FAST`, ease-out quad (`center_skin::fade_in`, #238); none with Reduce Motion or on the window's first frame; a dock closed since launch counts as closed once that frame is drawn (`on_next_frame`) |
| Split pane | spring + ~100 ms fade, new pane scales up from ~0.88 | ~250 ms | same spring | new pane fades 100 ms and its frame shrinks from 0.88 on `spring_ease` (`terminal_split.rs::appear`); the old pane takes its new size at once |
| Zoom / close pane | rect morph; closing pane shrinks + fades, sibling grows | 150–250 ms | same spring | deferred: SkyeLab has no per-pane zoom, and a close would need the closed pane's last bounds to draw a fading copy |
| Tab new / switch / close, settings page, hover, focus | none | 0 | — | already instant |
| Toast | fade in, no slide | 150 ms | ease-out quad | `ui::toast` (our own layer); it fades out the same way (#101) |
| New list row | fade + ~0.97 scale | 80–100 ms | — | `motion::appear_row` (new thread in the sidebar, new timeline rows) |
| Menus, popovers | native (system) | — | — | already instant: `ui::PopupMenu`, `ui::Button::dropdown_menu`, the context menu, `Popover` and `HoverCard` have no motion. Floating overlays (`settings_modal`, `details_card`, `env_menu`) fade in over `FADE` / `FADE_FAST` with a `t³` shadow ramp (`motion::overlay_shadow`) and dismiss at once. |
| Streamed reply | each new markdown block (leaf) fades in once; text added while it fades joins it, text added after shows at once (T3's `.chat-markdown[data-streaming] > *`) | 600 ms | CSS ease-out | `ui::markdown::own::fade`; a reply that arrives whole (#117) or a live reply's first block starts its view empty so it fades too (`timeline_text::markdown`); a fade running when the reply settles finishes; only a new row's first draw fades (`Timeline::drawn`): a row scrolled out of the overdraw loses its element state, and drawn again it shows at once; a turn's result keeps the reply that landed in the same frame new (`answers::arrived_from`) |
| Chat follows its end while a turn runs | spring per frame on the list's top | ~250 ms to rest | `SPRING_PX` | `timeline_follow.rs` (a far end jumps to a viewport short first); a jump under `reduce_motion` |
| Expanded row, Scroll to end | the same glide to a set top / the end | ~250 ms | `SPRING_PX` | `timeline_list::after_layout`, T3's disclosure reveal |
| Approval / question card above the composer | fade in + 4 px rise, once per ask | 100 ms | ease-out quad | `motion::appear_row` in `ask_dock.rs`, keyed by the ask |
| Toast leaving | fade out, then gone | 150 ms | ease-out quad | `ui::toast` (a leaving toast takes no clicks) |
| Tools panel sheet (narrow window, T3's right-panel sheet) | slides in 32 px + fades in, backdrop dims to 60% of the background; a close (any path) slides it out over the page on the dock spring as the backdrop fades | 200 ms in, ~250 ms out | ease-out quad in, `SPRING_PX` out | `ui/dock/overlay.rs` (`motion::SHEET`, `SHEET_SLIDE`); `DockArea::toggle_dock` calls `DockAreaRenderer::start_close` for every close (#180) |
| Switch thumb | critically damped spring | ~150 ms to rest | `SPRING_PX` | `ui::Switch` (`ui/toggle.rs`) drives thumb `.ml(...)` via `ui::motion::spring`; 0 idle frames, snaps under `reduce_motion` |

- The values are constants in `ui::motion` (`FADE`, `FADE_FAST`, `SPRING_PX`, …); dialogs, toasts and the dock's
  resize handles read them from there, so one edit moves every user.
- `ui::motion::spring(id, target, Spring, window, cx)` is the retargetable spring (ours, `ui/motion_spring.rs`): it keeps position and velocity in
  keyed element state, asks for frames only while moving, settles within `epsilon` (use `SPRING_PX`, 0.5, over
  pixels or it chases sub-pixels), and adopts the target at once under `reduce_motion`. Its first call adopts the
  target, so keep calling it at rest (`with_travel(false)`) where a later change must animate from the current value.
- The dock skin (`ui::dock::Skin`) has no motion of its own and a closed dock renders nothing. A `DockAreaRenderer` can still animate a
  close: the dock asks `closed_dock_extent(placement)` how big to draw a closed dock and renders its content when that
  is above 0, so the skin answers with the spring's last value (`center_skin.rs`). The dock also reads that hook as the
  bottom dock's closed extent during a resize drag, so report more only while a close runs, started by any close
  (`DockAreaRenderer::start_close`, which `toggle_dock` calls), never while the dock is open. That hook has no window, so the
  value is one frame old; a test reads a frame after the one that advanced the clock. Hold the closing content at its
  open size and pin it to the edge beside the center: the frame clips it, and a terminal inside never resizes.
- Route every dialog through one helper (`ui::open_dialog`, which sets the entrance): a per-dialog default would
  drift.
- Toasts are SkyeLab's own (`ui/toast.rs`): one `ToastList` entity per window, kept in a global map by `WindowId`
  (the window being updated is missing from `cx.windows()`, so keep it by id when pruning), drawn by the workspace's
  render as a `deferred` layer with priority 100 (above the dialog layer's 50). `toast::push_system` posts the OS notification for a
  window in the background straight through GPUI (docs/gpui/kit.md, "Small pieces").
- A leaving toast fades unless Reduce Motion is on: every path that drops a live toast (its timer, ✕, the oldest past
  `MAX`) goes through `dismiss`; only a same-key replacement swaps at once. To measure a fade, sample `window.painted_quads()` alpha every
  10 ms (`workspace/toast_fade_measure_test.rs`), not screenshots. `with_animation`'s clock starts at the element's
  first layout, and a `#[gpui::test]` window lays out as soon as it is notified, so a late first frame can't be
  reproduced there.
- A fade over something with a shadow ramps the shadow by t³: GPUI has no group compositing, so a half-faded card
  shows its own shadow through as a dark slab.
- One curve source: `motion::ease_out_quad` (a `fn(f32) -> f32` for `with_easing`) and `motion::spring_ease`, the
  critically damped spring as a one-shot easing over `motion::SETTLE` (250 ms) for motion nothing retargets.
- "Appear once" needs a marker outside element state. A row in a virtual `list` is a fresh element each time it
  scrolls into view, and a terminal pane's element path changes when its parent splits, so keying `with_animation`
  by row or pane alone would replay. Record what appeared and when (`Sidebar::appeared`, `ThreadView::appeared`,
  `TerminalPanel::appearing`) and wrap only while that is recent (a timer clears the pane's). Rows give a late
  first draw 3× the fade before they just show.
- **Time a fade's window on the animation's clock.** `with_animation` runs on the executor's clock
  (`cx.background_executor().now()`, frozen in `#[gpui::test]` until `advance_clock`), so stamp "appeared" and check
  "still fading" with that same clock, never `Instant::elapsed()`: mixed, a test's row stayed 4 px down at t = 0 until
  real time ended the window between two snapshots on a slow runner (`chat_lane_test`, the timeline's
  `appear_while`). Stamp a fade with `ui::motion::Appeared`: only `Appeared::now(cx)` builds one, from that clock, so
  `appear_since` (the sidebar, the gallery), the timeline rows and the reply text's first-draw fade
  (`first_draw_of_new`) can't be handed an `Instant` from the wall clock. The file tree reads the same clock by hand.
  A fade test ends the fade with `cx.executor().advance_clock(..)`, never by clearing its stamp, or it skips the
  clock (`appear_click_test`, `timeline_fade_clock_test`). To test it without sleeping, stamp the row while it isn't drawn (a hidden
  sidebar), advance the clock past the window, then show it: it must draw settled (`sidebar_fade_clock_test`).
- **This rule alone did not hold** (PR #152, PR #161, which left one mix behind in `first_draw_of_new`, then #166),
  so it needs checks, not more care:
  - A test of a fade ends it with `cx.executor().advance_clock(..)`, never by clearing the state that says it's
    fading (`since = None`, `dock_advanced = None`). Cleared by hand, the test skips the clock entirely, so a mix of
    clocks still passes: real time stays frozen in a fast run and only a slow CI runner sees the fade end early.
  - A fade test advances the test clock past the fade while almost no real time passes, then asserts the row has
    settled. Motion timed with `Instant` fails it every time instead of only on a slow runner.
  - `ui::motion::Appeared` (PR #176) can only be built from the executor clock (`Appeared::now(cx)`), so a fade stamped with `Instant::now()` doesn't compile.
- **Once the fade ends, keep its id on the row.** `with_animation(id, ..)` adds `id` to the element path of
  everything inside, and GPUI keys element state (a button's pending press, hover, scroll) by that path. Dropping the
  wrapper when the fade is over moved the path, so a press made during the fade did nothing on release: Send again
  failed on slow CI (`appear_click_test`). `motion::appear_while` (and `appear_since`) puts the row under
  `div().id(id)` after the fade; the id is the row's own, never one per appearance. Where an extra div would change
  layout (a split's pane, a sized flex child), draw the entrance as a veil over the element instead
  (`terminal_split.rs::appear`): a background-colored layer fading out composites like the element fading in.
- No transform, so a "grow" that must not reflow keeps the final layout and hides the difference: a new terminal pane
  has its final size (the grid resizes once) and four background-colored bars of `relative()` width cover its edges
  and shrink to 0; a new list row (`motion::appear_row`) uses `.relative().top(px(4. * (1. - t)))` + `.opacity(t)` so
  neither its width (line wrapping on multi-line messages) nor the list's height ever moves mid-fade.
- Reduce Motion works across platforms: macOS reads `defaults read com.apple.universalaccess reduceMotion`, Linux reads
  `gsettings get org.gnome.desktop.interface enable-animations`, and Settings → Appearance → Motion (`MotionMode::Reduced`)
  lets any platform turn animations and loading spinners off immediately (`ui::motion::apply_reduce_motion`).
- A drag the dock skin owns (a dock's resize handle) can still be watched
  from the skin: paint a `canvas` over the dock that registers **capture-phase** window mouse listeners (the handle
  calls `stop_propagation` in bubble), arm on a press inside the handle's hit area (5 px at the edge), and act on the
  release only if `cx.has_active_drag()` (still set during the release's listeners), so a press with no drag (one
  under a dialog) never counts. Don't require the drag on moves: GPUI starts it a move late, so a quick flick lands
  before it. Act through `window.defer`, after the skin's own mouse-up settles the drag (`center_skin.rs::track_sidebar_drag`).
  The canvas needs `.absolute().inset_0()`: an absolute box with no offsets stays at its flow position (below the
  content), so its bounds were off the dock and every press missed.
- A drag whose source disappears mid-drag (the hidden sidebar's restore handle, gone once the sidebar shows) keeps
  working if the `on_drag_move::<T>` listener sits on an element that stays drawn, such as the workspace root: it
  fires on every move while a `T` is dragged, wherever the pointer is.
- **`transition("name", ..)` keys its state by the element-id path where it runs, plus the name.** Called while a view
  renders (not inside an element's own layout), two components drawn by the same view share one animation, and an
  idle one pulls the other's value back every frame: key it by the component's id, `transition((id, "name"), ..)`
  (`ui/dock/handle.rs`; a reduce-motion test can't see it, `each_handle_animates_its_own_pill` pumps frames).
- **Building an element that calls `ui::motion::transition` outside a draw panics** (it reads element state). Keep the
  plain style part in its own fn (`ui/dock/handle.rs` `band`) so a unit test can read `style().mouse_cursor` without a
  window.
- **Time a fade on the executor's clock** (`cx.background_executor().now()`), never `Instant::now()`: the app's
  executor reads the wall clock, a `#[gpui::test]` reads the test clock, so `advance_clock` drives the fade and a
  test needs no sleep (the stream fade used the wall clock, and its draw tests slept 400 ms).
- **A timer-driven fade redraws its view, not a frame request**: `simulate_next_frame` counts frame callbacks, and
  a `TextViewState` fade ticks on a 33 ms timer that notifies, so a test counts renders
  (`debug_renders::take_test_count("MarkdownOwn")`) instead. The notify dirties every ancestor view (thread view,
  timeline) too, so a test that pins another motion's render budget pushes a row that doesn't fade.
- **Work started before a state's first draw must survive the config that draw brings**: the markdown block parser
  arrives on the first draw and re-parses the same text; that `replace` cleared the fades the text had just started.
  A re-parse of the same source keeps them (lesson: a state that gets config on its first draw redoes its work).
- A fade around content that lives on (a dock's panels) is a plain div with no id, added only while it runs, with its
  opacity computed from `motion::Appeared` and a `request_animation_frame` per frame. `with_animation` needs an
  element id, and an id that comes and goes changes every child's element id, which resets their scroll and element
  state when the fade starts and again when it ends (#238).
- **A test that clicks inside the tools sheet settles its slide-in first** (#251). Mid-slide the sheet sits up to
  `SHEET_SLIDE` right of its rest, so a control at its right edge (the sheet's Close panel button) was laid out past
  the window and the click missed. Advance the executor clock and draw frames until the motion ends
  (`dock_sheet_close_test::settle`), then read bounds.
