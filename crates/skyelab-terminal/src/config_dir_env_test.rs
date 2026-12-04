//! A terminal's child never inherits the parent's `CLAUDE_CONFIG_DIR`.

use super::*;

#[test]
fn child_env_never_inherits_the_parents_config_dir() {
    for windows in [false, true] {
        config_dir_case(windows);
    }
}

fn config_dir_case(windows: bool) {
    let cmd = || Some(("prog".to_string(), vec!["a".to_string()]));
    let parent = [CLAUDE_CONFIG_DIR.to_string()];
    let (program, args, env) = launch(cmd(), HashMap::new(), &parent, windows);
    assert_eq!(env["TERM"], "xterm-256color");
    if windows {
        assert_eq!(
            (program.as_str(), args.as_slice()),
            ("prog", &["a".to_string()][..])
        );
        assert_eq!(env.get(CLAUDE_CONFIG_DIR).map(String::as_str), Some(""));
    } else {
        assert_eq!(program, "/usr/bin/env");
        assert_eq!(args[..2], ["-u", CLAUDE_CONFIG_DIR]);
        assert_eq!(args[args.len() - 3..], ["--", "prog", "a"]);
        assert!(!env.contains_key(CLAUDE_CONFIG_DIR));
    }

    let account = HashMap::from([(CLAUDE_CONFIG_DIR.to_string(), "/acct".to_string())]);
    let (_, args, env) = launch(cmd(), account, &parent, windows);
    assert!(!args.iter().any(|a| a == CLAUDE_CONFIG_DIR), "{args:?}");
    assert_eq!(env[CLAUDE_CONFIG_DIR], "/acct");
}
