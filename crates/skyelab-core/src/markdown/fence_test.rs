//! The code block header's label (#333): the fence's file name by T3's rules, else its language, else "text".

use super::{Block, Code, Document};

fn first_code(src: &str) -> Code {
    let doc = Document::parse(src, None);
    doc.blocks()
        .iter()
        .find_map(|b| match b {
            Block::Code(c) => Some(c.clone()),
            _ => None,
        })
        .expect("the source has a code block")
}

#[test]
fn a_file_name_after_the_language_is_the_title() {
    let code = first_code("```rust src/main.rs\nfn main() {}\n```\n");
    assert_eq!(code.title(), Some("src/main.rs"));
    assert_eq!(code.label(), "src/main.rs");
}

#[test]
fn title_and_file_attributes_name_the_block() {
    for (meta, want) in [
        (r#"title="my file.rs""#, "my file.rs"),
        ("title='a b.py'", "a b.py"),
        ("file=lib.rs", "lib.rs"),
        ("filename=x/y.toml {1-3}", "x/y.toml"),
        ("{1,3} TITLE=Cargo.toml", "Cargo.toml"),
    ] {
        let code = first_code(&format!("```rust {meta}\nx\n```\n"));
        assert_eq!(code.title(), Some(want), "{meta}");
    }
}

#[test]
fn meta_without_a_file_name_falls_back_to_the_language() {
    for meta in [
        "",
        " {1-3}",
        " title= notes",
        " ignore",
        " showLineNumbers",
        " .rs",
        " a.",
        " -x.rs",
    ] {
        let code = first_code(&format!("```py{meta}\nx\n```\n"));
        assert_eq!(code.title(), None, "{meta:?}");
        assert_eq!(code.label(), "py", "{meta:?}");
    }
}

#[test]
fn a_block_with_no_language_reads_text() {
    assert_eq!(first_code("```\nx\n```\n").label(), "text");
    assert_eq!(first_code("para\n\n    indented\n").label(), "text");
}

#[test]
fn words_inside_another_quoted_value_are_not_attributes() {
    let code = first_code("```rust caption=\"see title=wrong.rs\"\nx\n```\n");
    assert_eq!(code.title(), None);
    assert_eq!(code.label(), "rust");
    let code = first_code("```rust caption='a b.rs' title=\"my file.rs\"\nx\n```\n");
    assert_eq!(code.title(), Some("my file.rs"));
}
