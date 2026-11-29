//! Frozen expectations: values a reference engine produced (gpui-component / gpui-base 0.11, which stage 8j removes),
//! kept as files so our kit is still held to them once the reference is gone. One file per test and OS:
//! `<crate>/tests/frozen/<os>/<test>.txt`, one `key<TAB>value` line per case, both escaped (`escape_debug`).
//!
//! A test opens its record, checks each case, and finishes: a changed value, a key the file lacks and a line no check
//! read all fail, so a case dropped from a test fails instead of leaving a stale line. A missing file fails too, naming
//! the OS: every OS keeps its own, captured where that OS runs, since some values come from `cfg!(target_os)` code.
//!
//! Known limits: a test that stops opening one of its records (`<test>#3.txt`) isn't caught, and `ITERATIONS` above 1
//! (several gpui seeds on one thread) numbers the second run's records on.
//!
//! `SKYELAB_FREEZE=write` rewrites the files of the tests it runs instead of checking them. Use it only when a change
//! means to move these numbers; the diff of the files then shows in review.

use std::cell::Cell;
use std::fmt::Display;
use std::path::{Path, PathBuf};

const HEADER: &str = "# @generated frozen test record; DO NOT EDIT (SKYELAB_FREEZE=write rewrites it, see \
     ui::test_support::frozen)";

thread_local!(static OPENED: Cell<usize> = const { Cell::new(0) });

/// The running test's name (libtest and nextest name the test thread after the test), with `::` as `.`.
pub fn test_name() -> String {
    std::thread::current()
        .name()
        .filter(|n| *n != "main")
        .expect("a frozen record is opened from a #[test] or #[gpui::test] thread")
        .replace("::", ".")
}

/// Whether this run writes records instead of checking them.
pub fn writing() -> bool {
    std::env::var("SKYELAB_FREEZE").is_ok_and(|v| v == "write")
}

pub struct Record {
    path: PathBuf,
    lines: Vec<(String, String)>,
    read: Vec<bool>,
    write: bool,
    done: bool,
}

impl Record {
    /// The running test's record in `crate_dir` (pass `env!("CARGO_MANIFEST_DIR")`). A test that opens several gets
    /// `<test>.txt`, `<test>#2.txt`, … in the order it opens them.
    pub fn for_test(crate_dir: &str) -> Self {
        let n = OPENED.with(|o| {
            o.set(o.get() + 1);
            o.get()
        });
        let name = test_name();
        let name = if n == 1 { name } else { format!("{name}#{n}") };
        Self::open(crate_dir, &name)
    }

    /// The record `name` in `crate_dir`, for this OS.
    pub fn open(crate_dir: &str, name: &str) -> Self {
        let path = Path::new(crate_dir)
            .join("tests/frozen")
            .join(std::env::consts::OS)
            .join(format!("{name}.txt"));
        Self::at(path, writing())
    }

