# Live Markdown in a text area

The composer's prompt (#330) styles its Markdown as you type. It is opt-in per field: `TextInput::markdown(true)` /
`set_markdown`, text areas only (not one-line fields, not the code editor). Everything else draws and keys as before.

- **The text stays plain.** `md_live::styles` reads the text (and the caret) each frame and returns styled byte runs;
  nothing is inserted or hidden, so the value, undo, the input method, copy and the accessibility runs are the same
  bytes the agent gets. Markers (`**`, `#`, a fence) draw faint until the caret is inside their span, then muted.
  Hiding them would need a display map under the caret, hit testing, `bounds_for_range` and the a11y runs; not done.
- **Measure with the runs you draw.** A row is wrapped by shaping its pieces; bold and mono text is wider than plain,
  so `rows_of` shapes with the same `text_area_md::runs` the paint uses, or a bold line wraps late and overflows.
- **One font size per shaped line.** `shape_line` takes the size, not each run, and every row is one line high, so a
  heading is bold, not larger. A larger heading needs rows of their own height in `Lines`.
- **Runs come from sorted, non-overlapping spans** (`sweep` folds nested ones), cut again around the composition so
  the input method's underline still shows. A run's color is chosen per tone, a set alpha for faint (it reads in both
  themes), never a fraction of a theme color.
- **Tokens are never styled.** A chip's `[x](skyelab-context:1)` is a token, not a link: spans overlapping a token are
  dropped before the sweep.
- **Keys only where they mean something.** Tab and Shift-Tab bind in `SkyeTextInput && markdown` and act on a list,
  quote or code-block line; on any other line they `cx.propagate()`, so the composer's own Tab (a suggestion, a
  menu) and focus moves keep working. A Markdown line break (a code block's Enter, a list's Shift-Enter) emits
  `PressEnter { shift: true }`: the composer reads that as a new line, never a send, whatever the send shortcut.
- **Parse once per frame, and never quadratically.** The measure closure can run several times a layout, then
  prepaint draws, then a blink redraws: `md_styles` caches by (text version, caret, token ranges). The sweep keeps
  only the open spans, and closer searches look a bounded way ahead (`near`), so a 64 KiB paste of `[` or `*`
  stays linear.
- **A fence is three backticks with no other backtick on the line** (```` ```ls``` ```` is inline code). The keys
  and the styling share `md_live::is_fence`, or a line styled as text would act as a block opener.
