//! `engine_can_draw` flags exactly the inputs a sweep of gpui-base found to panic (a chip starting with up to two
//! closing marks and a space, or with a space, then more, with non-ASCII after it), and nothing else.

use super::engine_can_draw;
use skyelab_core::markdown::Document;

fn can(src: &str) -> bool {
    engine_can_draw(&Document::parse(src, None))
}

const WIDE: [&str; 6] = ["一二三", "😀😀", "привет", "é é", "가나다", "あいう"];

#[test]
fn chips_the_engine_panics_on_are_flagged() {
    for chip in [
        "; ls",
        ". x",
        ", x",
        ": x",
        "! x",
        "? x",
        ") x",
        "] x",
        "} x",
        "\u{201D} x",
        "\u{2019} x",
        ";; x",
        "); x",
        ";  x",
        "; 一",
        ";\tx",
    ] {
        for wide in WIDE {
            for src in [
                format!("aa `{chip}` {wide}"),
                format!("aa `{chip}`\n{wide}"),
                format!("# aa `{chip}` {wide}"),
                format!("- aa `{chip}` {wide}"),
                format!("> aa `{chip}` {wide}"),
                format!("| a |\n|---|\n| aa `{chip}` {wide} |"),
                format!("<p>aa <code>{chip}</code> {wide}</p>"),
                format!("aa **`{chip}` {wide}**"),
            ] {
                assert!(!can(&src), "{src:?} is flagged");
            }
        }
    }
}

#[test]
fn a_hang_from_the_text_into_a_chip_is_flagged() {
    // A break before the `;` hangs it and the chip's leading space: the hang ends inside the chip.
    assert!(!can("aa ;` x` 一二三"));
    assert!(
        !can("aa ` x` 一二三"),
        "a chip starting with a space hangs that space"
    );
    assert!(!can("aa )`; x` 一二三"));
}

#[test]
fn everything_else_keeps_the_engine() {
    for src in [
        "aa `; ls` hello world",
        "aa `;x` 一二三",
        "aa `;` 一二三",
        "aa `a; b` 一二三",
        "aa `( x` 一二三",
        "aa `- x` 一二三",
        "一二三 aa `; ls`\nnext",
        "```\n`; ls` 一二三\n```",
        "plain words — “quotes” and `code`",
        "",
    ] {
        assert!(can(src), "{src:?} keeps the engine");
    }
    // The non-ASCII text must come after the chip, in its own paragraph.
    assert!(can("一二三 aa `; ls` b"));
    assert!(can("aa `; ls` b\n\n一二三"));
}
