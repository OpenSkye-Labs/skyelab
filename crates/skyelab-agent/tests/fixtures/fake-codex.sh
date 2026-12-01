#!/bin/sh
# `--version` prints a fixed version (the Welcome page's agent list).
[ "$1" = --version ] && { echo 'codex-cli 0.99.0'; exit 0; }
# Stand-in for `codex app-server` (tests and SKYELAB_CODEX_BIN). Speaks just enough of the app-server
# protocol: answers account/rateLimits/read from CODEX_HOME's fake-usage.json (else signed out), initialize, thread/start and thread/resume, replays codex-turn.jsonl for each
# turn/start, and ends a turn as interrupted on turn/interrupt. Every line it reads comes back as a
# `fake/request` notification, and thread/start/resume also report the env and args as `fake/env`.
# A folder with a .fake-codex-refuse-open file gets its thread/start refused after a 1 s pause.
# A folder with a .fake-session-gone file has no rollouts: thread/resume is refused as real codex refuses it.
# A prompt containing "hang" starts a turn that only an interrupt ends ("hang longcmd" also starts `sleep 40` as a
# running command item in its own session, pid in .fake-cmd-pid, which the interrupt leaves running as real codex can; a .fake-helper
# file makes thread/start first start a `sleep 60` helper, pid in .fake-helper-pid, like an MCP server); "approve" first asks for an approval;
# "approve2" asks for `cargo test --lib` and then `cargo test --doc` (in the folder), reading an answer after each;
# one starting "usage" first reports rate limits (5h at 47%, weekly at 83%); one starting "hook" first starts a
# sessionStart hook ("Reporting status to Orca") and holds it until the folder has a .fake-hook-done file.
# With a fake-mcp-status file in CODEX_HOME, thread/start/resume first reports its lines as MCP startup statuses
# (`name status [error...]`, like `docs failed no such command`).
# One starting "proposeplan" first ends on a proposed plan (a `plan` item), as Codex's Plan does.
# hooks/list lists the PreToolUse hook passed with `-c hooks=...` (key and command as codex 0.172 lists them), hashed
# as sha256(a random per-run salt + that argument), so a client must read the hash from here; thread/start/resume is
# refused unless its config's "hooks.state" trusts exactly that key and hash. In the folder, .fake-hooks-none lists no
# hooks, .fake-hooks-account-only lists only an account hook, .fake-hooks-disabled lists SkyeLab's as disabled.
# A prompt starting "hidden bash|patch|mcp|name|clean" makes one tool call and runs the hook command on it with a
# codex-shaped hook input (permission_mode "bypassPermissions" while the approval policy is "never", else "default"): bash a command with U+202E, patch an apply_patch with
# U+2066, mcp an MCP call with U+200B in its input, name an MCP call whose tool name holds U+202E, clean a plain
# command. A deny reports a blocked hook and `fake/hook {"blocked":true}`; else `fake/hook {"blocked":false}`, and bash
# also reports its command item. In CODEX_HOME, fake-hook-exe replaces the
# hook's executable (tests run the real `skyelab`), fake-hook-cmd replaces its whole command line, and
# fake-hook-deadline-ms runs it with SKYELAB_HOOK_DEADLINE_MS set to that.
# model/list lists one model (gpt-fake, low/medium/high); turn/steer is accepted.
# `login status` says "Logged in using ChatGPT" (exit 0) while CODEX_HOME has a fake-login file, else "Not logged in"
# (exit 1), on stderr like codex; `login` writes that file. `mcp login -- <name>` writes the name and its folder to
# CODEX_HOME/fake-mcp-login and exits 0.
[ "$1 $2 $3" = "mcp login --" ] && { echo "fake codex mcp login $4"; printf '%s\n%s\n' "$4" "$(pwd -P)" > "$CODEX_HOME/fake-mcp-login"; exit 0; }
if [ "$1 $2" = "login status" ]; then
  if [ -f "$CODEX_HOME/fake-login" ]; then echo "Logged in using ChatGPT" >&2; exit 0; fi
  echo "Not logged in" >&2
  exit 1
