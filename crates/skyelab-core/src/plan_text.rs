//! A proposed plan's title and file name (T3's `proposedPlanTitle`, `buildProposedPlanMarkdownFilename`).

/// The plan's first ATX heading (`# Add dark mode`), outside fenced code; `None` when it has none.
pub fn title(plan: &str) -> Option<String> {
    let mut fence: Option<&str> = None;
    for line in plan.trim_start_matches('\u{feff}').lines() {
        let t = line.trim_start();
        let indent = line.len() - t.len();
        // Inside a fence until a line opening with the same mark closes it.
        if let Some(mark) = ["```", "~~~"]
            .into_iter()
            .find(|m| indent <= 3 && t.starts_with(m))
        {
            fence = match fence {
                None => Some(mark),
                Some(open) if open == mark => None,
                open => open,
            };
            continue;
        }
        if fence.is_some() || indent > 3 {
            continue;
        }
        let hashes = t.chars().take_while(|&c| c == '#').count();
        let rest = &t[hashes..];
        if (1..=6).contains(&hashes) && (rest.is_empty() || rest.starts_with([' ', '\t'])) {
            // A closing run of #s is not part of the text.
            let text = rest.trim();
            let text = match text.trim_end_matches('#') {
                cut if cut.len() < text.len() && (cut.is_empty() || cut.ends_with([' ', '\t'])) => {
                    cut.trim_end()
                }
                _ => text,
            };
            if !text.is_empty() {
                return Some(text.to_owned());
            }
        }
    }
    None
}

/// The plan's `.md` file name from its title: lower case, words joined by `-` (`add-dark-mode.md`), else `plan.md`.
/// Only `[a-z0-9-]`, so it never names a folder or climbs out of one.
pub fn file_name(plan: &str) -> String {
    let title = title(plan).unwrap_or_default().to_lowercase();
    let mut slug = String::new();
    for c in title.chars().filter(|c| !"`'\".,!?()[]{}".contains(*c)) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    // A long title would make a name the file system refuses.
    let slug: String = slug
        .chars()
        .take(80)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned();
    format!("{}.md", if slug.is_empty() { "plan" } else { &slug })
}

/// The plan without its title heading when that opens it (the card's header shows it), else whole.
pub fn without_title(plan: &str) -> &str {
    let Some(t) = title(plan) else {
        return plan;
    };
    let start = plan
        .trim_start_matches('\u{feff}')
        .trim_start_matches(['\n', '\r']);
    let (first, rest) = start.split_once('\n').unwrap_or((start, ""));
    match title(first) {
        Some(f) if f == t => rest.trim_start_matches(['\n', '\r']),
        _ => plan,
    }
}

/// The plan as a file holds it: one trailing newline.
pub fn for_file(plan: &str) -> String {
    format!("{}\n", plan.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_the_first_heading() {
        assert_eq!(
            title("Intro\n\n## Add dark mode ##\n# Later"),
            Some("Add dark mode".into())
        );
        assert_eq!(title("\u{feff}# C# support"), Some("C# support".into()));
        assert_eq!(title("```\n# not this\n```\n# This"), Some("This".into()));
        assert_eq!(title("    # indented code\nno heading"), None);
        assert_eq!(title("#hashtag\n#\n"), None);
        assert_eq!(title(""), None);
    }

    #[test]
    fn the_file_name_comes_from_the_title() {
        assert_eq!(file_name("# Add dark mode (v2)!"), "add-dark-mode-v2.md");
        assert_eq!(file_name("# ../../etc/passwd"), "etc-passwd.md");
        assert_eq!(file_name("no heading"), "plan.md");
        assert_eq!(file_name("# ???"), "plan.md");
        assert_eq!(file_name("# Ünïcode only"), "n-code-only.md");
        assert!(file_name(&format!("# {}", "a ".repeat(200))).len() <= 83);
    }

    #[test]
    fn the_body_drops_only_an_opening_title() {
        assert_eq!(without_title("# Plan A\n\n1. Do it"), "1. Do it");
        assert_eq!(without_title("Intro\n# Plan A"), "Intro\n# Plan A");
        assert_eq!(without_title("No heading"), "No heading");
        assert_eq!(without_title("# Only"), "");
        assert_eq!(
            without_title("    # code\n# code"),
            "    # code\n# code",
            "indented code stays"
        );
    }

    #[test]
    fn the_file_ends_in_one_newline() {
        assert_eq!(for_file("# P\n\n\n"), "# P\n");
    }
}
