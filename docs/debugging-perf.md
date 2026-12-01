# Performance runs

Part of [debugging.md](debugging.md).

`scripts/perf.sh <scenario>` is the repeatable benchmark: it builds the `profiling` profile, makes a fixture HOME
with `crates/skyelab-app/examples/perf_fixture.rs` (40 projects, 601 threads, one "Long history" thread of ~6,800
events with tool rows, diffs, mermaid diagrams, tables and HTML cards, restored open at launch, Developer mode on so
frames are timed without the overlay's tick), drives the app with `SKYELAB_VERIFY_ACTIONS` and quits it. It prints:

- launch milestones from stderr: `first frame`, `threads listed` and `thread replayed`, in ms after `main` started
  (debug mode prints them and logs them as `frame` entries);
- frame count, p50, p95, max and how many took over 16 ms, read from the `frame` events (field `ms`) every timed
  frame writes into the `SKYELAB_TRACE` trace;
- for `stream`, the p50 per 10 s of the run too (flat when a delta costs the same at any reply length);
- for `stream` and `timeline`, how the timeline moved, from the `scroll` event each timeline draw writes (its top
  and end in pixels, its rows, whether GPUI follows its end; never text): draws, moves, and jumps (a move over 8 px
  that covers over 90% of the way to where the list rests in one frame). `PERF_BASELINE=<an earlier run's dir>` then fails
  a run with over 2 jumps while a turn runs, a p95 frame over the baseline's by 25% and 2 ms, more Timeline renders
  than the baseline's plus 10% plus 12 per baseline jump (each snap becomes a glide of a few frames), under half the
  baseline's moves, or a panic;
- the busiest views' renders in the run.

| Scenario | What it does |
|---|---|
| `open` | launch on the long thread, wheel-scroll down through it |
| `stream` | send `turn`, then the fake agent's `stream` prompt (1,500 deltas, inside a running turn), wait for it |
| `sidechat` | send `turn`, then `/side stream`: a side chat streams beside the long thread; the main `Timeline` should not render (stderr's `renders/s` lines) |
| `palette` | open the command palette and type a key at a time: `Workspace` should not render while it is open |
| `dialogstream` | `stream` in the main thread with the palette open for 8 s of it |
| `timeline` | send `turn`, then `timeline` (every rich row, a turn-end fold, a plan and a question left waiting); quits through the quit dialog |
| `search` | type into the sidebar search a key at a time, then clear it |
| `startup` | launch and quit twice on one HOME (cold, then warm), no thread open |
| `idle` | launch and wait: after the caret blink's 5 s timeout it should draw nothing |
| `preview` | a 10k-line and a 1 MB file in the Preview tab: scroll, Edit, type, undo; median and worst frame from its first draw |

`PERF_BIN` and `PERF_BASELINE` compare builds (the script's header).

Launch frame numbers for `open`, and what didn't speed them up: [debugging-launch-frames.md](debugging-launch-frames.md).

`PERF_SAMPLY=1` records a samply profile of the run (with a `.syms.json` sidecar), and
`scripts/profile-top.py <profile.json.gz>` prints the main thread's top functions without the Firefox Profiler
(`SPAN=50-57` limits it to a stretch, in seconds). `PERF_FEATURES=dhat-heap` (or `hotpath`) builds with a profiler.