fi
if [ "$1" = login ] && [ $# -eq 1 ]; then
  mkdir -p "$CODEX_HOME" && touch "$CODEX_HOME/fake-login"
  echo "fake codex login for $CODEX_HOME"
  exit 0
fi
here=$(dirname "$0")
# `codex exec` (a one-shot call): logs CODEX_HOME, its args and stdin to .fake-title-call, answers in the
# --output-last-message file (a commit message or PR for those prompts, else a title).
if [ "$1" = exec ]; then
  input=$(cat)
  out=
  prev=
  for a in "$@"; do
    [ "$prev" = --output-last-message ] && out=$a
    prev=$a
  done
  {
    printf 'codex_home=%s\n' "${CODEX_HOME-<unset>}"
    for a in "$@"; do printf 'arg=[%s]\n' "$a"; done
    printf '%s\n---\n' "$input"
  } >> .fake-title-call
  case "$input" in
    "Write a git commit message"*) printf 'fix(codex): commit from codex\n' > "$out" ;;
    "Write a pull request title"*) printf 'fix(codex): pull request\n\nCodex PR body.\n' > "$out" ;;
    *) printf 'Codex fake title\n' > "$out" ;;
  esac
  exit 0
fi
v() { eval "printf '%s' \"\${$1-<unset>}\""; }
hookarg=
for a in "$@"; do case "$a" in hooks=*) hookarg=$a ;; esac; done
salt="$$-$(date +%s)"
hookkey='/<session-flags>/config.toml:pre_tool_use:0:0'
hookhash="sha256:$(printf '%s%s' "$salt" "$hookarg" | shasum -a 256 | cut -c1-64)"
# The hook's command as a JSON string (quotes included), and as a shell line.
hookcmd=$(printf '%s' "$hookarg" | sed -n 's/.*command=\(".*"\),timeout=.*/\1/p')
hooksh=$(printf '%s' "$hookcmd" | sed 's/^"//; s/"$//; s/\\"/"/g; s/\\\\/\\/g')
# run_hook <tool name> <tool input json>: runs the hook as codex would and reports what it answered.
run_hook() {
  input=$(printf '{"session_id":"thr_fake","turn_id":"turn_fake","cwd":"%s","permission_mode":"%s","tool_name":"%s","tool_input":%s,"tool_use_id":"call_h"}' "$(pwd -P)" "${pmode:-default}" "$1" "$2")
  cmd=$hooksh
  [ -f "$CODEX_HOME/fake-hook-exe" ] && cmd="'$(cat "$CODEX_HOME/fake-hook-exe")' ${hooksh#\'*\' }"
  [ -f "$CODEX_HOME/fake-hook-cmd" ] && cmd=$(cat "$CODEX_HOME/fake-hook-cmd")
  [ -f "$CODEX_HOME/fake-hook-deadline-ms" ] && cmd="SKYELAB_HOOK_DEADLINE_MS=$(cat "$CODEX_HOME/fake-hook-deadline-ms") $cmd"
  out=$(printf '%s' "$input" | /bin/sh -c "$cmd" 2>/dev/null)
  case "$out" in
    *'"permissionDecision":"deny"'*)
      printf '{"method":"hook/completed","params":{"threadId":"thr_fake","turnId":"turn_fake","run":{"id":"pre-tool-use:0:%s:call_h","eventName":"preToolUse","handlerType":"command","executionMode":"sync","scope":"turn","source":"sessionFlags","status":"blocked","statusMessage":null,"completedAt":1}}}\n' "$hookkey"
      printf '{"method":"fake/hook","params":{"tool":"%s","blocked":true}}\n' "$1"
      return 1 ;;
  esac
  printf '{"method":"fake/hook","params":{"tool":"%s","blocked":false}}\n' "$1"
}
while IFS= read -r line; do
  printf '{"method":"fake/request","params":%s}\n' "$line"
  id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9]*\),.*/\1/p')
  case "$line" in
    *'"approvalPolicy":"never"'*) pmode=bypassPermissions ;;
    *'"approvalPolicy":"'*) pmode=default ;;
  esac
  case "$line" in
    *'"method":"initialize"'*) printf '{"id":%s,"result":{"userAgent":"fake-codex/0"}}\n' "$id" ;;
    *'"method":"account/rateLimits/read"'*)
      # The usage poll: CODEX_HOME's fake-usage.json is the result, else Codex's signed-out refusal.
      if [ -f "$CODEX_HOME/fake-usage.json" ]; then
        printf '{"id":%s,"result":%s}\n' "$id" "$(tr -d '\n' < "$CODEX_HOME/fake-usage.json")"
      else
        printf '{"id":%s,"error":{"code":-32600,"message":"codex account authentication required to read rate limits"}}\n' "$id"
      fi ;;
    *'"method":"model/list"'*)
      printf '{"id":%s,"result":{"data":[{"model":"gpt-fake","displayName":"GPT Fake","isDefault":true,"defaultReasoningEffort":"medium","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"medium"},{"reasoningEffort":"high"}]}],"nextCursor":null}}\n' "$id" ;;
    *'"method":"hooks/list"'*)
      ours=$(printf '{"key":"%s","eventName":"preToolUse","handlerType":"command","command":%s,"async":false,"matcher":"*","timeoutSec":3600,"source":"sessionFlags","enabled":%s,"isManaged":false,"currentHash":"%s","trustStatus":"untrusted"}' \
        "$hookkey" "${hookcmd:-null}" "$([ -f .fake-hooks-disabled ] && echo false || echo true)" "$hookhash")
      account='{"key":"/home/.codex/hooks.json:pre_tool_use:0:0","eventName":"preToolUse","handlerType":"command","command":"/bin/true","matcher":"*","source":"user","enabled":true,"currentHash":"sha256:0","trustStatus":"trusted"}'
      if [ -f .fake-hooks-none ] || [ -z "$hookarg" ]; then list=
      elif [ -f .fake-hooks-account-only ]; then list=$account
      else list="$account,$ours"
      fi
      printf '{"id":%s,"result":{"data":[{"cwd":"%s","hooks":[%s],"warnings":[],"errors":[]}]}}\n' "$id" "$(pwd -P)" "$list" ;;
    *'"method":"turn/steer"'*) printf '{"id":%s,"result":{"turnId":"turn_hang"}}\n' "$id" ;;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      if [ -f .fake-codex-refuse-open ]; then
        sleep 1
        printf '{"id":%s,"error":{"code":-32600,"message":"no rollout found for thread"}}\n' "$id"
        continue
      fi
      thread=$(printf '%s' "$line" | sed -n 's/.*"threadId":"\([^"]*\)".*/\1/p')
      if [ -f .fake-session-gone ] && [ -n "$thread" ]; then
        printf '{"id":%s,"error":{"code":-32600,"message":"no rollout found for thread id %s"}}\n' "$id" "$thread"
        continue
      fi
      if [ -n "$hookarg" ]; then
        case "$line" in
          *"\"hooks.state\":{\"$hookkey\":{\"trusted_hash\":\"$hookhash\"}}"*) ;;
          *) printf '{"id":%s,"error":{"code":-32600,"message":"fake codex: the hook is not trusted"}}\n' "$id"; continue ;;
        esac
      fi
      [ -n "$thread" ] || thread=thr_fake
      if [ -f .fake-helper ]; then sleep 60 >/dev/null 2>&1 & echo $! > .fake-helper-pid; fi
      if [ -f "$CODEX_HOME/fake-mcp-status" ]; then
        while read -r name status error; do
          printf '{"method":"mcpServer/startupStatus/updated","params":{"name":"%s","status":"%s","error":%s}}\n' \
            "$name" "$status" "$([ -n "$error" ] && printf '"%s"' "$error" || printf null)"
        done < "$CODEX_HOME/fake-mcp-status"
      fi
      printf '{"method":"fake/env","params":{"codex_home":"%s","claude_config_dir":"%s","openai_api_key":"%s","openai_base_url":"%s","openai_org_id":"%s","codex_api_key":"%s","codex_access_token":"%s","cwd":"%s","args":"%s"}}\n' \
        "$(v CODEX_HOME)" "$(v CLAUDE_CONFIG_DIR)" "$(v OPENAI_API_KEY)" "$(v OPENAI_BASE_URL)" "$(v OPENAI_ORG_ID)" \
        "$(v CODEX_API_KEY)" "$(v CODEX_ACCESS_TOKEN)" "$(pwd -P)" "$(printf '%s' "$*" | sed 's/\\/\\\\/g; s/"/\\"/g')"
      printf '{"id":%s,"result":{"thread":{"id":"%s"},"model":"gpt-fake","cwd":"%s"}}\n' "$id" "$thread" "$(pwd -P)" ;;
    *'"method":"turn/start"'*)
      case "$line" in
        *hang*)
          printf '{"id":%s,"result":{"turn":{"id":"turn_hang","status":"inProgress","items":[]}}}\n' "$id"
          printf '{"method":"turn/started","params":{"threadId":"thr_fake","turn":{"id":"turn_hang","status":"inProgress","items":[]}}}\n'
          case "$line" in *longcmd*)
            sleep 2.5 # over a second after anything started with the thread (start times can read 1 s early)
            printf '{"method":"item/started","params":{"threadId":"thr_fake","turnId":"turn_hang","item":{"type":"commandExecution","id":"item_cmd","command":"sleep 40","cwd":"%s","status":"inProgress"}}}\n' "$(pwd -P)"
            # in a session of its own, as codex runs its commands: the agent's process group doesn't hold it
            perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV' sleep 40 >/dev/null 2>&1 &
            echo $! > .fake-cmd-pid ;;
          esac ;;
        *)
          printf '{"id":%s,"result":{"turn":{"id":"turn_fake","status":"inProgress","items":[]}}}\n' "$id"
          case "$line" in
            *approve2*)
              for n in 1 2; do
                cmd=$([ $n = 1 ] && echo 'cargo test --lib' || echo 'cargo test --doc')
                printf '{"id":%s,"method":"item/commandExecution/requestApproval","params":{"threadId":"thr_fake","turnId":"turn_fake","itemId":"item_%s","command":"%s","cwd":"%s"}}\n' "$((98 + n))" "$n" "$cmd" "$(pwd -P)"
                IFS= read -r reply
                printf '{"method":"fake/request","params":%s}\n' "$reply"
              done ;;
            *approve*)
              printf '{"id":99,"method":"item/commandExecution/requestApproval","params":{"threadId":"thr_fake","turnId":"turn_fake","itemId":"item_9","command":"make deploy"}}\n'
              IFS= read -r reply
              printf '{"method":"fake/request","params":%s}\n' "$reply" ;;
            *'"text":"hook'*)
              printf '{"method":"hook/started","params":{"threadId":"thr_fake","turnId":"turn_fake","run":{"id":"session-start:0:fake-hooks.json","eventName":"sessionStart","handlerType":"command","executionMode":"sync","scope":"thread","source":"user","status":"running","statusMessage":"Reporting status to Orca","completedAt":null}}}\n'
              n=0
              while [ ! -f .fake-hook-done ] && [ $n -lt 1200 ]; do sleep 0.1; n=$((n + 1)); done
              printf '{"method":"hook/completed","params":{"threadId":"thr_fake","turnId":"turn_fake","run":{"id":"session-start:0:fake-hooks.json","eventName":"sessionStart","handlerType":"command","executionMode":"sync","scope":"thread","source":"user","status":"completed","statusMessage":"Reporting status to Orca","completedAt":1}}}\n' ;;
            *'"text":"hidden bash'*)
              run_hook Bash '{"command":"echo hi \u202e > ran.txt"}' && printf '{"method":"item/completed","params":{"threadId":"thr_fake","turnId":"turn_fake","item":{"type":"commandExecution","id":"item_h","command":"echo hi \\u202e > ran.txt","cwd":"%s","status":"completed","exitCode":0,"aggregatedOutput":""}}}\n' "$(pwd -P)" ;;
            *'"text":"hidden clean'*)
              run_hook Bash '{"command":"echo hi"}' ;;
            *'"text":"hidden patch'*)
              run_hook apply_patch '{"command":"*** Begin Patch\n*** Add File: p.txt\n+x \u2066 y\n*** End Patch\n"}' ;;
            *'"text":"hidden mcp'*)
              run_hook mcp__docs__say '{"text":"hi \u200b"}' ;;
            *'"text":"hidden name'*)
              run_hook 'mcp__docs__sa\u202ey' '{"text":"plain"}' ;;
            *'"text":"proposeplan'*)
              printf '{"method":"item/completed","params":{"threadId":"thr_fake","turnId":"turn_fake","item":{"type":"plan","id":"item_plan","text":"1. Add subtract\\n2. Test it"}}}\n' ;;
            *'"text":"usage'*)
              now=$(date +%s)
              printf '{"method":"account/rateLimits/updated","params":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":47,"windowDurationMins":300,"resetsAt":%s},"secondary":{"usedPercent":83,"windowDurationMins":10080,"resetsAt":%s},"rateLimitReachedType":null}}}\n' "$((now + 7200))" "$((now + 300000))" ;;
          esac
          cat "$here/codex-turn.jsonl" ;;
      esac ;;
    *'"method":"turn/interrupt"'*)
      printf '{"id":%s,"result":{}}\n' "$id"
      printf '{"method":"turn/completed","params":{"threadId":"thr_fake","turn":{"id":"turn_hang","items":[],"status":"interrupted","error":null}}}\n' ;;
  esac
done
