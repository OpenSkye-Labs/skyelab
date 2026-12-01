#![cfg(unix)]
//! An answered AskUserQuestion keeps its picks: the resolved event carries them, the timeline row reads them back, and
//! rows stored before the field existed still load.

use serde_json::json;
use skyelab_agent::timeline::{Item, Items, Record, apply, cards::questions};
use skyelab_agent::{Decision, Event, Launch, Mode, Session, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding};
use std::path::Path;
use std::time::Duration;

fn start(prompt: &str) -> (Session, tempfile::TempDir) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = std::fs::canonicalize(tmp.path()).expect("canonical tempdir");
    let account = Account {
        id: "acme".into(),
        label: "Acme".into(),
        config_dir: dir.join("account"),
        provider: Default::default(),
        gh_config_dir: None,
        ssh_agent: false,
    };
    let cfg = AccountsConfig {
        accounts: vec![account.clone()],
        bindings: vec![Binding::new(dir.clone(), "acme".into())],
    };
    let launch = Launch {
        account: &account,
        dir: &dir,
        resume: None,
        prompt,
        mcp_config: None,
        model: None,
        effort: None,
        attachments: &[],
        mode: Mode::Default,
    };
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    (
        start_with_bin(&bin, &cfg, &launch).expect("start fake"),
        tmp,
    )
}

fn next(s: &Session) -> Event {
    s.events()
        .recv_timeout(Duration::from_secs(60))
        .expect("event within 60 s")
}

#[test]
fn the_resolved_event_and_the_row_carry_every_pick() {
    let (mut s, _tmp) = start("question now");
    let mut items = Items::default();
    let id = loop {
        let e = next(&s);
        apply(&mut items, &Record::Agent(e.clone()));
        if let Event::Permission { id, .. } = e {
            break id;
        }
    };
    let picks = vec![
        vec!["SQLite".to_owned()],
        vec!["Cache".to_owned(), "Redis please".to_owned()],
    ];
    s.answer_questions(&id, &picks).expect("answer");
    let resolved = loop {
        let e = next(&s);
        if matches!(&e, Event::PermissionResolved { id: i, .. } if *i == id) {
            break e;
        }
    };
    let Event::PermissionResolved {
        answers, decision, ..
    } = &resolved
    else {
        unreachable!("matched above")
    };
    assert_eq!(*decision, Decision::AllowOnce);
    assert_eq!(answers.as_ref(), Some(&picks));

    apply(&mut items, &Record::Agent(resolved));
    let row = items
        .iter()
        .find_map(|i| match i {
            Item::Approval(a) if a.id == id => Some(a),
            _ => None,
        })
        .expect("the question's row");
    let shown: Vec<_> = questions(&row.raw).into_iter().map(|q| q.picked).collect();
    assert_eq!(
        shown, picks,
        "the row reads back both questions' picks, multi-select included"
    );
}

#[test]
fn a_resolved_row_stored_before_answers_existed_still_loads() {
    let old = json!({ "PermissionResolved": { "id": "q-1", "decision": "allow_once" } });
    let e: Event = serde_json::from_value(old).expect("old row parses");
    assert!(matches!(e, Event::PermissionResolved { answers: None, .. }));
    let plain = Event::PermissionResolved {
        id: "p-1".into(),
        decision: Decision::Deny,
        rule: None,
        answers: None,
    };
    let text = serde_json::to_string(&plain).expect("serialize");
    assert!(
        !text.contains("answers"),
        "no answers: the row is written as before ({text})"
    );
}

/// An older build reads a newer row the way this one reads a row with a field it doesn't know: it skips it. So a
/// stored or relayed `answers` never breaks a reader that predates it.
#[test]
fn a_reader_skips_a_field_it_does_not_know() {
    let newer = json!({ "PermissionResolved": {
        "id": "q-1", "decision": "allow_once", "answers": [["SQLite"]], "added_later": true
    } });
    let e: Event = serde_json::from_value(newer).expect("an unknown field is skipped");
    assert!(matches!(
        e,
        Event::PermissionResolved {
            answers: Some(_),
            ..
        }
    ));
}
