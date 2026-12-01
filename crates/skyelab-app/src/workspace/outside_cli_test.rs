//! Criterion 11: the `skyelab` CLI's code against the real app (workspace, orchestration socket, fake claude), with a
//! client made the way the Connect dialog makes it: approval, the bound account's env, an unbound project refused, wait,
//! show, and the app's own Revoke. The CLI runs on a worker thread while the test keeps the app running.
#![cfg(unix)]

use super::outside_harness::{Outside, config_dir_of, open};
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::mcp::cli;
use skyelab_core::outside_clients::Kind;
use std::time::{Duration, Instant};

/// Runs the CLI with `args`; (exit code, stdout, stderr).
pub(super) fn run(o: &Outside, cx: &mut VisualTestContext, args: &[&str]) -> (i32, String, String) {
    let dirs = cli::Dirs {
        data: o.data.clone(),
        settings: o.settings.clone(),
        accounts: o.data.join("no-accounts.toml"),
    };
    let cwd = o.rig._home.path().to_path_buf();
    let shown = args.join(" ");
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let worker = std::thread::spawn(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = cli::run(&args, &dirs, &cwd, &mut std::io::empty(), &mut out, &mut err);
        (
            code,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    });
    let deadline = Instant::now() + Duration::from_secs(90);
    while !worker.is_finished() {
        assert!(Instant::now() < deadline, "the CLI never finished: {shown}");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    let answer = worker.join().expect("the CLI thread");
    cx.run_until_parked();
    answer
}

#[gpui::test]
fn the_cli_follows_the_apps_account_rules(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.ws.update(cx, |ws, cx| {
        ws.connect_outside_app("Terminal (skyelab CLI)", Kind::Cli, "work", cx)
            .expect("client made")
    });

    // Not approved yet: exit 3, and the app asks about this client.
    let (code, _, err) = run(&o, cx, &["project", "list", "--account", "work"]);
    assert_eq!(code, cli::exit::WAITING, "{err}");
    let prompt = o.prompt(cx).expect("an approval prompt");
    assert_eq!(prompt.0, id);

    o.approve(&id, cx);
    let work_a = o.rig.work_a.to_string();
    let (code, out, err) = run(&o, cx, &["thread", "start", "--account", "work", "--project", &work_a, "turn"]);
    assert_eq!(code, cli::exit::OK, "{err}");
    let child: i64 = out.trim().parse().unwrap_or_else(|e| panic!("{out:?}: {e}"));
    let store = o.rig.store.clone();
    let mut dir = None;
    super::outside_harness::wait_until(cx, "the agent's env", |_| {
        dir = config_dir_of(&store, child);
        dir.is_some()
    });
    let want = std::fs::canonicalize(o.rig._home.path())
        .expect("home")
        .join(".claude-work");
    assert_eq!(dir.as_deref(), Some(want.to_str().expect("utf-8")));

    // The unbound project: refused by the app's own check, and no row made.
    let unbound = o.rig.unbound.to_string();
    let (code, _, err) = run(&o, cx, &["thread", "start", "--account", "work", "--project", &unbound, "x"]);
    assert_eq!(code, cli::exit::REFUSED, "{err}");
    assert!(err.contains("never picks"), "{err}");
    let rows = store.lock().expect("lock").list_threads(o.rig.unbound).expect("threads");
    assert!(rows.is_empty(), "a thread started in the unbound project");

    let child_arg = child.to_string();
    let (code, _, err) = run(&o, cx, &["thread", "wait", &child_arg, "--account", "work", "--timeout", "60"]);
    assert_eq!(code, cli::exit::OK, "{err}");
    let (code, out, err) = run(&o, cx, &["thread", "show", &child_arg, "--account", "work"]);
    assert_eq!(code, cli::exit::OK, "{err}");
    assert!(out.contains("Turn done."), "{out}");

    let token = std::fs::read_to_string(skyelab_core::outside_clients::token_path(&o.data, &id)).expect("token");
    for args in [["thread", "list", "--account", "work"], ["project", "list", "--account", "work"]] {
        let (code, out, err) = run(&o, cx, &args);
        assert_eq!(code, cli::exit::OK, "{err}");
        assert!(!out.contains(token.trim()) && !err.contains(token.trim()), "the token was printed");
    }

    // Revoke in the app: the next run is refused as revoked.
    o.revoke(&id, cx);
    let (code, _, err) = run(&o, cx, &["thread", "list", "--account", "work"]);
    assert_eq!(code, cli::exit::NOT_CONNECTED, "{err}");
    assert!(err.contains("revoked"), "{err}");
}
