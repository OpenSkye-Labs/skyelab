#!/usr/bin/env bash
# Repeatable performance runs (docs/debugging-perf.md). Builds the `profiling` profile with debug
# assertions (so the fake agent is honored), makes a fixture HOME with examples/perf_fixture.rs (40 projects,
# 600 threads, one thread of ~7,000 events left open), runs one scripted scenario and prints what it measured:
# launch milestones, frame times read back from the SKYELAB_TRACE trace, and the busiest views' renders. Debug mode
# is on through the fixture's Developer mode, so frames are timed but no overlay ticks.
#
#   scripts/perf.sh open        launch on the long thread, scroll up through it, quit
#   scripts/perf.sh stream      launch on the long thread, send "turn" then "stream" (1,500 deltas), quit when it ends
#   scripts/perf.sh sidechat    launch on the long thread, send "turn", then "/side stream" (a side chat streams 1,500
#                               deltas beside it); the main timeline should not redraw while only the side chat streams
#   scripts/perf.sh palette     open the command palette and type eight keys one at a time, then close it
#   scripts/perf.sh dialogstream  send "turn" then "stream", open the palette mid-stream for 8 s, close it
#   scripts/perf.sh timeline    launch on the long thread, send "turn" then "timeline" (every rich row, a turn-end fold,
#                               a plan and a question left waiting), quit through the quit dialog after 8 s
#   scripts/perf.sh search      type a query into the sidebar search, a key at a time, then clear it
#   scripts/perf.sh startup     launch and quit twice on the same HOME: cold, then warm
#   scripts/perf.sh idle        launch, wait 10 s, quit (frames drawn while idle; the overlay is off)
#   scripts/perf.sh leaks       open 48 threads, 20 terminals, settings 20 times, the gallery 5 times, Dump Debug
#                               State after each round (live counts and memory_mb in home/.../skyelab-dev/debug/state-*.json)
#   scripts/perf.sh preview     open a 10,000-line and a 1 MB file in the Preview tab through the file picker, wheel
#                               scroll each, turn Edit on, type twenty keys and undo them; frames after the preview
#                               first draws; it fails on a run with under 20 such frames (it never reached the preview)
#   PERF_BIN=<skyelab binary> scripts/perf.sh preview    run another build (main's, for a before/after) on the fixture
#   PERF_BASELINE=<an earlier run's output dir> scripts/perf.sh preview   also fail when the median or worst frame
#                               is over the baseline's by more than 25% and 2 ms
#   PERF_SAMPLY=1 scripts/perf.sh open     also record a samply CPU profile of the run
#   PERF_FEATURES=dhat-heap scripts/perf.sh open   build with extra features (hotpath, dhat-heap, ...)
#
# Everything lands in target/perf/<scenario>-<time>/: home/, trace.json, stderr.txt, profile.json.gz.
set -euo pipefail
cd "$(dirname "$0")/.."
scenario="${1:?usage: scripts/perf.sh open|stream|sidechat|palette|dialogstream|timeline|search|startup|idle|leaks|preview}"
here="$PWD"
fx="$here/crates/skyelab-app/tests/fixtures"

export CARGO_PROFILE_PROFILING_DEBUG_ASSERTIONS=true
features=()
[ -n "${PERF_FEATURES:-}" ] && features=(--features "$PERF_FEATURES")
if [ -n "${PERF_BIN:-}" ]; then
  cargo build -q --profile profiling -p skyelab-app --example perf_fixture
  bin="$PERF_BIN"
else
  # Two builds: one cargo call would unify the example's dev-dependency features (skyelab-ui/test-support) into the app.
  cargo build -q --profile profiling -p skyelab-app ${features[@]+"${features[@]}"} --bin skyelab
  cargo build -q --profile profiling -p skyelab-app --example perf_fixture
  bin="$here/target/profiling/skyelab"
fi

out="$here/target/perf/$scenario-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$out"
"$here/target/profiling/examples/perf_fixture" "$out/home" ${PERF_FIXTURE_ARGS:-}

