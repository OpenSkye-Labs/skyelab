#!/bin/sh
# Replies the fake agent (fake-claude.sh) gives for one prompt, kept apart for its size: `links` (#32's file names)
# and `read` (Read calls by absolute path). Runs in the thread's folder.
case "$1" in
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
esac
