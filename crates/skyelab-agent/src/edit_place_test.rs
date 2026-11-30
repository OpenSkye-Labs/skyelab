//! #63: a finished Edit card numbers its diff by the file's own lines, from Claude Code's Edit result
//! (`tool_use_result.structuredPatch`), and shows no numbers when the place isn't certain: no patch, a replace-all,
//! a snippet the patch holds twice, a MultiEdit. A Write keeps its lines from 1 (they are the new file's).

use crate::claude::{Asks, Sent, parse};
use crate::timeline::cards::edit_lines;
use crate::timeline::{Item, Items, Record, apply};
use serde_json::{Value, json};

const OLD: &str = "fn main() {\n    println!(\"hi\");\n}";
const NEW: &str = "fn main() {\n    println!(\"hello\");\n    run();\n}";

/// The card's (old, new) numbers after Claude's call line and result line for `input`.
fn numbers(name: &str, input: Value, result: Option<Value>) -> Vec<(Option<u32>, Option<u32>)> {
    let call = json!({"type":"assistant","message":{"id":"m1","role":"assistant","model":"claude-opus-5-5",
        "content":[{"type":"tool_use","id":"toolu_e","name":name,"input":input}]},"parent_tool_use_id":null});
    let mut user = json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result",
        "tool_use_id":"toolu_e","content":"The file has been updated."}]},"parent_tool_use_id":null});
    if let Some(r) = result {
        user["tool_use_result"] = r;
    }
    let (sent, asks) = (Sent::default(), Asks::default());
    let mut items = Items::default();
    for line in [call, user] {
        for event in parse(&line.to_string(), &sent, &asks) {
            apply(&mut items, &Record::Agent(event));
        }
    }
    let tool = items
        .iter()
        .find_map(|i| match i {
            Item::Tool(t) => Some(t),
            _ => None,
        })
        .expect("the call's row");
    assert!(tool.result.is_some(), "the result reached the row");
    edit_lines(tool)
        .into_iter()
        .map(|(o, n, ..)| (o, n))
        .collect()
}

/// Claude Code's Edit result: one hunk with three lines of context above the edit at file line 7.
fn edit_result(lines: &[&str], replace_all: bool) -> Value {
    json!({"filePath":"/w/src/main.rs","oldString":OLD,"newString":NEW,"originalFile":null,
        "structuredPatch":[{"oldStart":4,"oldLines":lines.iter().filter(|l| !l.starts_with('+')).count(),
            "newStart":4,"newLines":lines.iter().filter(|l| !l.starts_with('-')).count(),"lines":lines}],
        "userModified":false,"replaceAll":replace_all})
}

const HUNK: &[&str] = &[
    " use std::io;",
    " ",
    " // entry",
    " fn main() {",
    "-    println!(\"hi\");",
    "+    println!(\"hello\");",
    "+    run();",
    " }",
];

#[test]
fn a_finished_edit_numbers_its_lines_where_they_sit_in_the_file() {
    let edit = json!({"file_path":"/w/src/main.rs","old_string":OLD,"new_string":NEW});
    assert_eq!(
        numbers("Edit", edit, Some(edit_result(HUNK, false))),
        vec![
            (Some(7), Some(7)),
            (Some(8), None),
            (None, Some(8)),
            (None, Some(9)),
            (Some(9), Some(10)),
        ],
        "BUG: the finished card counts from 1 inside the snippet"
    );
}

#[test]
fn no_numbers_when_the_place_is_not_certain() {
    let edit = json!({"file_path":"/w/src/main.rs","old_string":OLD,"new_string":NEW});
    let none = |n: Vec<(Option<u32>, Option<u32>)>, why: &str| {
        assert!(
            n.iter().all(|&(o, n)| o.is_none() && n.is_none()),
            "{why}: {n:?}"
        );
        assert!(!n.is_empty(), "{why}: the lines still show");
    };
    none(
        numbers("Edit", edit.clone(), None),
        "no patch (another provider, an old row)",
    );
    let mut all = edit.clone();
    all["replace_all"] = json!(true);
    none(
        numbers("Edit", all, Some(edit_result(HUNK, true))),
        "a replace-all",
    );
    let twice: Vec<&str> = HUNK
        .iter()
        .copied()
        .chain([" fn main() {", "     println!(\"hi\");", " }"])
        .collect();
    none(
        numbers("Edit", edit, Some(edit_result(&twice, false))),
        "the snippet twice in the patch",
    );
    let multi = json!({"file_path":"/w/src/main.rs","edits":[{"old_string":OLD,"new_string":NEW}]});
    none(
        numbers("MultiEdit", multi, Some(edit_result(HUNK, false))),
        "a MultiEdit",
    );
}

#[test]
fn a_write_keeps_its_lines_from_one() {
    let write = json!({"file_path":"/w/new.rs","content":"a\nb"});
    assert_eq!(
        numbers("Write", write, None),
        vec![(None, Some(1)), (None, Some(2))]
    );
}

/// The place rides on the stored result block: a reload (restart, a remote view) numbers the card again, and a reader
/// that doesn't know a block field (an older SkyeLab, the phone app) still reads the row, as serde skips unknown
/// fields. A new event kind instead would read as "an event this app can't read" there.
#[test]
fn the_place_survives_a_reload_and_older_readers_skip_it() {
    let user = json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result",
        "tool_use_id":"toolu_e","content":"ok"}]},"tool_use_result":edit_result(HUNK, false)});
    let events = parse(&user.to_string(), &Sent::default(), &Asks::default());
    assert_eq!(events.len(), 1, "one event, no extra kind: {events:?}");
    let (kind, row) = Record::Agent(events[0].clone()).to_row();
    assert!(row.contains("\"edit_start\":7"), "{row}");
    let back = Record::from_row(kind, &row).expect("reads back");
    assert_eq!(back, Record::Agent(events[0].clone()));
    let newer = row.replace("\"edit_start\":7", "\"edit_start\":7,\"a_later_field\":1");
    assert!(
        Record::from_row(kind, &newer).is_ok(),
        "an unknown block field is skipped"
    );
}