# The window opens at x 80, y 60, 1400 x 900 (the fixture's settings.toml); points below are window points: the
# composer at 700,722, the sidebar search at 80,66. The thread opens at its first turn, so `open` scrolls down.
wait_s() { local w=""; for _ in $(seq 1 "$1"); do w+=",wait"; done; printf '%s' "${w#,}"; }
case "$scenario" in
  open) actions="$(wait_s 3)$(for _ in $(seq 1 15); do printf ',scroll:700;450;-60'; done),$(wait_s 1)" ;;
  # The fake replays a canned turn before it reads the first prompt, so a plain turn goes first: the stream then
  # arrives inside a running turn, as a real agent's does (the timeline glides only then). A turn still running at
  # the end makes Quit ask, so a second Quit (below) quits.
  stream) actions="$(wait_s 2),click:700;722,keys:t u r n cmd-enter,$(wait_s 2),keys:s t r e a m cmd-enter,$(wait_s 25),skyelab::Quit" ;;
  sidechat) actions="$(wait_s 2),click:700;722,keys:t u r n cmd-enter,$(wait_s 2),keys:/ s i d e space s t r e a m cmd-enter,$(wait_s 25),skyelab::Quit" ;;
  palette) actions="$(wait_s 2),keys:cmd-k,wait$(for k in s e t t i n g s; do printf ',keys:%s' "$k"; done),keys:escape,$(wait_s 1)" ;;
  dialogstream) actions="$(wait_s 2),click:700;722,keys:t u r n cmd-enter,$(wait_s 2),keys:s t r e a m cmd-enter,$(wait_s 3),keys:cmd-k,$(wait_s 8),keys:escape,$(wait_s 14),skyelab::Quit" ;;
  # The turn leaves a question waiting, so the quit dialog asks: the second Quit (below) quits.
  timeline) actions="$(wait_s 2),click:700;722,keys:t u r n cmd-enter,$(wait_s 2),keys:t i m e l i n e cmd-enter,$(wait_s 8),skyelab::Quit" ;;
  search) actions="$(wait_s 2),click:80;66,$(for k in p a r s e r; do printf 'keys:%s,' "$k"; done)keys:backspace backspace backspace backspace backspace backspace,$(wait_s 1)" ;;
  idle) actions="$(wait_s 6)" ;;
  leaks)
    # Dump Debug State, then each kind of view opened and left again; a dump after each round. Sidebar rows sit
    # 87 points apart from y 134; a wheel scroll brings the next ones up.
    d=skyelab::DumpDebugState
    actions="$(wait_s 2),$d"
    for _ in $(seq 1 6); do
      for k in 0 1 2 3 4 5 6 7; do actions+=",click:100;$((134 + 87 * k))"; done
      actions+=",scroll:100;400;-9"
    done
    actions+=",$d"
    for _ in $(seq 1 20); do actions+=",skyelab::NewTerminal,keys:cmd-w"; done
    actions+=",$d"
    for _ in $(seq 1 20); do actions+=",skyelab::OpenSettings,skyelab::GoBack"; done
    actions+=",$d"
    for _ in $(seq 1 5); do actions+=",skyelab::OpenUiGallery,window:1,keys:cmd-w,window:0"; done
    actions+=",$d" ;;
  startup) actions="$(wait_s 2)" ;;
  preview)
    # Two files in the long thread's project; the Preview tab opens on the right (wheel at 1150,450; Edit at 1345,55).
    proj="$out/home/work/project-00"
    awk 'BEGIN { for (i = 0; i < 10000; i++) printf "fn f%d(a: u32) -> u32 { a + %d } // line %d of ten thousand\n", i, i, i }' > "$proj/big.rs"
    awk 'BEGIN { while (n < 1048576) { s = sprintf("    let value_%d = compute(input, other_argument); // ordinary code\n", i++); printf "%s", s; n += length(s) } }' > "$proj/mega.rs"
    scrolls() { for _ in $(seq 1 15); do printf ',scroll:1150;450;-60'; done; }
    actions="$(wait_s 2),keys:cmd-p,keys:b i g . r s,wait,keys:enter,$(wait_s 2)$(scrolls),keys:cmd-p,keys:m e g a . r s,wait,keys:enter,$(wait_s 2)$(scrolls)"
    actions+=",click:1345;55,click:1000;300,keys:a b c d e,keys:f g h i j,keys:k l m n o,keys:p q r s t"
    for _ in $(seq 1 20); do actions+=",keys:cmd-z"; done
    actions+=",$(wait_s 1)" ;;
  *) echo "unknown scenario $scenario" >&2; exit 2 ;;
esac
actions+=",skyelab::Quit"