    fn at(path: PathBuf, write: bool) -> Self {
        let lines = if write {
            Vec::new()
        } else {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                panic!(
                    "no {} record at {} ({e}): capture it with SKYELAB_FREEZE=write on {0}",
                    std::env::consts::OS,
                    path.display()
                )
            });
            parse(&text, &path)
        };
        Self {
            read: vec![false; lines.len()],
            path,
            lines,
            write,
            done: false,
        }
    }

    /// Checks (or records) one case: the first unread line named `key` must hold `value`.
    pub fn check(&mut self, key: impl Display, value: impl AsRef<str>) {
        let key = escape(&key.to_string());
        let full = escape(value.as_ref());
        let value = stored(&full);
        if self.write {
            self.lines.push((key, value));
            self.read.push(true);
            return;
        }
        let want = self.take(&key);
        assert!(
            want == value,
            "{}: `{key}` changed\n  recorded: {want}\n  now:      {full}",
            self.path.display()
        );
    }

    /// Reads the first unread line named `key` (failing when there is none) and marks it read.
    fn take(&mut self, key: &str) -> String {
        let at = self
            .lines
            .iter()
            .zip(&self.read)
            .position(|((k, _), read)| *k == key && !read)
            .unwrap_or_else(|| panic!("{}: no unread line `{key}`", self.path.display()));
        self.read[at] = true;
        self.lines[at].1.clone()
    }

    /// Like [`Self::check`], for values whose numbers may differ by up to `tolerance` (a recorded `Debug` of floats
    /// against ours within the old assert's tolerance): everything but the numbers must match exactly.
    pub fn check_close(&mut self, key: impl Display, value: impl AsRef<str>, tolerance: f64) {
        let key = escape(&key.to_string());
        let full = escape(value.as_ref());
        // A longer value is stored as its hash, whose numbers can't be compared.
        assert!(
            full.len() <= LONGEST,
            "{}: `{key}` is {} bytes, longer than check_close can keep ({LONGEST}); split it into shorter keys",
            self.path.display(),
            full.len()
        );
        if self.write {
            self.lines.push((key, full));
            self.read.push(true);
            return;
        }
        let want = self.take(&key);
        let (want_text, want_nums) = numbers(&want);
        let (now_text, now_nums) = numbers(&full);
        let close = want_text == now_text
            && want_nums.len() == now_nums.len()
            && want_nums
                .iter()
                .zip(&now_nums)
                .all(|(w, n)| (w - n).abs() <= tolerance);
        assert!(
            close,
            "{}: `{key}` changed beyond {tolerance}\n  recorded: {want}\n  now:      {full}",
            self.path.display()
        );
    }

    /// The numbers recorded under `key`: an input the reference chose (where its layout put a mouse press), so ours
    /// replays it. A write run records `ours()` instead.
    pub fn replay(&mut self, key: impl Display, ours: impl FnOnce() -> String) -> Vec<f64> {
        let key = escape(&key.to_string());
        let value = if self.write {
            let value = escape(&ours());
            self.lines.push((key, stored(&value)));
            self.read.push(true);
            value
        } else {
            self.take(&key)
        };
        numbers(&value).1
    }

    /// For a recorded upper bound (a render count theirs needed): ours must be at most the recorded number.
    pub fn check_at_most(&mut self, key: impl Display, value: u64) {
        let key = escape(&key.to_string());
        if self.write {
            self.lines.push((key, value.to_string()));
            self.read.push(true);
            return;
        }
        let want = self.take(&key);
        let bound: u64 = want
            .parse()
            .unwrap_or_else(|_| panic!("{}: `{key}` holds no count: {want}", self.path.display()));
        assert!(
            value <= bound,
            "{}: `{key}` is {value}, more than the recorded {bound}",
            self.path.display()
        );
    }

    /// Checks that every recorded line was read (or writes the file). Dropping a record finishes it too, unless the
    /// test is already failing.
    pub fn finish(mut self) {
        self.close();
    }

    fn close(&mut self) {
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        if self.write {
            let mut text = String::from(HEADER);
            text.push('\n');
            for (k, v) in &self.lines {
                text.push_str(&format!("{k}\t{v}\n"));
            }
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir).expect("the record's folder can be made");
            }
            std::fs::write(&self.path, text).expect("the record can be written");
            return;
        }
        let unread: Vec<&str> = self
            .lines
            .iter()
            .zip(&self.read)
            .filter(|(_, read)| !**read)
            .map(|((k, _), _)| k.as_str())
            .collect();
        assert!(
            unread.is_empty(),
            "{}: {} recorded cases were never checked: {unread:?}",
            self.path.display(),
            unread.len()
        );
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.close();
        }
    }
}

fn escape(s: &str) -> String {
    s.escape_debug().to_string()
}

/// Longer values are kept as their length and an FNV-1a hash, so a record of a whole editor's text per step stays
/// small; a mismatch still prints the value we got.
const LONGEST: usize = 160;

fn stored(value: &str) -> String {
    if value.len() <= LONGEST {
        return value.to_string();
    }
    let hash = value.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#fnv1a64:{hash:016x} len:{}", value.len())
}

