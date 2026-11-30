//! The crash spool: a panic location becomes a crash event with no path in it, one small file holds it, and the next
//! launch reads it back once.

use super::analytics::*;

#[test]
fn own_crate_location_keeps_crate_module_and_line() {
    let e = crash_event(
        "crates/skyelab-app/src/workspace/composer.rs",
        42,
        Some("main"),
    );
    let props = e.props();
    let get = |k| {
        props
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(get("crate"), Some(Value::Str("skyelab-app")));
    assert_eq!(
        get("module").map(|v| match v {
            Value::Code(c) => c.as_str().to_owned(),
            _ => String::new(),
        }),
        Some("workspace::composer".to_owned())
    );
    assert_eq!(get("line"), Some(Value::Num(42.0)));
}

#[test]
fn foreign_location_says_other_and_drops_the_module() {
    for file in [
        "/Users/someone/.cargo/registry/src/index/gpui-pre-0.3.14/src/app.rs",
        "C:\\Users\\someone\\x.rs",
        "library/std/src/thread/mod.rs",
    ] {
        let props = crash_event(file, 9, Some("Someone's thread/x")).props();
        assert!(props.contains(&("crate", Value::Str("other"))), "{file}");
        assert!(!props.iter().any(|(k, _)| *k == "module"), "{file}");
        // A thread name that isn't a plain code reads as "other".
        assert!(
            props.iter().any(
                |(k, v)| *k == "thread" && matches!(v, Value::Code(c) if c.as_str() == "other")
            ),
            "{file}"
        );
    }
}

#[test]
fn spool_round_trips_once_and_refuses_junk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let e = crash_event("crates/skyelab-core/src/debug.rs", 7, None);
    write_spool(dir.path(), &e).expect("written");
    assert_eq!(take_spool(dir.path()), Some(e));
    assert_eq!(take_spool(dir.path()), None, "read once");
    assert!(!dir.path().join(SPOOL).exists());
    // A tampered spool: a path in the module, oversized, or not JSON. Each is dropped and deleted.
    for junk in [
        r#"{"crate":"skyelab-app","module":"a/b","line":1,"thread":"main"}"#.to_owned(),
        "x".repeat(8192),
        "not json".to_owned(),
    ] {
        std::fs::write(dir.path().join(SPOOL), junk).expect("write");
        assert_eq!(take_spool(dir.path()), None);
        assert!(!dir.path().join(SPOOL).exists());
    }
}

#[test]
fn install_id_is_a_uuid_made_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (id, first) = install_id(dir.path()).expect("made");
    assert!(first);
    assert_eq!(id.len(), 36);
    let (again, first) = install_id(dir.path()).expect("read");
    assert_eq!((again, first), (id, false));
}
