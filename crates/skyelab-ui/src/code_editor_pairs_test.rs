//! Own UI kit, stage 6d-2a, criterion 1: our code editor closes pairs as gpui-component's code editor did for the
//! file preview: an opener types its pair where the next character allows it, a quote not after a word character or
//! a backslash, a typed closer steps over the same closer, Backspace between a pair deletes both, Enter splits a
//! bracket pair, and each of these undoes and redoes as theirs. The rules follow the language (none in plain text,
//! JSON's own set). Theirs runs without tree-sitter, so strings and comments are not told apart.

use super::text_area_harness::{redo, to_end};
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, keys, same, spec};
use gpui::TestAppContext;

fn ty(t: &'static str) -> Step {
    Step::Type(t)
}

/// Each opener and quote in `language`, from the end of `text`, then undo and redo.
fn openers(cx: &mut TestAppContext, language: &'static str, text: &str) {
    for open in ["(", "[", "{", "\"", "'", "`"] {
        same(
            cx,
            spec(language, text),
            &[
                keys(to_end()),
                ty(open),
                ty("x"),
                keys(cmd("z")),
                keys(redo()),
                keys("backspace"),
                keys("backspace"),
            ],
            &[],
        );
    }
}

#[gpui::test]
fn openers_pair_where_the_next_character_allows_it(cx: &mut TestAppContext) {
    // At the end, after a space, after a letter, after a backslash.
    for text in ["", "a = ", "word", "path\\"] {
        openers(cx, "rs", text);
    }
    // Before a space, `)`, `;`, `.` and a letter: the caret goes in front of the last line's text.
    for text in [" rest", ")", ";", ".x", "abc"] {
        for open in ["(", "\"", "["] {
            same(
                cx,
                spec("rs", text),
                &[keys("home"), ty(open), keys(cmd("z"))],
                &[],
            );
        }
    }
}

#[gpui::test]
fn closers_step_over_and_backspace_deletes_the_pair(cx: &mut TestAppContext) {
    same(
        cx,
        spec("rs", "let v = "),
        &[
            keys("end"),
            ty("("),
            ty(")"),
            ty(")"),
            keys("left left"),
            ty("]"),
            keys("backspace"),
            keys("backspace"),
            ty("\""),
            ty("a"),
            ty("\""),
            keys("left left left"),
            keys("right"),
            keys("backspace"),
            keys(cmd("z")),
        ],
        &[],
    );
    // A closer after a backslash, and a pair whose opener is escaped.
    same(
        cx,
        spec("rs", "\\)\n\\()\nx\\\"\""),
        &[
            keys("home right"),
            ty(")"),
            keys("down end left"),
            keys("backspace"),
            keys("down end left"),
            ty("\""),
            keys("backspace"),
        ],
        &[],
    );
}

#[gpui::test]
fn a_selection_is_replaced_and_enter_splits_a_pair(cx: &mut TestAppContext) {
    same(
        cx,
        spec("rs", "alpha beta\n    gamma"),
        &[
            keys("shift-end"),
            ty("("),
            keys(cmd("z")),
            keys("down end"),
            ty("("),
            keys("enter"),
            ty("["),
            keys("enter"),
            ty("{"),
            keys("enter"),
            keys(cmd("z")),
            keys(cmd("z")),
            keys(redo()),
        ],
        &[],
    );
}

#[gpui::test]
fn an_input_method_composition_never_pairs(cx: &mut TestAppContext) {
    same(
        cx,
        spec("rs", "x = "),
        &[
            keys("end"),
            Step::Mark("("),
            ty("("),
            Step::Mark("\""),
            ty("\""),
            ty("("),
            Step::Mark(")"),
            ty(")"),
        ],
        &[],
    );
}

#[gpui::test]
fn the_rules_follow_the_language(cx: &mut TestAppContext) {
    // Plain text has none; JSON pairs braces, brackets and double quotes only; a name nobody knows and none at all
    // get the default rules, as do Markdown and Python.
    for language in ["txt", "text", "json", "md", "py", "toml", ""] {
        openers(cx, language, "key = ");
        same(
            cx,
            spec(language, "{}\n()\n[]"),
            &[
                keys("right"),
                keys("enter"),
                keys("down down end left"),
                keys("enter"),
                keys(to_end()),
                keys("left enter"),
            ],
            &[],
        );
    }
}