run() {
  local trace="$1"
  local cmd=("$bin")
  if [ -n "${PERF_SAMPLY:-}" ]; then
    cmd=(samply record --save-only --unstable-presymbolicate -o "$out/profile.json.gz" "$bin")
  fi
  HOME="$out/home" SKYELAB_VERIFY_TOPMOST=1 SKYELAB_VERIFY_ACTIONS="$actions" \
    SKYELAB_TRACE="$trace" SKYELAB_DEBUG_RENDERS=1 \
    SKYELAB_CLAUDE_BIN="$fx/fake-claude.sh" SKYELAB_GH_BIN="$here/crates/skyelab-git/tests/fixtures/fake-gh.sh" \
    SKYELAB_TAILSCALE_BIN="$fx/fake-tailscale.sh" \
    "${cmd[@]}" 2>>"$out/stderr.txt" || true
}

# The timeline's motion from a trace's `scroll` events, frame times and Timeline renders, as one JSON object.
motion='
  ([.[] | select(.cat == "skyelab::scroll") | .args | {top: (.top | tonumber), end: (.end | tonumber), f: (.following | tostring == "true"), turn: (.turn | tostring)}]) as $s
  | ([$s[] | select(.f) | .top - .end] | sort | if length > 0 then .[length / 2 | floor] else 0 end) as $off
  | [range(1; $s | length) | {m: ($s[.].top - $s[. - 1].top | fabs), gap: (if $s[.].f then 0 else ($s[.].end + $off - $s[.].top | fabs) end), turn: $s[.].turn}
     | select(.m > 0.01)] as $mv
  | ([$mv[] | .m] | sort) as $ms
  | ([.[] | select(.cat == "skyelab::frame") | .args.ms | tonumber] | sort) as $f
  | {draws: ($s | length), moved: ($mv | length),
     jumps: ([$mv[] | select(.turn != "false" and .m > 8 and .m > 0.9 * (.m + .gap))] | length),
     p50: (if ($ms | length) > 0 then $ms[($ms | length) / 2 | floor] * 10 | round / 10 else 0 end),
     max: (if ($ms | length) > 0 then $ms[-1] * 10 | round / 10 else 0 end),
     p95_ms: (if ($f | length) > 0 then $f[($f | length) * 0.95 | floor] else 0 end),
     timeline_renders: ([.[] | select(.ph == "B" and .name == "render" and (.args.view | tostring | test("^\"?Timeline\"?$")))] | length)}'

report() {
  local trace="$1"
  echo "== $scenario ($(basename "$trace"))"
  grep -E 'after launch|slow frame' "$out/stderr.txt" | sed 's/^/  /' | tail -n 20 || true
  jq -r '
    [.[] | select(.cat == "skyelab::frame") | .args.ms | tonumber] as $f
    | ($f | sort) as $s
    | if ($s | length) == 0 then "  no frames in the trace" else
      "  frames \($s | length), p50 \($s[($s | length) / 2 | floor] * 10 | round / 10) ms, p95 \($s[($s | length) * 0.95 | floor] * 10 | round / 10) ms, max \($s[-1] * 10 | round / 10) ms, over 16 ms: \([$s[] | select(. > 16)] | length)"
      end' "$trace"
  # How frame time grows with the reply: p50 per 10 s of the run (flat means a delta costs the same at any length).
  [ "$scenario" = stream ] && jq -r '
    [.[] | select(.cat == "skyelab::frame") | {t: .ts, ms: (.args.ms | tonumber)}] | sort_by(.t)
    | (.[0].t) as $t0 | group_by(((.t - $t0) / 10000000) | floor)
    | map((map(.ms) | sort) as $s | "\($s[($s | length) / 2 | floor] * 10 | round / 10)") | "  p50 per 10 s: " + join(" / ") + " ms"' "$trace"
  # How the timeline moved between its draws (`scroll` events). A jump is a move over 8 px that covers over 90% of the
  # way to where the view rests in one frame: a snap covers all of it, the spring at most ~80% even at 20 fps. Only
  # moves while a turn runs count (opening a thread and a send jump on purpose); a trace from before the `turn`
  # field counts every move.
  # The view rests at the list's end, `top - end` px past it (the list's padding): read off the draws that follow it.
  jq -r "$motion"' as $m | "  timeline: \($m.draws) draws, \($m.moved) moved, \($m.jumps) jumps, move p50 \($m.p50) px, max \($m.max) px"' "$trace"
  jq -r '[.[] | select(.ph == "B" and .name == "render") | .args.view] | group_by(.) | map({v: .[0], n: length}) | sort_by(-.n) | .[:8] | map("\(.v)=\(.n)") | "  renders: " + join(" ")' "$trace"
}

