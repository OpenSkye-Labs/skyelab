//! Own UI kit, stage 6d-2c (6d-1 review F13, owed before the swap): a file of CJK, accented letters and emoji opens,
//! scrolls and types no slower than in gpui-component's code editor on the real text system (macOS). Lines outside
//! printable ASCII are measured by shaping; this pins that the cost stays within theirs (the best of five, runs
//! alternating, 25% and 2 ms of slack), as `code_editor_real_text_test` does for ASCII.

use super::code_editor_real_text_test::no_slower;

/// `n` lines that are mostly not ASCII, each holding its own number so no two are alike.
fn wide_lines(n: usize) -> String {
    (0..n)
        .map(|i| match i % 4 {
            0 => format!("fn 関数{i}(a: u32) -> u32 {{ // 注释 {i}"),
            1 => format!("    let s = \"日本語のテキスト {i} café naïve ünïcödé\";"),
            2 => format!("    a + {i} // 你好世界 🙂 {i}"),
            _ => format!("}} // 終わり {i}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn ten_thousand_wide_lines_are_no_slower_than_theirs() {
    no_slower(&wide_lines(10_000));
}
