## What changed

I moved the **account check** before the agent starts, so a folder bound to another account is refused
instead of starting under the wrong login. See [the docs](https://example.com/docs) and the [design note][note].

### Steps

1. Read the binding for the folder.
2. Compare it with the account the thread asks for.
3. Refuse when they differ, and say which account the folder is bound to.

```rust
fn check(folder: &Path, account: &str) -> Result<()> {
    Ok(())
}
```

> Nothing else changes: threads already bound keep their account.

---

That's all for now.

[note]: https://example.com/note
