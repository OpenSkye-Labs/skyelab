use std::time::Duration;

use futures::FutureExt as _;
use tokio::time::{Instant, advance};

use super::{gone, pinger};

const EVERY: Duration = Duration::from_millis(200);

#[tokio::test(start_paused = true)]
async fn a_server_silent_for_two_intervals_is_gone() {
    let mut ping = pinger(EVERY);
    let heard = Instant::now();
    let mut next = async || {
        advance(EVERY).await;
        let due = ping.tick().now_or_never().expect("a tick each interval");
        gone(due, heard, EVERY)
    };
    assert!(!next().await);
    assert!(!next().await);
    assert!(next().await);
}

/// This loop pauses for a second (it never got to send a ping), then the server answers the ping sent on resume.
#[tokio::test(start_paused = true)]
async fn a_pause_sends_one_ping_and_an_answer_keeps_the_server() {
    let mut ping = pinger(EVERY);
    let heard = Instant::now();
    advance(Duration::from_secs(1)).await;
    let due = ping.tick().now_or_never().expect("the overdue tick");
    assert!(
        !gone(due, heard, EVERY),
        "BUG: the client's own pause dropped the server"
    );
    assert!(
        ping.tick().now_or_never().is_none(),
        "BUG: a pause sent a burst of pings, judging the server before it could answer"
    );
    let heard = Instant::now(); // the pong
    advance(EVERY).await;
    let due = ping
        .tick()
        .now_or_never()
        .expect("the next tick, one interval on");
    assert!(!gone(due, heard, EVERY));
}

/// The grace after a pause is one interval: a server still silent at the next tick is gone.
#[tokio::test(start_paused = true)]
async fn a_server_silent_after_a_pause_is_gone_one_interval_later() {
    let mut ping = pinger(EVERY);
    let heard = Instant::now();
    advance(Duration::from_secs(1)).await;
    let due = ping.tick().now_or_never().expect("the overdue tick");
    assert!(!gone(due, heard, EVERY));
    advance(EVERY).await;
    let due = ping
        .tick()
        .now_or_never()
        .expect("the next tick, one interval on");
    assert!(
        gone(due, heard, EVERY),
        "BUG: a pause bought a silent server more than one interval"
    );
}
