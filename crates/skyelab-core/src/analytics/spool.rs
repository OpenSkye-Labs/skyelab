//! The install id and the crash spool, both small files in the app's data dir.

use super::{CRATES, Code, Crash, Event};
use std::io;
use std::path::Path;

/// The crash waiting for the next launch.
pub const SPOOL: &str = "analytics-crash.json";
const ID_FILE: &str = "analytics-id";
const SPOOL_MAX: u64 = 4096;

/// A panic at `file:line` on `thread` as a crash event. Only a location under `crates/<one of CRATES>/src/` names its
/// crate and module; anything else (a dependency, the standard library, an absolute path) is `crate: other`.
pub fn crash_event(file: &str, line: u32, thread: Option<&str>) -> Event {
    let own = file.replace('\\', "/");
    let place = own.strip_prefix("crates/").and_then(|rest| {
        let (krate, path) = rest.split_once("/src/")?;
        let krate = CRATES.iter().find(|c| **c == krate && **c != "other")?;
        let module = path.strip_suffix(".rs")?.replace('/', "::");
        let module = module.strip_suffix("::mod").unwrap_or(&module);
        Some((*krate, Code::new(module)))
    });
    let (krate, module) = place.unwrap_or(("other", None));
    let thread = match thread {
        None => Code::new("unnamed"),
        Some(t) => Code::new(t).or_else(|| Code::new("other")),
    };
    Event::Crash(Crash {
        krate,
        module,
        line,
        thread: thread.expect("fixed codes are valid"),
    })
}

/// Writes `event` (a crash) as the spool, replacing any older one.
pub fn write_spool(dir: &Path, event: &Event) -> io::Result<()> {
    let Event::Crash(c) = event else {
        return Err(io::Error::other("only a crash is spooled"));
    };
    let body = serde_json::json!({
        "crate": c.krate,
        "module": c.module.as_ref().map(Code::as_str),
        "line": c.line,
        "thread": c.thread.as_str(),
    });
    std::fs::create_dir_all(dir)?;
    let path = dir.join(SPOOL);
    // Replaced, not written through: a link left at the path is never followed.
    let _ = std::fs::remove_file(&path);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, body.to_string().as_bytes()))
}

/// The spooled crash, once: the file is removed whatever it held. A file that is too big, not JSON, or holds a
/// value outside the allowlist gives `None`.
pub fn take_spool(dir: &Path) -> Option<Event> {
    use std::io::Read as _;
    let path = dir.join(SPOOL);
    // A plain file only (never a link or a FIFO, which would hang the launch), read at most one byte past the cap.
    let plain = std::fs::symlink_metadata(&path).ok()?.file_type().is_file();
    let mut text = String::new();
    let read = plain
        && std::fs::File::open(&path)
            .and_then(|f| f.take(SPOOL_MAX + 1).read_to_string(&mut text))
            .is_ok_and(|n| n as u64 <= SPOOL_MAX);
    let _ = std::fs::remove_file(&path);
    if !read {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let krate = CRATES.iter().find(|c| Some(**c) == v["crate"].as_str())?;
    let module = match &v["module"] {
        serde_json::Value::Null => None,
        m => Some(Code::new(m.as_str()?)?),
    };
    Some(Event::Crash(Crash {
        krate,
        module,
        line: u32::try_from(v["line"].as_u64()?).ok()?,
        thread: Code::new(v["thread"].as_str()?)?,
    }))
}

/// This install's random id (a UUID v4) in `dir`, made on first use; the bool says whether it was just made.
pub fn install_id(dir: &Path) -> io::Result<(String, bool)> {
    let path = dir.join(ID_FILE);
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(id) = uuid::Uuid::parse_str(text.trim())
        && id.get_version() == Some(uuid::Version::Random)
    {
        return Ok((id.hyphenated().to_string(), false));
    }
    let id = uuid::Uuid::new_v4().hyphenated().to_string();
    std::fs::create_dir_all(dir)?;
    std::fs::write(&path, &id)?;
    Ok((id, true))
}
