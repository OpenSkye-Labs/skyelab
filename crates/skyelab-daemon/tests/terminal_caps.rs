//! Terminal caps (1.13): input per write, terminals per device, and a slot held until its shell is gone.
#![cfg(unix)]

mod common;

use std::time::{Duration, Instant};

use common::terminal::*;
use common::*;
use skyelab_protocol::{
    Call, ErrorCode, MAX_TERMINAL_INPUT, MAX_TERMINALS_PER_DEVICE, ServerMessage, terminal_data,
};

#[test]
fn input_and_open_terminals_are_capped() {
    let rig = terminal_rig();
    let addr = rig.daemon.local_addrs()[0];
    let mut ws = connect_hello(addr);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    send(
        &mut ws,
        3,
        Call::TerminalWrite {
            terminal_id: 1,
            data: terminal_data(&vec![b'a'; MAX_TERMINAL_INPUT + 1]),
        },
    );
    assert_eq!(
        answer(&mut ws, 3, &mut out).expect_err("too big").code,
        ErrorCode::BadRequest
    );
    // The same id twice on one connection is refused.
    send(&mut ws, 4, open_call(&rig, 1));
    assert_eq!(
        answer(&mut ws, 4, &mut out).expect_err("dup").code,
        ErrorCode::BadRequest
    );
    // The cap is per device, across its connections.
    let mut other = connect_hello(addr);
    for n in 2..=MAX_TERMINALS_PER_DEVICE as u64 {
        send(&mut other, n, open_call(&rig, n));
        answer(&mut other, n, &mut out).expect("under the cap");
    }
    send(&mut ws, 99, open_call(&rig, 99));
    let err = answer(&mut ws, 99, &mut out).expect_err("over the cap");
    assert_eq!(err.code, ErrorCode::TooManyRequests);
    // Closing one frees its slot, once its shell is gone.
    send(&mut other, 100, Call::TerminalClose { terminal_id: 2 });
    answer(&mut other, 100, &mut out).expect("closed");
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        send(&mut ws, 101, open_call(&rig, 99));
        if answer(&mut ws, 101, &mut out).is_ok() {
            break;
        }
        assert!(Instant::now() < until, "the slot never came back");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_close_sent_while_opening_frees_the_slot_and_ends_the_shell() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let n = MAX_TERMINALS_PER_DEVICE as u64 + 4;
    for t in 1..=n {
        send(&mut ws, 100 + t, open_call(&rig, t));
        send(&mut ws, 200 + t, Call::TerminalClose { terminal_id: t });
    }
    // Replies come in any order: wait for all of them.
    let mut waiting: std::collections::HashSet<u64> =
        (1..=n).flat_map(|t| [100 + t, 200 + t]).collect();
    while !waiting.is_empty() {
        match recv(&mut ws).expect("connection closed") {
            ServerMessage::Response { id, .. } | ServerMessage::Error { id: Some(id), .. } => {
                waiting.remove(&id);
            }
            _ => {}
        }
    }
    // However the two raced, no terminal is left open: each was closed.
    let mut out = String::new();
    for t in 1..=n {
        write(&mut ws, 300 + t, t, "");
        let err = answer(&mut ws, 300 + t, &mut out).expect_err("closed");
        assert_eq!(err.code, ErrorCode::NotFound, "terminal {t} still open");
    }
}

/// No shell that started can be reaped during these checks (`hold_ends_for_test`), so every terminal the daemon let
/// in still counts when the test looks: what it sees doesn't depend on how fast a closed shell ends.
struct HeldEnds;

impl HeldEnds {
    fn new() -> Self {
        skyelab_terminal::hold_ends_for_test(true);
        Self
    }
}

impl Drop for HeldEnds {
    fn drop(&mut self) {
        skyelab_terminal::hold_ends_for_test(false);
    }
}

/// The answers to requests `ids`, in any order: `Ok` or the error's code.
fn answers(
    ws: &mut Client,
    ids: std::ops::RangeInclusive<u64>,
) -> std::collections::HashMap<u64, Result<(), ErrorCode>> {
    let mut got = std::collections::HashMap::new();
    while got.len() < ids.clone().count() {
        match recv(ws).expect("connection closed") {
            ServerMessage::Response { id, .. } if ids.contains(&id) => {
                got.insert(id, Ok(()));
            }
            ServerMessage::Error {
                id: Some(id),
                error,
            } if ids.contains(&id) => {
                got.insert(id, Err(error.code));
            }
            _ => {}
        }
    }
    got
}

#[test]
fn a_close_never_frees_a_slot_while_its_shell_still_starts() {
    let _held = HeldEnds::new();
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    let full = MAX_TERMINALS_PER_DEVICE as u64;
    for t in 1..full {
        send(&mut ws, t, open_call(&rig, t));
        answer(&mut ws, t, &mut out).expect("under the cap");
    }
    // The last slot: opened, closed at once, and another open right behind it, on whatever schedule. With no shell
    // able to end, every open that succeeded still holds a shell, so the invariant is a count: never more than the
    // cap. (A close that lands before the spawn leaves no shell, and that open fails.)
    send(&mut ws, 100, open_call(&rig, full));
    send(&mut ws, 101, Call::TerminalClose { terminal_id: full });
    send(&mut ws, 102, open_call(&rig, full + 1));
    let got = answers(&mut ws, 100..=102);
    let live = (full - 1) as usize + [100, 102].iter().filter(|id| got[id].is_ok()).count();
    assert!(
        live <= MAX_TERMINALS_PER_DEVICE,
        "OVER_CAP: {live} shells let in: {got:?}"
    );
    if let Err(code) = got[&102] {
        assert_eq!(code, ErrorCode::TooManyRequests, "{got:?}");
    }
    // The closed one never stays open, whichever way it went.
    write(&mut ws, 103, full, "");
    let err = answer(&mut ws, 103, &mut out).expect_err("closed");
    assert_eq!(err.code, ErrorCode::NotFound);
}

/// A closed shell keeps its slot until it is reaped, so a device can't have more than its cap running at once by
/// closing and reopening. Reaps are held during the check, so the slot can't free before the next open arrives.
#[test]
fn a_closed_shell_holds_its_slot_until_it_is_gone() {
    let held = HeldEnds::new();
    let rig = terminal_rig();
    let addr = rig.daemon.local_addrs()[0];
    let mut ws = connect_hello(addr);
    let mut out = String::new();
    let full = MAX_TERMINALS_PER_DEVICE as u64;
    for t in 1..=full {
        send(&mut ws, t, open_call(&rig, t));
        answer(&mut ws, t, &mut out).expect("under the cap");
    }
    send(&mut ws, 100, Call::TerminalClose { terminal_id: full });
    answer(&mut ws, 100, &mut out).expect("closed");
    let mut other = connect_hello(addr);
    send(&mut other, 101, open_call(&rig, 1));
    let err = answer(&mut other, 101, &mut out).expect_err("not reaped yet");
    assert_eq!(err.code, ErrorCode::TooManyRequests);
    // Once it is reaped, its slot is free.
    drop(held);
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        send(&mut other, 102, open_call(&rig, 2));
        if answer(&mut other, 102, &mut out).is_ok() {
            break;
        }
        assert!(Instant::now() < until, "the slot never came back");
        std::thread::sleep(Duration::from_millis(50));
    }
}
