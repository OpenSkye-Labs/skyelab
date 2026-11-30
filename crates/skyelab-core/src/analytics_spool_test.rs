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

#[test]
fn spool_is_never_read_or_written_through_a_link_and_ids_must_be_v4() {
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("elsewhere");
    std::fs::write(
        &target,
        r#"{"crate":"skyelab-app","module":null,"line":1,"thread":"main"}"#,
    )
    .expect("target");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&target, dir.path().join(SPOOL)).expect("link");
        assert_eq!(take_spool(dir.path()), None, "a link is not read");
        std::os::unix::fs::symlink(&target, dir.path().join(SPOOL)).expect("link");
        write_spool(
            dir.path(),
            &crash_event("crates/skyelab-app/src/lib.rs", 2, None),
        )
        .expect("spooled");
        assert!(
            std::fs::read_to_string(&target)
                .expect("target")
                .contains("\"line\":1"),
            "the link's target is untouched"
        );
    }
    let v1 = "a8098c1a-f86e-11da-bd1a-00112444be1e";
    std::fs::write(dir.path().join("analytics-id"), v1).expect("v1 id");
    let (id, made) = install_id(dir.path()).expect("id");
    assert!(made && id != v1, "a non-random id is replaced");
}