/// The text with every number replaced by `#`, and the numbers.
fn numbers(s: &str) -> (String, Vec<f64>) {
    let mut text = String::new();
    let mut nums = Vec::new();
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let starts = c.is_ascii_digit()
            || (c == '-' && chars.peek().is_some_and(|(_, d)| d.is_ascii_digit()));
        if !starts {
            text.push(c);
            continue;
        }
        let mut end = i + c.len_utf8();
        while let Some(&(j, d)) = chars.peek() {
            // An exponent only when a digit (or a sign and a digit) follows the `e`: `2em` is 2 then `em`.
            let exponent = d == 'e' && {
                let rest = &s[j + 1..];
                rest.starts_with(|c: char| c.is_ascii_digit())
                    || (rest.starts_with(['-', '+'])
                        && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
            };
            if d.is_ascii_digit()
                || d == '.'
                || exponent
                || (matches!(d, '-' | '+') && s[..j].ends_with('e'))
            {
                end = j + d.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        match s[i..end].parse::<f64>() {
            Ok(n) => {
                text.push('#');
                nums.push(n);
            }
            Err(_) => text.push_str(&s[i..end]),
        }
    }
    (text, nums)
}

fn parse(text: &str, path: &Path) -> Vec<(String, String)> {
    // Only the header is a comment, so a key may start with `#`.
    text.lines()
        .enumerate()
        .filter(|(i, l)| !(*i == 0 && l.starts_with("# @generated")) && !l.is_empty())
        .map(|(_, l)| l)
        .map(|l| {
            let (k, v) = l
                .split_once('\t')
                .unwrap_or_else(|| panic!("{}: a line without a tab: {l}", path.display()));
            (k.to_string(), v.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("a temp dir")
    }

    fn write(dir: &Path, name: &str, body: &str) {
        let path = dir
            .join("tests/frozen")
            .join(std::env::consts::OS)
            .join(format!("{name}.txt"));
        std::fs::create_dir_all(path.parent().expect("has a parent")).expect("mkdir");
        std::fs::write(path, format!("{HEADER}\n{body}")).expect("write");
    }

    /// Opened for checking whatever `SKYELAB_FREEZE` says, so these tests also pass in a write run.
    fn open(dir: &Path, name: &str) -> Record {
        let path = dir
            .join("tests/frozen")
            .join(std::env::consts::OS)
            .join(format!("{name}.txt"));
        Record::at(path, false)
    }

    fn fails(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
        let err = std::panic::catch_unwind(f).expect_err("it fails");
        err.downcast_ref::<String>()
            .cloned()
            .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    #[test]
    fn matching_cases_pass_and_values_are_escaped() {
        let d = dir();
        write(d.path(), "t", "a\t1\nmulti\\nline\tx\\ty\n");
        let mut r = open(d.path(), "t");
        r.check("a", "1");
        r.check("multi\nline", "x\ty");
        r.finish();
    }

    #[test]
    fn a_changed_value_a_missing_key_and_an_unread_line_fail() {
        let d = dir();
        write(d.path(), "t", "a\t1\nb\t2\n");
        let p = d.path().to_path_buf();
        assert!(fails(move || open(&p, "t").check("a", "9")).contains("changed"));
        let p = d.path().to_path_buf();
        assert!(fails(move || open(&p, "t").check("c", "1")).contains("no unread line"));
        let p = d.path().to_path_buf();
        assert!(
            fails(move || {
                let mut r = open(&p, "t");
                r.check("a", "1");
                r.finish();
            })
            .contains("never checked")
        );
    }

    #[test]
    fn a_missing_file_fails_naming_the_os() {
        let d = dir();
        let p = d.path().to_path_buf();
        assert!(fails(move || drop(open(&p, "absent"))).contains(std::env::consts::OS));
    }

    #[test]
    fn a_long_value_is_kept_as_its_hash_and_still_checked() {
        let d = dir();
        let long = "x".repeat(LONGEST + 1);
        let path = d
            .path()
            .join("tests/frozen")
            .join(std::env::consts::OS)
            .join("h.txt");
        let mut r = Record::at(path.clone(), true);
        r.check("k", &long);
        r.finish();
        let text = std::fs::read_to_string(&path).expect("written");
        assert!(text.contains("#fnv1a64:") && !text.contains(&long));
        let mut r = open(d.path(), "h");
        r.check("k", &long);
        r.finish();
        let p = d.path().to_path_buf();
        let other = "y".repeat(LONGEST + 1);
        assert!(fails(move || open(&p, "h").check("k", &other)).contains("changed"));
    }

    #[test]
    fn close_numbers_and_upper_bounds() {
        let d = dir();
        write(d.path(), "c", "p\tPoint { x: 1.25, y: -3.0 }\nn\t7\n");
        let mut r = open(d.path(), "c");
        r.check_close("p", "Point { x: 1.2500004, y: -3.0 }", 1e-4);
        r.check_at_most("n", 6);
        r.finish();
        let p = d.path().to_path_buf();
        assert!(
            fails(move || open(&p, "c").check_close("p", "Point { x: 1.3, y: -3.0 }", 1e-4))
                .contains("beyond")
        );
        let p = d.path().to_path_buf();
        assert!(
            fails(move || open(&p, "c").check_close("p", "Size { x: 1.25, y: -3.0 }", 1e-4))
                .contains("beyond")
        );
        let p = d.path().to_path_buf();
        assert!(
            fails(move || {
                let mut r = open(&p, "c");
                r.check_close("p", "Point { x: 1.25, y: -3.0 }", 0.);
                r.check_at_most("n", 8);
            })
            .contains("more than")
        );
    }

    #[test]
    fn edge_keys_and_numbers() {
        let d = dir();
        write(d.path(), "e", "#heading\t1\nw\t2em 1e-3\n");
        let mut r = open(d.path(), "e");
        r.check("#heading", "1");
        r.check_close("w", "2em 0.0011", 1e-3);
        r.finish();
        let p = d.path().to_path_buf();
        assert!(fails(move || open(&p, "e").check_close("w", "3em 1e-3", 1e-3)).contains("beyond"));
        let p = d.path().to_path_buf();
        let long = "1 ".repeat(LONGEST);
        assert!(fails(move || open(&p, "e").check_close("w", long, 1.)).contains("split it"));
    }

    #[test]
    fn repeated_keys_are_read_in_order() {
        let d = dir();
        write(d.path(), "t", "step\t1\nstep\t2\n");
        let mut r = open(d.path(), "t");
        r.check("step", "1");
        r.check("step", "2");
        r.finish();
    }

    #[test]
    fn write_mode_round_trips() {
        let d = dir();
        let path = d
            .path()
            .join("tests/frozen")
            .join(std::env::consts::OS)
            .join("w.txt");
        let mut r = Record::at(path, true);
        r.check("k", "v\nw");
        r.check("k", "2");
        r.finish();
        let mut r = open(d.path(), "w");
        r.check("k", "v\nw");
        r.check("k", "2");
        r.finish();
    }
}
