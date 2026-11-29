# Kit: frozen records

Part of [kit.md](kit.md).

The old parity tests compare our kit with what gpui-component / gpui-base 0.11
produced, kept in `crates/<crate>/tests/frozen/<os>/<test>.txt` through `ui::test_support::frozen::Record`
(`for_test(env!("CARGO_MANIFEST_DIR"))`, `check(key, value)`, `finish()`). A changed value, a missing key, a
line no check read and a missing file for the OS all fail. Each OS keeps its own file: some values come from
`cfg!(target_os)` code (scroll bounce, key spellings). Text-layout numbers don't depend on the machine's fonts,
since GPUI's test platform lays text out with `NoopTextSystem` (fixed advances); only a test that builds its app
with a real text system (`code_editor_real_text_test`) does. `SKYELAB_FREEZE=write` rewrites the records of the
tests it runs: only for a change that means to move those numbers, and the records' diff is then reviewed.
