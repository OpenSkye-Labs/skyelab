#!/usr/bin/env bash
# The desktop app draws with its own kit (crates/skyelab-ui), so no desktop crate may depend on gpui-component or
# gpui-kit-assets, and gpui-base may come in only through gpui-webview (the browser pane), via gpui-kit.
# Run by CI (ci.yml) and the local gate (.verify.conf). mobile/ is its own workspace and still uses gpui-component.
set -euo pipefail
cd "$(dirname "$0")/.."

# The packages that depend on $1 directly, one name per line; empty when $1 is not in the tree at all.
dependents() {
  local out err
  err=$(mktemp)
  if ! out=$(cargo tree --locked --workspace --target all -e normal,build,dev -i "$1" --depth 1 --prefix none \
    -f '{p}' 2>"$err"); then
    # cargo tree -i fails this way when the package is not in the resolved tree at all, which is what we want.
    if grep -q 'did not match any packages' "$err"; then rm -f "$err"; return 0; fi
    cat "$err" >&2
    rm -f "$err"
    exit 2
  fi
  rm -f "$err"
  tail -n +2 <<<"$out" | awk '{print $1}' | sort -u
}

fail=0
for c in gpui-component gpui-kit-assets; do
  d=$(dependents "$c")
  if [ -n "$d" ]; then
    echo "check-kit-crates: $c is still in the desktop tree, pulled in by: $d" >&2
    fail=1
  fi
done

expect() { # $1 crate, $2 its only allowed dependent
  local d
  d=$(dependents "$1")
  if [ -n "$d" ] && [ "$d" != "$2" ]; then
    echo "check-kit-crates: $1 may come in only through $2, but these depend on it: $(tr '\n' ' ' <<<"$d")" >&2
    fail=1
  fi
}
expect gpui-base gpui-kit
expect gpui-kit gpui-webview
[ "$fail" = 0 ] && echo "check-kit-crates: ok"
exit "$fail"
