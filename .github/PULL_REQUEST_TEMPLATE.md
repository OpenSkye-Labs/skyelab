## What and why

<!-- What this changes and why. Link the issue: "Fixes #123" only when this fixes every point in it, including the
points added in reopen comments. Otherwise write "Refs #123" and list what's left. -->

Does this fully fix every point in the issue? If not, use `Refs #N` and list what's left:

## How I checked it

<!-- Tests added, what you ran, what you looked at in the app. Add light and dark screenshots for UI changes. -->

### Live check (UI or reported bugs)

<!-- First fixes for #49, #104, #122, #124, #125 and #127 passed their tests and their own live check, then failed
for the reporter: no relaunch, short names, no hover, the wrong screen, the app not frontmost, or a fake that can't
answer the way the real CLI does. Say what yours covered. -->

- Build: debug / release, and how it was started (as users launch it: `open` on the packaged .app, not the bare binary):
- Window size, theme, app frontmost (yes/no):
- The issue's own steps: failed before the fix (yes / couldn't reproduce), pass after (yes/no):
- Data shape compared with the reporter's (name lengths, item counts, relaunch, hover):
- Fakes used, and what they can't produce that the real CLI or app does:

## Checklist

- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass
- [ ] UI changes checked in the running app, in light and dark, with a throwaway `HOME` and the fakes (no real accounts)
- [ ] Merged with the latest `origin/main` and the gate rerun on that tree before marking this ready
- [ ] `scripts/check-windows.sh` passes, if I touched `cfg(windows)` or `cfg(unix)` code
- [ ] Docs updated (README, user guide, `docs/gpui` for GPUI lessons) and a line under "Unreleased" in CHANGELOG.md
- [ ] The accounts invariant holds: no default account, child processes start from `env_clear()` plus the allowlist
- [ ] No secrets, tokens, real account folders, machine names or personal paths in code, fixtures or screenshots
