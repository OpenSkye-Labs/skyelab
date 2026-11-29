I read the change and ran the tests. Two problems, one nit.

## Problems

1. **`resolve` falls back to the first account** when no binding matches (`crates/core/src/accounts.rs:142`).
   That breaks the rule in `CLAUDE.md`: an unbound folder must ask the user.

   ```rust
   // today
   let account = bindings.first().map(|b| &b.account);
   // should be
   let account = bindings.iter().find(|b| b.matches(dir))?;
   ```

2. The test `binds_nested_folder` passes for the wrong reason: it never creates the folder, so
   `canonicalize` fails and the code takes the error path.
   - Fix: create it in a `tempdir()`.
   - Then assert the *deepest* binding wins.

## Nit

- `launch_env` clones the map twice; one `clone()` is enough.

| File | Lines | Verdict |
|------|------:|:-------:|
| `accounts.rs` | 12 | needs work |
| `accounts_test.rs` | 40 | ok |
| [README.md](README.md) | 3 | ok |

Run `cargo nextest run -p skyelab-core accounts` after the fix.
