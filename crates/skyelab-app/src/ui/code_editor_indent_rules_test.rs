//! Own UI kit, stage 6d-2a, criterion 2: Enter indents the new line as gpui-component's code editor did: the next
//! line's indent when it is deeper, else this line's, a level more after a line that opens one (a bracket; also a
//! colon in Python), a level less before a closer in Python; and a bracket pair splits only for the language's own
//! brackets (none in plain text, no parentheses in JSON).

use super::text_area_harness::to_end;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{keys, same, spec};
use gpui::TestAppContext;

#[gpui::test]
fn python_opens_after_a_colon_and_closes_before_a_closer(cx: &mut TestAppContext) {
    same(
        cx,
        spec("py", "if x:\n    call(a)\n    items = [1,\n    ]"),
        &[
            keys("end enter"),
            keys(cmd("z")),
            keys("down end left enter"),
            keys(cmd("z")),
            keys("down end enter"),
            keys(to_end()),
            keys("home right right right right enter"),
        ],
        &[],
    );
}

#[gpui::test]
fn json_and_text_split_only_their_own_brackets(cx: &mut TestAppContext) {
    for language in ["json", "txt", "rs"] {
        same(
            cx,
            spec(language, "{}\n()\n[]\nkey {\nvalue ("),
            &[
                keys("right enter"),
                keys("down down end left enter"),
                keys("down down end left enter"),
                keys(to_end()),
                keys("up end enter"),
                keys(to_end()),
                keys("enter"),
            ],
            &[],
        );
    }
}

#[gpui::test]
fn a_deeper_next_line_and_tabs_set_the_indent(cx: &mut TestAppContext) {
    same(
        cx,
        spec("rs", "a\n        b\n\tfoo {\n\t\tx\n  two\n"),
        &[
            keys("end enter"),
            keys(cmd("z")),
            keys("down down end enter"),
            keys(cmd("z")),
            keys("down end enter"),
            keys("down down end enter"),
            keys("home enter"),
        ],
        &[],
    );
}
