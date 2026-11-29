Tables, every column rule:

| Left | Center | Right | Plain |
|:-----|:------:|------:|-------|
| a | b | c | d |
| a much longer left cell | mid | 1,234.50 | plain |
| x | a centered cell that is wider than its header | 7 | |

A header-only table:

| Only | Headers |
|---|---|

A single column:

| One |
|---|
| first |
| second row, a little longer |

Ragged rows keep their places:

| A | B | C |
|---|---|---|
| one |
| one | two |
| one | two | three | four |

Marks, links and code in cells:

| Kind | Example | Note |
|---|---|---|
| **bold** | *italic* and ~~strike~~ | a [link](https://example.com/docs) here |
| `code` | `a longer inline code cell` | mixed `x` and text |
| escaped \| pipe | CJK 表格里的中文内容 | emoji 🚀 in a cell |
| <img src="x.png" alt="pic" width="120" height="16"> | an image cell | |

A wide table that must share the width:

| Column with a long header | Another long header here | Third | Fourth column header |
|---|---|---|---|
| Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor | incididunt ut labore et dolore magna aliqua | short | Ut enim ad minim veniam, quis nostrud exercitation |
| averyveryverylongwordwithoutanybreakopportunityinsideitatall | b | c | d |

- A table in a list:

  | k | v |
  |---|---|
  | inlist | listed |

> A table in a quote:
>
> | q | r |
> |:-:|--:|
> | 1 | quoted |

| Second | Table |
|---|---|
| rows of two tables | never share hover |

HTML blocks continue the flow around them:

<div><h3>A heading first in HTML</h3><p>after it</p></div>

A markdown paragraph after it shows where the HTML left off.
