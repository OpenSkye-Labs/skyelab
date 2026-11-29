use skyelab_core::outside_clients::{Kind, snippet};

/// POSIX-ish word splitting: whitespace separates words; '…', "…" and a backslash escape quote.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut any) = (Vec::new(), String::new(), false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                any = true;
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    cur.push(c);
                }
            }
            '"' => {
                any = true;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => cur.extend(chars.next()),
                        c => cur.push(c),
                    }
                }
            }
            '\\' => {
                any = true;
                cur.extend(chars.next());
            }
            c if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[test]
fn a_binary_path_with_a_space_stays_one_word() {
    let bin = "/Users/John Smith/Apps/SkyeLab.app/Contents/MacOS/skyelab";
    let id = "skyc_0123456789abcdef";
    for kind in [Kind::ClaudeCode, Kind::Codex] {
        let line = snippet(kind, "skyelab-work", bin, id);
        let w = words(&line);
        let at = w.iter().position(|x| x == "--").expect("a -- separator");
        assert_eq!(
            &w[at + 1..],
            &[bin.to_owned(), "mcp".into(), "--client".into(), id.into()],
            "SNIPPET SPLITS THE BINARY PATH: {line}"
        );
    }
}
