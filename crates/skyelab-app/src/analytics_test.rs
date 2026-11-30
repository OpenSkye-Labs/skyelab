//! The analytics gate: which sink a build gets, and that nothing is logged, queued or written before the user says
//! yes.

use crate::analytics::{self, BATCH_URL, Sink, Start, sink_for, track};
use skyelab_core::analytics::Event;

#[test]
fn debug_builds_log_and_release_builds_need_a_token() {
    assert_eq!(
        sink_for(true, Some("phc_x")),
        Some(Sink::Log),
        "debug never sends"
    );
    assert_eq!(sink_for(true, None), Some(Sink::Log));
    assert_eq!(sink_for(false, None), None);
    assert_eq!(sink_for(false, Some(" ")), None);
    assert_eq!(sink_for(false, Some("phc_x")), Some(Sink::Network("phc_x")));
    assert_eq!(BATCH_URL, "https://us.i.posthog.com/batch/");
}

fn begin(consent: Option<bool>, sink: Option<Sink>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    analytics::start(Start {
        consent,
        sink,
        dir: Some(dir.path().join("data")),
        log: Some(dir.path().join("events.jsonl")),
    });
    dir
}

fn lines(dir: &tempfile::TempDir) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.path().join("events.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).expect("a json line"))
        .collect()
}

#[test]
fn nothing_happens_before_yes() {
    for (consent, sink) in [
        (None, Some(Sink::Log)),
        (Some(false), Some(Sink::Log)),
        (Some(false), Some(Sink::Network("phc_x"))),
        (Some(true), None),
    ] {
        let dir = begin(consent, sink);
        Event::every().into_iter().for_each(track);
        assert!(lines(&dir).is_empty(), "{consent:?} {sink:?}");
        assert_eq!(analytics::queued(), 0, "{consent:?} {sink:?}");
        assert!(
            !dir.path().join("data/analytics-id").exists(),
            "{consent:?} {sink:?}"
        );
    }
}

#[test]
fn yes_logs_every_event_with_the_install_id() {
    let dir = begin(Some(true), Some(Sink::Log));
    Event::every().into_iter().for_each(track);
    let got = lines(&dir);
    assert_eq!(
        got.len(),
        Event::every().len() + 1,
        "app_launched, then each event"
    );
    assert_eq!(got[0]["event"], "app_launched");
    assert_eq!(got[0]["properties"]["first_launch"], true);
    let id = std::fs::read_to_string(dir.path().join("data/analytics-id")).expect("id made");
    assert!(
        got.iter()
            .all(|l| l["properties"]["distinct_id"] == id.as_str())
    );
    // Only the install's first finished turn says so.
    track(
        Event::every()
            .into_iter()
            .find(|e| e.name() == "turn_completed")
            .expect("a turn"),
    );
    let turns: Vec<_> = lines(&dir)
        .into_iter()
        .filter(|l| l["event"] == "turn_completed")
        .map(|l| l["properties"]["first_in_install"].clone())
        .collect();
    assert_eq!(turns, [true, false]);
}

#[test]
fn turning_it_off_stops_events_at_once() {
    let dir = begin(Some(true), Some(Sink::Log));
    analytics::turn_off();
    track(Event::FolderBound);
    assert_eq!(lines(&dir).len(), 1, "only the launch before the switch");
}

#[test]
fn every_settings_section_key_is_on_the_allowlist() {
    for section in crate::settings::Section::ALL {
        assert!(
            skyelab_core::analytics::SETTINGS_SECTIONS.contains(&section.key()),
            "{}",
            section.key()
        );
    }
}

#[test]
fn a_git_error_is_sent_as_its_kind_only() {
    use skyelab_core::analytics::GitAction::Push;
    let dir = begin(Some(true), Some(Sink::Log));
    analytics::track_git(
        Push,
        Some(&anyhow::anyhow!(
            "remote: Permission denied (403) for /srv/acme/demo"
        )),
    );
    let push = lines(&dir).pop().expect("a line");
    assert_eq!(push["event"], "git_push");
    assert_eq!(push["properties"]["ok"], false);
    assert_eq!(push["properties"]["failure"], "auth");
}

#[test]
fn no_install_id_means_nothing_is_sent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let not_a_dir = dir.path().join("file");
    std::fs::write(&not_a_dir, "").expect("file");
    analytics::start(Start {
        consent: Some(true),
        sink: Some(Sink::Log),
        dir: Some(not_a_dir),
        log: Some(dir.path().join("events.jsonl")),
    });
    track(Event::FolderBound);
    assert!(
        !dir.path().join("events.jsonl").exists(),
        "no id, no events"
    );
}