if [ "$scenario" = startup ]; then
  sed -i '' '/^view = /d' "$out/home/Library/Application Support/skyelab-dev/settings.toml"
  run "$out/trace-cold.json"; report "$out/trace-cold.json"
  : > "$out/stderr.txt"
  run "$out/trace-warm.json"; report "$out/trace-warm.json"
else
  run "$out/trace.json"; report "$out/trace.json"
fi
if [ "$scenario" = stream ] || [ "$scenario" = timeline ]; then
  jq "$motion" "$out/trace.json" > "$out/motion.json"
  echo "  motion: $(jq -c . "$out/motion.json")"
  # PERF_BASELINE=<an earlier run's dir> fails a run with over 2 jumps while a turn runs, a p95 frame over the
  # baseline's by 25% and 2 ms, more Timeline renders than the baseline's plus 10% plus 12 (a 200 ms glide at 60 fps)
  # for each of its jumps, under half its moves, or a panic.
  if [ -n "${PERF_BASELINE:-}" ]; then
    [ -f "$PERF_BASELINE/motion.json" ] || jq "$motion" "$PERF_BASELINE/trace.json" > "$PERF_BASELINE/motion.json"
    echo "  baseline: $(jq -c . "$PERF_BASELINE/motion.json")"
    over=$(jq -rn --slurpfile a "$out/motion.json" --slurpfile b "$PERF_BASELINE/motion.json" '$a[0] as $a | $b[0] as $b
      | [ (select($a.jumps > 2) | "\($a.jumps) jumps"),
          (select($a.p95_ms > $b.p95_ms * 1.25 + 2) | "p95 \($a.p95_ms) ms against \($b.p95_ms)"),
          (select($a.timeline_renders > $b.timeline_renders * 1.1 + 12 * $b.jumps) | "\($a.timeline_renders) Timeline renders against \($b.timeline_renders) and \($b.jumps) jumps"),
          (select($a.moved < $b.moved * 0.5) | "only \($a.moved) moves against \($b.moved): the timeline barely moved") ]
      | join(", ")')
    if grep -q panicked "$out/stderr.txt"; then over="${over:+$over, }the app panicked"; fi
    if [ -n "$over" ]; then echo "  worse than the baseline: $over" >&2; exit 1; fi
  fi
fi
if [ "$scenario" = preview ]; then
  # Frames from the preview's first draw on: launch frames are the same in any build.
  jq '([.[] | select(.ph == "B" and .name == "render" and (.args.view | tostring | test("PreviewPanel"))) | .ts] | min) as $t0
      | [.[] | select(.cat == "skyelab::frame" and $t0 != null and .ts >= $t0) | .args.ms | tonumber] | sort
      | {drew: ($t0 != null), frames: length,
         p50: (if length > 0 then .[length / 2 | floor] else null end), max: (if length > 0 then .[-1] else null end)}' \
    "$out/trace.json" > "$out/preview.json"
  echo "  preview: $(jq -c . "$out/preview.json")"
  if [ "$(jq '.frames' "$out/preview.json")" -lt 20 ]; then
    echo "  the preview never drew (or drew under 20 frames): the run measured nothing" >&2
    exit 1
  fi
  if [ -n "${PERF_BASELINE:-}" ]; then
    if [ "$(jq '.frames' "$PERF_BASELINE/preview.json")" -lt 20 ]; then
      echo "  the baseline run never reached the preview: nothing to compare" >&2
      exit 1
    fi
    over=$(jq -n --slurpfile a "$out/preview.json" --slurpfile b "$PERF_BASELINE/preview.json" \
      '[("p50", "max") as $k | select($a[0][$k] > $b[0][$k] * 1.25 + 2) | "\($k) \($a[0][$k]) ms against \($b[0][$k])"] | join(", ")')
    echo "  baseline: $(jq -c . "$PERF_BASELINE/preview.json")"
    if [ "$over" != '""' ]; then echo "  slower than the baseline: $over" >&2; exit 1; fi
  fi
fi
for f in "$out"/home/Library/Application\ Support/skyelab-dev/debug/state-*.json; do
  [ -f "$f" ] && jq -c '{memory_mb, live, children: (.child_processes | length)}' "$f"
done
echo "  output: $out"
