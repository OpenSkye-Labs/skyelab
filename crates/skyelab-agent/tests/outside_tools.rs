//! Criterion 7: the outside surface lists exactly its nine tools and refuses the in-app-only ones by name.

use serde_json::json;
use skyelab_agent::mcp::outside;

const OUTSIDE: [&str; 9] = [
    "list_projects",
    "list_threads",
    "start_thread",
    "thread_status",
    "read_thread",
    "send_message",
    "wait_thread",
    "interrupt_thread",
    "stop_thread",
];

#[test]
fn outside_clients_get_nine_tools_and_nothing_in_app_only() {
    let listed = outside::list();
    let mut names: Vec<&str> = listed
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    names.sort();
    let mut want = OUTSIDE.to_vec();
    want.sort();
    assert_eq!(names, want);

    for (tool, args) in [
        ("browser_open", json!({"url": "https://example.com"})),
        ("html_render", json!({"html": "<p>x</p>", "title": "x"})),
        ("device_list", json!({})),
        ("list_machines", json!({})),
        ("list_projects", json!({"machine": "desk.example.ts.net"})),
    ] {
        let err = outside::parse(tool, &args).expect_err(tool);
        assert!(
            err.contains("not available to apps outside SkyeLab"),
            "{tool}: {err}"
        );
    }
    let wait = outside::parse("wait_thread", &json!({"thread_id": 1, "timeout_s": 46}));
    assert!(wait.is_err_and(|e| e.contains("45")));
    assert!(outside::parse("wait_thread", &json!({"thread_id": 1, "timeout_s": 45})).is_ok());
    assert!(outside::parse("interrupt_thread", &json!({"thread_id": 1})).is_ok());
    assert!(outside::parse("list_threads", &json!({"project_id": 2})).is_ok());
}
