#!/bin/sh
[ "$1" = --version ] && { echo '2.1.0 (Claude Code)'; exit 0; } # the Welcome page's agent list
# Stand-in for `claude` that calls SkyeLab's MCP tools (tests and SKYELAB_CLAUDE_BIN). A prompt
# `mcp:<tool>:<json args>` makes one tools/call through the proxy named in --mcp-config, shown as a
# tool_use + tool_result pair; `delegate <project id>` is short for a start_thread there (easy to type
# in /loop-verify-ui; `delegate <project id> hold` starts a child that never finishes, `delegate <project id> permit` one that asks to run `make deploy` and waits for the answer), `browse <url>` for a browser_open, `title` for a browser_eval of document.title and `shot` for a browser_screenshot (echoed as text plus a base64 image block, as real claude does), `chart` for an html_render of a small bar chart (`chart cdn`: plus a script from a host off the allowlist), `peek` for an html_preview of it (light), `device <id>` for a device_open and `tap <id>` for a device_tap at 50,100; `hold` never finishes its turn; `permit` asks to run `make deploy` (a can_use_tool control request) and ends its turn once answered; `usage` reports two usage windows (rate_limit_event); `limit` ends its turn, then reports the account limited; `toolsearch` streams a finished ToolSearch call; any other prompt gets a short answer. Never contacts a real account.
# A title, commit or PR call (`-p ... --no-session-persistence`) answers as fake-claude.sh does, not with the session.
case " $* " in *" --no-session-persistence "*) exec sh "$(dirname "$0")/fake-claude.sh" "$@" ;; esac
head -n 1 "$(dirname "$0")/session.jsonl"
cfg=
while [ $# -gt 0 ]; do
  [ "$1" = "--mcp-config" ] && cfg=$2
  shift
done
started=
n=0
start_proxy() {
  cmd=$(sed -n 's/^ *"command": "\(.*\)",*$/\1/p' "$cfg")
  sock=$(sed -n 's/^ *"SKYELAB_MCP_SOCKET": "\(.*\)",*$/\1/p' "$cfg")
  token=$(sed -n 's/^ *"SKYELAB_MCP_TOKEN": "\(.*\)",*$/\1/p' "$cfg")
  fifo=$(mktemp -d)
  mkfifo "$fifo/in" "$fifo/out"
  set -- # the proxy's args, one per line in the pretty-printed config
  while IFS= read -r a; do [ -n "$a" ] && set -- "$@" "$a"; done <<ARGS
$(sed -n '/"args": \[/,/\]/p' "$cfg" | sed -n 's/^ *"\(.*\)",*$/\1/p')
ARGS
  env SKYELAB_MCP_SOCKET="$sock" SKYELAB_MCP_TOKEN="$token" "$cmd" "$@" <"$fifo/in" >"$fifo/out" &
  exec 3>"$fifo/in" 4<"$fifo/out"
  rpc '{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fake","version":"1"}}}' >/dev/null
  printf '%s\n' '{"jsonrpc":"2.0","method":"notifications/initialized"}' >&3
  started=1
}
# One request, its answer; the proxy's other stdout lines (a test harness's) are skipped.
rpc() {
  printf '%s\n' "$1" >&3
  while IFS= read -r l <&4; do
    case $l in '{'*) printf '%s\n' "$l"; return ;; esac
  done
}
done_turn() {
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"num_turns":1,"result":"%s","session_id":"fake-sess-1","total_cost_usd":0}\n' "$1"
}
while IFS= read -r line; do
  # The usage poll: signed out, as fake-claude.sh answers without a fake-usage.json. Unanswered, each poll held the
  # test's one background thread for usage_limits' 20 s deadline.
  case $line in *'"subtype":"get_usage"'*)
    printf '%s\n' '{"type":"control_response","response":{"subtype":"success","request_id":"skyelab-usage","response":{"rate_limits_available":false,"rate_limits":null}}}'
    continue ;;
  esac
  case $line in *'"type":"user"'*) ;; *) continue ;; esac
  # A JSON string value: ([^"\\]|\\.)* stops at its closing quote, whatever key comes next.
  case $line in *'"content":"hold"'*) continue ;; esac # stays mid-turn
  # A .fake-hold-turn file in the folder holds the answer until it is removed (at most 2 minutes).
  n=0; while [ -f .fake-hold-turn ] && [ $n -lt 1200 ]; do sleep 0.1; n=$((n + 1)); done
  case $line in *'"content":"permit"'*)
    printf '%s\n' '{"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"make deploy","description":"Deploy the site"},"tool_use_id":"toolu_p"}}'
    # Only the answer ends the wait (a mode change or a usage poll can come first).
    answered=
    while IFS= read -r reply; do
      case $reply in *'"request_id":"perm-1"'*) answered=1; break ;; esac
    done
    [ -n "$answered" ] || exit 0
    done_turn "deployed"
    continue ;;
  esac
  case $line in *'"content":"limit"'*)
    # Claude's order: the refused turn's result first, then the rejected limit.
    done_turn "limit"
    printf '{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","rateLimitType":"five_hour","resetsAt":%s}}\n' "$(( $(date +%s) + 8040 ))"
    continue ;;
  esac
  case $line in *'"content":"usage"'*)
    printf '%s\n' '{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"seven_day","utilization":0.62}}' \
      '{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","rateLimitType":"five_hour","utilization":0.91}}'
    done_turn "usage"
    continue ;;
  esac
  # Claude loading deferred tool schemas before it calls them (#145): a finished ToolSearch row.
  case $line in *'"content":"toolsearch"'*)
    printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_search","name":"ToolSearch","input":{"query":"select:mcp__skyelab__start_thread,mcp__skyelab__wait_thread,ExitPlanMode"}}]}}' \
      '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_search","content":"Loaded 3 tools","is_error":false}]}}'
    done_turn "toolsearch"
    continue ;;
  esac
  call=$(printf '%s' "$line" | sed -nE 's/.*"content":"mcp:([a-z_]+):(([^"\\]|\\.)*)".*/\1 \2/p')
  project=$(printf '%s' "$line" | sed -nE 's/.*"content":"delegate ([0-9]+)( hold| permit)?".*/\1/p')
  child=$(printf '%s' "$line" | sed -nE 's/.*"content":"delegate [0-9]+ (hold|permit)".*/\1/p')
  browse=$(printf '%s' "$line" | sed -nE 's/.*"content":"browse (http[^"\\ ]*)".*/\1/p')
  [ -n "$browse" ] && call="browser_open {\\\"url\\\":\\\"$browse\\\"}"
  case $line in *'"content":"title"'*) call='browser_eval {\"expression\":\"document.title\"}' ;; esac
  case $line in *'"content":"shot"'*) call='browser_screenshot {}' ;; esac
  # A visual reply: a five-bar chart in the theme's chart colors (single quotes only: the page sits in a JSON string).
  bar() { printf "<div style='flex:1;height:%s%%;background:var(--chart-%s);border-radius:var(--radius)'></div>" "$1" "$2"; }
  page="<div style='display:flex;gap:12px;align-items:flex-end;height:160px'>$(bar 40 1)$(bar 75 2)$(bar 55 3)$(bar 90 4)$(bar 30 5)</div><p style='color:var(--muted-foreground);margin:8px 0 0'>Weekly sales, by region</p>"
  case $line in *'"content":"chart"'*) call="html_render {\\\"html\\\":\\\"$page\\\",\\\"title\\\":\\\"Weekly sales\\\",\\\"height\\\":220}" ;; esac
  # The same chart asking for a script from a host off the allowlist (`.example` never resolves): the card's Allow.
  case $line in *'"content":"chart cdn"'*) call="html_render {\\\"html\\\":\\\"$page<script src='https://cdn.notallowed.example/chart.js'></script>\\\",\\\"title\\\":\\\"Weekly sales\\\",\\\"height\\\":220}" ;; esac
  case $line in *'"content":"peek"'*) call="html_preview {\\\"html\\\":\\\"$page\\\",\\\"appearance\\\":\\\"light\\\"}" ;; esac
  device=$(printf '%s' "$line" | sed -nE 's/.*"content":"device ([A-Za-z0-9._:-]+)".*/\1/p')
  [ -n "$device" ] && call="device_open {\\\"device_id\\\":\\\"$device\\\"}"
  tap=$(printf '%s' "$line" | sed -nE 's/.*"content":"tap ([A-Za-z0-9._:-]+)".*/\1/p')
  [ -n "$tap" ] && call="device_tap {\\\"device_id\\\":\\\"$tap\\\",\\\"x\\\":50,\\\"y\\\":100}"
  [ -n "$project" ] && call="start_thread {\\\"project_id\\\":$project,\\\"prompt\\\":\\\"${child:-Write the release notes}\\\"}"
  if [ -z "$call" ] || [ -z "$cfg" ]; then
    # As fake-claude.sh: an agent that edits a file each turn, here with the session kept alive between turns.
    [ -f .fake-agent-edits ] && printf 'turn\n' >> agent-edit.txt
    printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Done with the delegated task."}]}}'
    done_turn "done"
    continue
  fi
  [ -n "$started" ] || start_proxy
  n=$((n + 1))
  tool=${call%% *}
  json=$(printf '%s' "${call#* }" | sed 's/\\"/"/g')
  printf '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_mcp%s","name":"mcp__skyelab__%s","input":%s}]}}\n' "$n" "$tool" "$json"
  resp=$(rpc "{\"jsonrpc\":\"2.0\",\"id\":$n,\"method\":\"tools/call\",\"params\":{\"name\":\"$tool\",\"arguments\":$json}}")
  text=$(printf '%s' "$resp" | sed -nE 's/.*"text":"(([^"\\]|\\.)*)".*/\1/p')
  err=$(printf '%s' "$resp" | sed -nE 's/.*"isError":(true|false).*/\1/p')
  # An image block comes back the way real claude echoes it: text then the image as a base64 source.
  data=$(printf '%s' "$resp" | sed -nE 's/.*"data":"([A-Za-z0-9+/=]*)".*/\1/p')
  if [ -n "$data" ]; then
    printf '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_mcp%s","content":[{"type":"text","text":"%s"},{"type":"image","source":{"type":"base64","media_type":"image/png","data":"%s"}}],"is_error":%s}]}}\n' "$n" "$text" "$data" "${err:-true}"
  else
    printf '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_mcp%s","content":"%s","is_error":%s}]}}\n' "$n" "$text" "${err:-true}"
  fi
  done_turn "called $tool"
done
