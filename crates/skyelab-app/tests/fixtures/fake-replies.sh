#!/bin/sh
# Replies the fake agent (fake-claude.sh) gives for one prompt, kept apart for its size: `links` (#32's file names),
# `read` (Read calls by absolute path), `mermaid`, `table`, `testtable` (#199's 3-column test table), `filetable` (#187's file:line table, then 30 lines),
# `edit-run` (an allowed `permit edit` running), `heredoc` (a multi-line Bash ask), `long-heredoc` (a heredoc past its card's 20 lines), `shell-lines` (a Bash call whose command spans three lines, run), `json` (an MCP tool ask whose 60-field
# input is drawn as JSON), `queue` (an Edit and a Bash
# call in one step, the Edit asking first), `two` (two Bash calls in one message, asking one at a time as Claude Code does: the second ask only after the first is answered and run), `two-upfront` (both asks at once, an order Claude Code doesn't send), `write` (Write and Bash calls that really edit) `plan-tool` (a plan asked with its call streamed first, as #103 saw), `suggest` (a turn, then a next-prompt guess), `turn-long` (a turn Claude timed at 193.8 s, #288) and `big-multi` (`permit big multi`). Runs in the thread's
# folder.
case "$1" in
  suggest)
    # A turn, then (only when launched with --prompt-suggestions, as Claude Code does; $2 is the fake's args) its
    # next-prompt guess.
    printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Suggested."}]},"session_id":"fake-sess-1"}\n'
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"Suggested.","session_id":"fake-sess-1"}\n'
    case " $2 " in
      *" --prompt-suggestions true "*) printf '{"type":"prompt_suggestion","suggestion":"run the tests next","session_id":"fake-sess-1"}\n' ;;
    esac ;;
  big-multi)
      # 26 diff rows (one line for one, then twelve for twelve): past the card's 20, so it offers View all.
      old=$(awk 'BEGIN { for (i = 1; i <= 12; i++) printf "let old_%d = %d;\\n", i, i }')
      new=$(awk 'BEGIN { for (i = 1; i <= 12; i++) printf "let new_%d = %d;\\n", i, i }')
      printf '{"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"MultiEdit","input":{"file_path":"%s/src/lib.rs","edits":[{"old_string":"pub fn a() {}","new_string":"pub fn a() -> u8 { 1 }"},{"old_string":"%s","new_string":"%s"}]},"tool_use_id":"toolu_p"}}\n' "$PWD" "$old" "$new"
      IFS= read -r reply
      printf '{"type":"fake_answer","reply":%s}\n' "$reply"
      printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n' ;;
  turn-long)
    printf '{"type":"assistant","message":{"id":"msg_long","role":"assistant","model":"claude-opus-5-5","content":[{"type":"text","text":"Long turn done."}]},"session_id":"fake-sess-1"}\n'
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":193800,"num_turns":1,"result":"Long turn done.","session_id":"fake-sess-1","total_cost_usd":0}\n' ;;
  shell-lines)
    printf '{"type":"assistant","message":{"id":"msg_sl","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_sl","name":"Bash","input":{"command":"node -e %s\\nconsole.log(1)\\nconsole.log(2)%s"}}]},"session_id":"fake-sess-1"}\n' "'" "'"
    printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_sl","content":"1\\n2","is_error":false}]},"session_id":"fake-sess-1"}\n'
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":50,"result":"Ran it.","session_id":"fake-sess-1","total_cost_usd":0}\n'
    ;;
  write)
  # "write <items>" ($2 is the prompt's stream-json line): each item in order. `wait:<flag>` waits while the folder
  # has `.fake-<flag>`, `!<path>` creates <path> through a Bash call, any other item is a path (relative to the
  # folder) that a Write call appends a line to. Then the turn ends.
  items=$(printf '%s' "$2" | sed -nE 's/.*"content":"write ([^"\\]*)".*/\1/p')
    k=0
    for item in $items; do
      k=$((k + 1))
      case "$item" in
        wait:*)
          n=0
          while [ -f ".fake-${item#wait:}" ] && [ $n -lt 1200 ]; do sleep 0.1; n=$((n + 1)); done ;;
        '!'*)
          path="${item#!}"
          printf '{"type":"assistant","message":{"id":"msg_w%s","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_w%s","name":"Bash","input":{"command":"touch %s"}}]},"session_id":"fake-sess-1"}\n' "$k" "$k" "$path"
          mkdir -p "$(dirname "$path")" && printf 'made by a command\n' > "$path"
          printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_w%s","content":""}]},"session_id":"fake-sess-1"}\n' "$k" ;;
        *)
          printf '{"type":"assistant","message":{"id":"msg_w%s","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_w%s","name":"Write","input":{"file_path":"%s/%s","content":"x"}}]},"session_id":"fake-sess-1"}\n' "$k" "$k" "$PWD" "$item"
          mkdir -p "$(dirname "$item")" && printf 'written by %s\n' "$$" >> "$item"
          printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_w%s","content":"written"}]},"session_id":"fake-sess-1"}\n' "$k" ;;
      esac
    done
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  plan-tool)
    # The ExitPlanMode call streams first, then the ask, with a 30-line plan; an interrupt ends the call with an
    # error result, then the aborted turn. #103 saw both from real Claude Code: the raw call row above the card, and
    # that row turning red "error" once the turn was stopped.
    plan=$(awk 'BEGIN { printf "# Plan: parser\\n\\n## Context\\n\\n"; for (i = 1; i <= 26; i++) printf "%d. Step %d of the plan\\n", i, i }')
    printf '{"type":"assistant","message":{"id":"msg_x","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_x","name":"ExitPlanMode","input":{"plan":"%s"}}]},"session_id":"fake-sess-1"}\n' "$plan"
    printf '{"type":"control_request","request_id":"p-1","request":{"subtype":"can_use_tool","tool_name":"ExitPlanMode","input":{"plan":"%s"},"tool_use_id":"toolu_x"}}\n' "$plan"
    IFS= read -r reply
    printf '{"type":"fake_answer","reply":%s}\n' "$reply"
    case "$reply" in
      *'"subtype":"interrupt"'*)
        printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_x","is_error":true,"content":"The user doesn'"'"'t want to proceed with this tool use."}]},"session_id":"fake-sess-1"}\n'
        printf '{"type":"result","subtype":"error_during_execution","is_error":true,"duration_ms":4200,"terminal_reason":"aborted_streaming","errors":["Error: Request was aborted."],"total_cost_usd":0,"usage":{"input_tokens":0,"output_tokens":0}}\n' ;;
      *'"behavior":"allow"'*)
        printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_x","content":"User has approved your plan."}]},"session_id":"fake-sess-1"}\n'
        printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n' ;;
      *)
        printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_x","is_error":true,"content":"The user wants to keep planning."}]},"session_id":"fake-sess-1"}\n'
        printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n' ;;
    esac
    ;;
  long-heredoc)
    body=$(awk 'BEGIN { for (i = 1; i <= 38; i++) printf "line %d of the notes\\n", i }')
    printf '{"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"cat > notes.md <<\047END\047\\n%slast line of the notes\\nEND","description":"Write the notes file"},"tool_use_id":"toolu_h"}}\n' "$body"
    IFS= read -r reply
    printf '{"type":"fake_answer","reply":%s}\n' "$reply"
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  json)
    fields=$(awk 'BEGIN { for (i = 0; i < 59; i++) printf "\"field_%02d\":\"value %d of the store request, long enough that the whole input passes 4,000 characters\",", i, i }')
    printf '{"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"mcp__demo__store","input":{%s"zz_last":"the end of the input"},"tool_use_id":"toolu_j"}}\n' "$fields"
    IFS= read -r reply
    printf '{"type":"fake_answer","reply":%s}\n' "$reply"
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  heredoc)
  printf '{"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"cat > notes.md <<\047END\047\\n# Notes\\n\\tindented line\\nEND","description":"Write the notes file"},"tool_use_id":"toolu_h"}}\n'
  IFS= read -r reply
  printf '{"type":"fake_answer","reply":%s}\n' "$reply"
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  queue)
  n=$$ # ids of their own each run, as Claude's are
  edit=$(printf '{"file_path":"%s/src/main.rs","old_string":"fn main() {\\n    println!(\\"hi\\");\\n}","new_string":"fn main() {\\n    println!(\\"hello\\");\\n}"}' "$PWD")
  printf '{"type":"assistant","message":{"id":"msg_q","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_q1_%s","name":"Edit","input":%s},{"type":"tool_use","id":"toolu_q2_%s","name":"Bash","input":{"command":"npm test","description":"Run the tests"}}]},"session_id":"fake-sess-1"}\n' "$n" "$edit" "$n"
  printf '{"type":"control_request","request_id":"perm-q%s","request":{"subtype":"can_use_tool","tool_name":"Edit","input":%s,"tool_use_id":"toolu_q1_%s"}}\n' "$n" "$edit" "$n"
  IFS= read -r reply
  printf '{"type":"fake_answer","reply":%s}\n' "$reply"
  # A Deny ends the turn with the Edit refused and the Bash call never run.
  case "$reply" in *'"behavior":"allow"'*) ;; *)
    printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_q1_%s","content":"The user denied this.","is_error":true}]},"session_id":"fake-sess-1"}\n' "$n"
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"denied"}\n'
    exit 0 ;;
  esac
  sleep 3 # the Bash call reads running now, before its result
  for id in "toolu_q1_$n" "toolu_q2_$n"; do
    printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"%s","content":"ok"}]},"session_id":"fake-sess-1"}\n' "$id"
  done
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  two)
  printf '{"type":"assistant","message":{"id":"msg_t","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_t1","name":"Bash","input":{"command":"make step1","description":"Step 1"}},{"type":"tool_use","id":"toolu_t2","name":"Bash","input":{"command":"make step2","description":"Step 2"}}]},"session_id":"fake-sess-1"}\n'
  for k in 1 2; do
    printf '{"type":"control_request","request_id":"perm-t%s","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"make step%s","description":"Step %s"},"tool_use_id":"toolu_t%s"}}\n' "$k" "$k" "$k" "$k"
    IFS= read -r reply
    printf '{"type":"fake_answer","reply":%s}\n' "$reply"
    sleep 0.3 # the call runs before its result and the next ask
    printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_t%s","content":"ok"}]},"session_id":"fake-sess-1"}\n' "$k"
  done
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  two-upfront)
  for k in 1 2; do
    printf '{"type":"control_request","request_id":"perm-t%s","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"make step%s","description":"Step %s"},"tool_use_id":"toolu_t%s"}}\n' "$k" "$k" "$k" "$k"
  done
  for k in 1 2; do
    IFS= read -r reply
    printf '{"type":"fake_answer","reply":%s}\n' "$reply"
  done
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  edit-run)
  # "permit long edit": the result's patch also adds a line too long for the card (its cut fade).
  nl=7; long=; more=; case "$2" in *'permit long edit'*) nl=8; long=',"+    // a long line that the card cuts at its edge, a long line that the card cuts at its edge, a long line that the card cuts at its edge, END"'; more='\\n    // a long line that the card cuts at its edge, a long line that the card cuts at its edge, a long line that the card cuts at its edge, END' ;; esac
  # The call's row, then Claude Code's Edit result, whose patch places it at line 7 (three lines of context from 4).
  edit_input=$(printf '{"file_path":"%s/src/main.rs","old_string":"fn main() {\\n    println!(\\"hi\\");\\n}","new_string":"fn main() {\\n    println!(\\"hello\\");\\n    run();'"$more"'\\n}"}' "$PWD")
  printf '{"type":"assistant","message":{"id":"msg_e","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_p","name":"Edit","input":%s}]},"session_id":"fake-sess-1"}\n' "$edit_input"
  printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_p","content":"The file %s/src/main.rs has been updated."}]},"tool_use_result":{"filePath":"%s/src/main.rs","oldString":"fn main() {\\n    println!(\\"hi\\");\\n}","newString":"fn main() {\\n    println!(\\"hello\\");\\n    run();'"$more"'\\n}","structuredPatch":[{"oldStart":4,"oldLines":6,"newStart":4,"newLines":'"$nl"',"lines":[" use std::io;"," "," // entry"," fn main() {","-    println!(\\"hi\\");","+    println!(\\"hello\\");","+    run();"'"$long"'," }"]}],"userModified":false,"replaceAll":false},"session_id":"fake-sess-1"}\n' "$PWD" "$PWD"
    ;;
  deeplink)
  # A file:line link deep in a file, as #251's dogfood clicked `dashboard/core.js:24` (the file is the check's own).
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"The bug is at `dashboard/core.js:60`."}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  links)
  # A reply naming files the way issue #32 saw them: in bold, plain, a type name, a folder, a missing file, a
  # bare name that lives in a subfolder, and a path with a line.
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"**Add a test for `scripts/x.ts`**\\n\\nThen open `y.ts`, check `NodeJS.ProcessEnv`, the `scripts/` folder, `ci.yml` and `scripts/x.test.ts`.\\n\\nSee scripts/x.ts:1 and [the notes](notes.md)."}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n' 
    ;;
  read)
  # Two Read calls by absolute path, as Claude Code sends them (the rows show them relative to the folder).
  for f in src/main.rs scripts/x.ts; do
    printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_%s","name":"Read","input":{"file_path":"%s/%s"}}]},"parent_tool_use_id":null}\n' "$(echo "$f" | tr '/.' '__')" "$PWD" "$f"
    printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_%s","content":"1\\tline","is_error":false}]},"parent_tool_use_id":null}\n' "$(echo "$f" | tr '/.' '__')"
  done
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Read both files."}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n' 
    ;;
  look)
  # Reads the folder's shot.png as Claude Code does (#335's viewed images strip), then answers.
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_look","name":"Read","input":{"file_path":"%s/shot.png"}}]},"parent_tool_use_id":null}\n' "$PWD"
  printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_look","content":"[image]","is_error":false}]},"parent_tool_use_id":null}\n'
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"It is a red square."}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  mermaid)
  # A reply with a mermaid diagram, a broken one and a plain code block (the card next to a normal one).
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Here is the flow:\\n\\n```mermaid\\nflowchart LR\\n    A[User prompt] --> B{Bound account?}\\n    B -- yes --> C[Start agent]\\n    B -- no --> D[Ask the user]\\n    C --> E[(Thread store)]\\n```\\n\\nAnd one that does not parse:\\n\\n```mermaid\\nnot a diagram ->->\\n```\\n\\nA plain block:\\n\\n```rust\\nfn main() {}\\n```"}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  codeheader)
  # #333: a fence with a file name and a line too long for the lane (the header's label and Wrap lines).
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"The entry point:\\n\\n```rust src/main.rs\\nfn main() { println!(\\"a line far wider than the reply lane it sits in, so with Wrap lines on it wraps and with it off it scrolls sideways\\"); }\\n```\\n\\nAnd a block with no language:\\n\\n```\\nplain text\\n```"}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  filetable)
  # #187's reply: a table of file:line links, lines and code (four process.argv reads), then 30 more lines so the
  # timeline scrolls (the Scroll to end pill); the turn line reads "Worked for 6s · 65.3k in · 486 out · $0.0421".
  rows='| File | Line | Code |\n|---|---|---|\n| `scripts/check-intents.ts:13` | 13 | `if (process.argv[2] === '"'"'--hash'"'"')` |\n| `scripts/sites-matrix.ts:4` | 4 | `const all = process.argv.slice(2)` |\n| `scripts/build-docs.ts:21` | 21 | `const out = process.argv[3] ?? '"'"'dist'"'"'` |\n| `scripts/release-notes.ts:8` | 8 | `const tag = process.argv.at(-1)` |'
  more=$(seq 1 30 | awk '{printf "%d. Line %d of the notes that follow the table, long enough to wrap in a narrow lane.\\n", $1, $1}')
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Four reads of process.argv:\\n\\n%s\\n\\n%s"}]},"parent_tool_use_id":null}\n' "$rows" "$more"
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5900,"total_cost_usd":0.0421,"result":"done","usage":{"input_tokens":65300,"output_tokens":486}}\n'
    ;;
  testtable)
  # #199's reply: a file:line link, a test name and an inline-code assertion per row, too wide for a side chat.
  rows='| File | Test name | Key assertion |\n|---|---|---|\n| [src/workspace/session_restore.ts:142](src/workspace/session_restore.ts:142) | restores the last open thread after a relaunch | `expect(restored.threadId).toBe(saved.threadId)` |\n| [src/workspace/composer_footer.ts:88](src/workspace/composer_footer.ts:88) | keeps the account chip whole at 900 pt | `expect(chip.width).toBeGreaterThan(60)` |'
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"The tests:\\n\\n%s"}]},"parent_tool_use_id":null}\n' "$rows"
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  table)
  # A reply with a markdown table (the copy menu under it).
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Here are the accounts:\\n\\n| Account | Provider | Threads |\\n|---|---|---:|\\n| work | Claude | 12 |\\n| personal | Codex | 3 |\\n\\nThat is all."}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
esac
