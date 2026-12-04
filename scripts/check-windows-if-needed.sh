#!/usr/bin/env bash
# The gate's Windows step: runs scripts/check-windows.sh (x86_64 only, ~80 s warm) when this branch or the working
# tree changes any Rust source or Cargo file since origin/main. It used to fire only on changed cfg / mod lines, and
# that missed #272, #276 and #277: an ungated test helper whose callers are #[cfg(unix)] in another file is dead code
# on Windows (clippy -D warnings), and no changed line says so (399fb4177 had none). Skips with a note when the cross
# tools aren't installed; CI's Windows jobs still run.
# Usage: scripts/check-windows-if-needed.sh [--test]   (--test checks the path matcher only)
set -euo pipefail
cd "$(dirname "$0")/.."

# Paths whose change can change what Windows compiles.
wants_windows() { grep -E '(\.rs|(^|/)Cargo\.(toml|lock)|^\.cargo/config\.toml)$' || true; }

if [[ "${1:-}" == "--test" ]]; then
  fail=0
  while IFS='|' read -r want path; do
    if [[ -n "$(printf '%s\n' "$path" | wants_windows)" ]]; then got=hit; else got=miss; fi
    [[ "$got" == "$want" ]] || { echo "matcher: expected $want for: $path" >&2; fail=1; }
  done <<'EOF'
hit|crates/skyelab-app/src/workspace/remote_testing.rs
hit|crates/skyelab-app/src/remote/tests/turn_options.rs
hit|crates/skyelab-terminal/src/pty.rs
hit|crates/skyelab-core/Cargo.toml
hit|Cargo.toml
hit|Cargo.lock
hit|.cargo/config.toml
miss|docs/ci.md
miss|scripts/check-windows.sh
miss|crates/skyelab-app/tests/fixtures/fake-claude.sh
miss|crates/skyelab-app/src/rs.md
EOF
  exit $fail
fi

base=$(git merge-base HEAD origin/main 2>/dev/null || true)
[[ -n "$base" ]] || { echo "windows: no origin/main to diff against; skipped"; exit 0; }
# Against the working tree, so committed, staged and unstaged edits all count, and untracked files too. Unquoted
# paths, so a non-ASCII name still ends in .rs; no rename pairing, so a .rs renamed away still lists its old path.
hits=$({
  git -c core.quotePath=false diff --name-only --no-renames "$base"
  git -c core.quotePath=false ls-files --others --exclude-standard
} | wants_windows)
if [[ -z "$hits" ]]; then
  echo "windows: no Rust or Cargo changes since origin/main; skipped"
  exit 0
fi
echo "windows: Rust or Cargo changes, e.g.:"
head -5 <<<"$hits"
if ! command -v cargo-xwin >/dev/null || [[ ! -x "$(brew --prefix llvm 2>/dev/null || true)/bin/llvm-rc" ]]; then
  echo "windows: SKIPPED, cargo-xwin or llvm missing (setup in CLAUDE.md, Platform setup). CI's Windows jobs will check it." >&2
  exit 0
fi
exec scripts/check-windows.sh x86_64-pc-windows-msvc
