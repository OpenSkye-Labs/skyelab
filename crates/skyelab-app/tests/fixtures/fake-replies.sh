#!/bin/sh
# Replies the fake agent (fake-claude.sh) gives for one prompt, kept apart for its size: `links` (#32's file names),
# `read` (Read calls by absolute path), `mermaid`, `table`, and
# `edit-run` (an allowed `permit edit` running). Runs in the thread's folder.
case "$1" in
  edit-run)
  # The call's row, then Claude Code's Edit result, whose patch places it at line 7 (three lines of context from 4).
  edit_input=$(printf '{"file_path":"%s/src/main.rs","old_string":"fn main() {\\n    println!(\\"hi\\");\\n}","new_string":"fn main() {\\n    println!(\\"hello\\");\\n    run();\\n}"}' "$PWD")
  printf '{"type":"assistant","message":{"id":"msg_e","role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_p","name":"Edit","input":%s}]},"session_id":"fake-sess-1"}\n' "$edit_input"
  printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_p","content":"The file %s/src/main.rs has been updated."}]},"tool_use_result":{"filePath":"%s/src/main.rs","oldString":"fn main() {\\n    println!(\\"hi\\");\\n}","newString":"fn main() {\\n    println!(\\"hello\\");\\n    run();\\n}","structuredPatch":[{"oldStart":4,"oldLines":6,"newStart":4,"newLines":7,"lines":[" use std::io;"," "," // entry"," fn main() {","-    println!(\\"hi\\");","+    println!(\\"hello\\");","+    run();"," }"]}],"userModified":false,"replaceAll":false},"session_id":"fake-sess-1"}\n' "$PWD" "$PWD"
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
  mermaid)
  # A reply with a mermaid diagram, a broken one and a plain code block (the card next to a normal one).
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Here is the flow:\\n\\n```mermaid\\nflowchart LR\\n    A[User prompt] --> B{Bound account?}\\n    B -- yes --> C[Start agent]\\n    B -- no --> D[Ask the user]\\n    C --> E[(Thread store)]\\n```\\n\\nAnd one that does not parse:\\n\\n```mermaid\\nnot a diagram ->->\\n```\\n\\nA plain block:\\n\\n```rust\\nfn main() {}\\n```"}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
  table)
  # A reply with a markdown table (the copy menu under it).
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Here are the accounts:\\n\\n| Account | Provider | Threads |\\n|---|---|---:|\\n| work | Claude | 12 |\\n| personal | Codex | 3 |\\n\\nThat is all."}]},"parent_tool_use_id":null}\n'
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"total_cost_usd":0,"result":"done"}\n'
    ;;
esac
