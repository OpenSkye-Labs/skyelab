//! The send queue: bounded, and a batch leaves it whether or not the POST works (no retry pile-up). The sender here
//! is a stub; nothing reaches PostHog.

use crate::analytics::{self, Sink, Start, flush_with, queue::CAP, track};
use skyelab_core::analytics::Event;
use std::time::Duration;

fn begin() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    analytics::start(Start {
        consent: Some(true),
        sink: Some(Sink::Network("phc_test")),
        dir: Some(dir.path().to_owned()),
        log: None,
    });
    dir
}

#[test]
fn the_queue_stops_at_its_cap() {
    let _dir = begin();
    for _ in 0..CAP + 50 {
        track(Event::FolderBound);
    }
    assert_eq!(analytics::queued(), CAP);
}

#[test]
fn a_failed_batch_is_dropped_not_retried() {
    let _dir = begin();
    track(Event::FolderBound);
    let mut sent = None;
    flush_with(Duration::from_secs(1), |url, body, _| {
        sent = Some((url.to_owned(), String::from_utf8_lossy(body).into_owned()));
        Err(std::io::Error::other("offline"))
    });
    let (url, body) = sent.expect("one POST");
    assert_eq!(url, "https://us.i.posthog.com/batch/");
    assert!(body.contains("\"api_key\":\"phc_test\"") && body.contains("folder_bound"));
    assert_eq!(analytics::queued(), 0, "the failed batch is gone");
    let mut again = false;
    flush_with(Duration::from_secs(1), |_, _, _| {
        again = true;
        Ok(())
    });
    assert!(!again, "nothing left to send");
}
