//! Criterion 14, at the server: a thread an outside app started (the host says `limited`) lists only the local
//! delegation tools, and its in-app-only and `machine` calls are refused before they reach the host.
#![cfg(unix)]

use serde_json::{Value, json};
use skyelab_agent::mcp::{Caller, Host, Proxy, Server, Tool};
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct Limited(Mutex<Vec<Tool>>);

impl Host for Limited {
    fn call(&self, _: &Caller, tool: Tool) -> Result<Value, String> {
        self.0.lock().expect("lock").push(tool);
        Ok(json!({"ok": true}))
    }

    fn limited(&self, caller: &Caller) -> bool {
        caller.thread_id == 7
    }
}

fn session(server: &Server, thread_id: i64) -> (BufReader<UnixStream>, UnixStream) {
    let proxy = Proxy {
        program: PathBuf::from("/bin/skyelab"),
        args: vec!["--mcp-proxy".into()],
    };
    let caller = Caller {
        thread_id,
        account_id: "work".into(),
    };
    let grant = server.grant(caller, &proxy).expect("grant");
    let mut w = UnixStream::connect(server.socket_path()).expect("connect");
    writeln!(w, "{}", grant.token()).expect("token");
    std::mem::forget(grant); // kept for the test's life
    (BufReader::new(w.try_clone().expect("clone")), w)
}

fn ask(s: &mut (BufReader<UnixStream>, UnixStream), method: &str, params: Value) -> Value {
    writeln!(
        s.1,
        "{}",
        json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    )
    .expect("send");
    let mut line = String::new();
    s.0.read_line(&mut line).expect("answer");
    serde_json::from_str(&line).expect("json")
}

fn names(list: &Value) -> Vec<String> {
    list["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|t| t["name"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn an_outside_rooted_thread_gets_only_local_delegation_tools() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let host = Arc::new(Limited(Mutex::default()));
    let server = Server::start(&tmp.path().join("run"), host.clone()).expect("server");

    let mut free = session(&server, 3);
    let all = names(&ask(&mut free, "tools/list", json!({})));
    assert!(
        all.iter().any(|n| n == "browser_open"),
        "a user's thread keeps every tool"
    );

    let mut limited = session(&server, 7);
    let list = ask(&mut limited, "tools/list", json!({}));
    let mut got = names(&list);
    got.sort();
    assert_eq!(
        got,
        [
            "list_projects",
            "read_thread",
            "send_message",
            "start_thread",
            "thread_status",
            "wait_thread"
        ]
    );
    assert!(!list.to_string().contains("\"machine\""), "{list}");
    for (tool, args) in [
        ("browser_open", json!({"url": "https://example.com"})),
        ("device_list", json!({})),
        ("html_render", json!({"html": "<p>x</p>", "title": "x"})),
        ("list_machines", json!({})),
        ("list_projects", json!({"machine": "desk.example.ts.net"})),
    ] {
        let answer = ask(
            &mut limited,
            "tools/call",
            json!({"name": tool, "arguments": args}),
        );
        assert_eq!(answer["result"]["isError"], json!(true), "{tool}: {answer}");
    }
    assert!(
        host.0.lock().expect("lock").is_empty(),
        "a refused call reached the host"
    );
}
