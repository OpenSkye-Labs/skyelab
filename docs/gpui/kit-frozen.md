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

`code_editor_real_text_test` lays out with CoreText, and the theme reads the installed font list once per process
(`theme_load::installed_fonts`), so it needs a process of its own: nextest gives it one; under `cargo test` it fails
with a message saying so when a headless test ran first. Its `*_no_slower_than_theirs` tests no longer compare times
(no reference is left, and wall-clock times can't be frozen); they check the scrolled place and the typed line. Speed
is held by `keystrokes_and_scrolls_do_not_grow_with_the_file` instead: the ratio of a 1 MB file's times to a 10 KB
file's, each bound set between what our editor does and the bug it guards against (its doc has the numbers). Known limits: a test that stops opening one of its records (`<test>#3.txt`) isn't caught, and `ITERATIONS`
above 1 numbers a second seed's records on.
