# Heading with `code` in it

## A smaller `heading_chip()` and **bold `code`**

Run `cargo nextest run -p skyelab-app` first, then `alleo-verify`, then `scripts/check-windows.sh` once it passes.

A chip at the very end of a line that is long enough to wrap near its edge: `crates/skyelab-app/src/ui`.

Punctuation after a chip stays with it: `a`. `b`, `c`; `d`: `e`! `f`? (`g`) [`h`] “`i`” and ‘`j`’ end.

A chip wider than the narrow view: `crates/skyelab-app/src/ui/markdown/own/paragraph_with_a_very_long_name.rs` and after.

`OneWordThatIsLongerThanThreeHundredAndTwentyPixelsWithNoSpacesAnywhereInItAtAll` alone.

`only code`

Trailing space inside `code  ` and leading in `  code` and a tab in `a	b`.

Links: [see `x` here](https://example.com/x), [`code link`](https://example.com/c), **[bold `y`](https://example.com/y)**, and `before` [after](https://example.com/after).

Breaks: `one`  
`two`\
`three` then a soft
`four`.

Mixed scripts: 日本語の`コード`とテキスト、`漢字`。Emoji `🎉` and 👩‍💻 `x`, combining é `é`.

Marks: <mark>default</mark>, <mark color="#93c5fd">hex</mark>, <mark color="blue">named</mark>, <mark style="background-color: yellow">styled</mark>, <mark color="#0000">clear</mark>, <mark color="nope">unknown</mark>, and <mark>with `code` inside</mark>.

- A list item with `code` that wraps onto a second line when the view is narrow enough.
- **Bold** `code` *italic* `more` ~~strike `gone`~~.
  1. Nested `ordered` item.

> A quote with `quoted code` and a [link](https://example.com/q) that wraps.

Images: ![wide](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAZAAAAAGCAIAAABilV9xAAAAL0lEQVR42u3UMQ0AAAgEsZeDRCQiCxMsJE2q4IZL9QC8EAkAwwIwLMCwAAwL4MYCnKUvxEN8kHcAAAAASUVORK5CYII=) then text, a tall ![tall](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAoCAIAAABINPzXAAAAGUlEQVR42mPQqDiBBzGMSo9Kj0qPSg81aQColzKfFCZ4CQAAAABJRU5ErkJggg==) one with `code` after.

![tall](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAoCAIAAABINPzXAAAAGUlEQVR42mPQqDiBBzGMSo9Kj0qPSg81aQColzKfFCZ4CQAAAABJRU5ErkJggg==)![tall](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAoCAIAAABINPzXAAAAGUlEQVR42mPQqDiBBzGMSo9Kj0qPSg81aQColzKfFCZ4CQAAAABJRU5ErkJggg==) x

[![linked](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAoCAIAAABINPzXAAAAGUlEQVR42mPQqDiBBzGMSo9Kj0qPSg81aQColzKfFCZ4CQAAAABJRU5ErkJggg==)](https://example.com/img) a linked image, and ![missing](missing.png) one that never loads.

A long paragraph so the line wrapper sees more than one reach: word0 `chip0` and some prose0, word1 `chip1` and some prose1, word2 `chip2` and some prose2, word3 `chip3` and some prose3, word4 `chip4` and some prose4, word5 `chip5` and some prose5, word6 `chip6` and some prose6, word7 `chip7` and some prose7, word8 `chip8` and some prose8, word9 `chip9` and some prose9, word10 `chip10` and some prose10, word11 `chip11` and some prose11, word12 `chip12` and some prose12, word13 `chip13` and some prose13, word14 `chip14` and some prose14, word15 `chip15` and some prose15, word16 `chip16` and some prose16, word17 `chip17` and some prose17, word18 `chip18` and some prose18, word19 `chip19` and some prose19, word20 `chip20` and some prose20, word21 `chip21` and some prose21, word22 `chip22` and some prose22, word23 `chip23` and some prose23, word24 `chip24` and some prose24, word25 `chip25` and some prose25, word26 `chip26` and some prose26, word27 `chip27` and some prose27, the end.

長い日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます日本語の文章が続きます`コード`そして漢字の文章が続きますそして漢字の文章が続きますそして漢字の文章が続きますそして漢字の文章が続きますそして漢字の文章が続きますそして漢字の文章が続きますそして漢字の文章が続きますそして漢字の文章が続きます。

A wide and tall ![banner](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAaQAAAAyCAIAAACcZjiIAAAAm0lEQVR42u3UQQkAAAgEwYtjHGMbyxiCDEyCfWymC+C9SACYHYDZAZgdgNkBmB2A2QGYHYDZAWYHYHYAZgdgdgBmB2B2AGYHYHYAZgeYHYDZAZgdgNkBmB2A2QGYHYDZAZgdYHYAZgdgdgBmB2B2AGYHYHYAZgdgdoDZAZgdgNkBmB2A2QGYHYDZAZgdgNkBZgdgdgBmB2B2ALcWOpKP++jGKskAAAAASUVORK5CYII=) image with text after it.

The last paragraph, so the images above move it.
