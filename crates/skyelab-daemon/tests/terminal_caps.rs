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

#[test]
fn a_close_never_frees_a_slot_while_its_shell_still_starts() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    let full = MAX_TERMINALS_PER_DEVICE as u64;
    for t in 1..full {
        send(&mut ws, t, open_call(&rig, t));
        answer(&mut ws, t, &mut out).expect("under the cap");
    }
    // The last slot: opened, closed at once, and another open right behind it. What holds on every schedule: the
    // device never has more than its cap. If the last open started its shell, that shell keeps the slot (while it
    // opens, then until it is reaped), so the open behind it is refused. Only a close that landed before the spawn
    // (no shell ever ran, and the last open fails) can leave the slot free for it.
    send(&mut ws, 100, open_call(&rig, full));
    send(&mut ws, 101, Call::TerminalClose { terminal_id: full });
    send(&mut ws, 102, open_call(&rig, full + 1));
    let mut answers = std::collections::HashMap::new();
    while answers.len() < 3 {
        match recv(&mut ws).expect("connection closed") {
            ServerMessage::Response { id, .. } if (100..=102).contains(&id) => {
                answers.insert(id, Ok(()));
            }
            ServerMessage::Error {
                id: Some(id),
                error,
            } if (100..=102).contains(&id) => {
                answers.insert(id, Err(error.code));
            }
            _ => {}
        }
    }
    assert!(
        !(answers[&100].is_ok() && answers[&102].is_ok()),
        "OVER_CAP: the closed shell started and the next open got its slot: {answers:?}"
    );
    if let Err(code) = answers[&102] {
        assert_eq!(code, ErrorCode::TooManyRequests, "{answers:?}");
    }
    // The closed one never stays open, whichever way it went.
    write(&mut ws, 103, full, "");
    let err = answer(&mut ws, 103, &mut out).expect_err("closed");
    assert_eq!(err.code, ErrorCode::NotFound);
}

/// A closed shell keeps its slot until it is gone (its hangup grace, then the kill), so a device can't have more than
/// its cap running at once by closing and reopening.
#[test]
fn a_closed_shell_holds_its_slot_until_it_is_gone() {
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
    let err = answer(&mut other, 101, &mut out).expect_err("still ending");
    assert_eq!(err.code, ErrorCode::TooManyRequests);
    // Once it is gone, its slot is free.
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
