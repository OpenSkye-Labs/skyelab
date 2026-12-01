#!/usr/bin/env bash
# The gate's Windows step: runs scripts/check-windows.sh (x86_64 only) when this branch or the working tree changes a
# platform cfg or a module list, the edits that broke Windows CI after a green macOS gate (PR #162's unix-only test
# module). Skips with a note when the cross tools aren't installed; CI's Windows jobs still run.
# Usage: scripts/check-windows-if-needed.sh [--test]   (--test checks the line matcher only)
set -euo pipefail
cd "$(dirname "$0")/.."

# A changed line (diff +/-) that can change what Windows compiles: a platform cfg (in code or a Cargo.toml target
# table), a module declared or pointed at, or a call into a one-platform API.
pattern='^[+-]([[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?mod[[:space:]]+[A-Za-z0-9_]+;|.*cfg[!(]?.*(unix|windows|target_os|target_family)|.*#\[path *=|.*(std::os::(unix|windows)|libc::|nix::|windows_sys::|winapi::))'

if [[ "${1:-}" == "--test" ]]; then
  fail=0
  while IFS='|' read -r want line; do
    if printf '%s\n' "$line" | grep -Eq "$pattern"; then got=hit; else got=miss; fi
    [[ "$got" == "$want" ]] || { echo "matcher: expected $want for: $line" >&2; fail=1; }
  done <<'EOF'
hit|+#[cfg(unix)] // the fake agent is a shell script
hit|-#[cfg(unix)] // uses claude_folded_turns_test, unix-only
hit|+    #[cfg(target_os = "macos")]
hit|+        if cfg!(windows) {
hit|+#[path = "answered_row_fit_test.rs"]
hit|+mod answered_row_fit_test;
hit|+pub(super) mod composer_mentions;
hit|+use std::os::unix::fs::PermissionsExt as _;
hit|+    std::os::unix::fs::symlink(a, b).expect("link");
hit|+    let pid = unsafe { libc::getpid() };
hit|+[target.'cfg(unix)'.dependencies]
miss|+    let module = 1;
miss|+// a comment about windows
miss| #[cfg(unix)] unchanged context line
miss|+    model: "mod x;".into(),
EOF
  exit $fail
fi

base=$(git merge-base HEAD origin/main 2>/dev/null || true)
[[ -n "$base" ]] || { echo "windows: no origin/main to diff against; skipped"; exit 0; }
# Against the working tree, so committed, staged and unstaged edits all count; untracked files count as all added.
files=('*.rs' '*Cargo.toml' '.cargo/config.toml')
hits=$({
  git diff "$base" -- "${files[@]}"
  git ls-files --others --exclude-standard -z -- "${files[@]}" | xargs -0 -I{} sed 's/^/+/' {}
} | grep -E "$pattern" || true)
if [[ -z "$hits" ]]; then
  echo "windows: no cfg or module-list changes since origin/main; skipped"
  exit 0
fi
echo "windows: platform cfg or module-list changes:"
head -5 <<<"$hits"
if ! command -v cargo-xwin >/dev/null || [[ ! -x "$(brew --prefix llvm 2>/dev/null || true)/bin/llvm-rc" ]]; then
  echo "windows: SKIPPED, cargo-xwin or llvm missing (setup in CLAUDE.md, Platform setup). CI's Windows jobs will check it." >&2
  exit 0
fi
exec scripts/check-windows.sh x86_64-pc-windows-msvc
