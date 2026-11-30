//! T3 Code's projects and threads, read from its own state dir so they can become SkyeLab projects and threads.
//!
//! Read only, and T3's folder is left as it was: while T3 runs (its `-wal` and `-shm` exist) the live database is
//! opened `mode=ro` (never `immutable`, which would miss the WAL); once T3 has quit, a `mode=ro` open would leave new
//! `-wal`/`-shm` files behind, so the database (and a `-wal` a crash left) is copied into a private scratch dir and
//! the copy is read, then deleted. T3's schema is its own and changes: tables and columns are probed first, an
//! unknown shape is refused, and rows that don't decode are skipped and counted.
//!
//! [`plan`] then decides, per folder, the account to suggest (the one whose config dir ran the threads, never a
//! default) and, per thread, whether it can continue there or comes in as read-only history.

#[path = "import_t3_db.rs"]
mod db;
#[path = "import_t3_legacy.rs"]
mod legacy;
#[path = "import_t3_plan.rs"]
mod plan;
pub use plan::{ProjectPlan, ThreadPlan, entries, plan};

use anyhow::{Context as _, Result, bail};
use db::read_conn;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use skyelab_core::Provider;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The most threads read from one T3 database; the rest are counted as skipped.
pub const MAX_THREADS: usize = 20_000;
/// The most messages read over all threads.
pub const MAX_MESSAGES: usize = 300_000;
/// The most projects read; the rest are counted as skipped.
pub const MAX_PROJECTS: usize = 2_000;
/// The most scripts read per project.
const MAX_SCRIPTS: usize = 50;
/// A message's text past this is cut.
const MAX_TEXT: usize = 256 << 10;
/// Titles past this many characters are cut.
const MAX_TITLE: usize = 200;
/// The most of `settings.json` read.
const MAX_SETTINGS: u64 = 4 << 20;
/// How long a read waits on T3's own writes.
const BUSY: Duration = Duration::from_secs(2);
/// The scratch copies' name prefix, swept by [`sweep`].
const COPY_PREFIX: &str = "t3-import-";

/// What T3 Code holds.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub projects: Vec<Project>,
    pub instances: Vec<Instance>,
    /// Rows that didn't decode, or were over the limits.
    pub skipped_rows: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// T3's own id; its threads name it.
    pub id: String,
    pub title: String,
    pub root: PathBuf,
    pub archived: bool,
    pub scripts: Vec<Script>,
    pub threads: Vec<Thread>,
}

/// A project script (T3's `ProjectScript`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub name: String,
    pub command: String,
    /// T3's `runOnWorktreeCreate`.
    pub setup: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Thread {
    pub id: String,
    pub title: String,
    pub created_ms: i64,
    pub updated_ms: i64,
    pub archived: bool,
    /// The T3 provider instance it ran on (`claudeAgent`, `codex`, or a named one from settings.json).
    pub instance: Option<String>,
    /// The agent's own session (Claude) or thread (Codex) id.
    pub native_id: Option<String>,
    /// Its T3 worktree when it had one, else the project's folder.
    pub cwd: PathBuf,
    /// Read from T3's older (v1) tables: no instance or session is known.
    pub legacy: bool,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub user: bool,
    pub text: String,
    pub at_ms: i64,
    /// Attachments T3 kept for it; they are not imported.
    pub attachments: usize,
}

/// A T3 provider instance: its provider and config dir. Nothing else from settings.json is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub id: String,
    pub provider: Option<Provider>,
    /// `config.homePath` as written (trimmed; `~` is expanded when planning); `None` is the provider's default dir.
    pub home: Option<PathBuf>,
    /// Its `environment` sets the config dir (`CLAUDE_CONFIG_DIR` / `CODEX_HOME`). That value is never read, so the
    /// dir is unknown and the instance matches no account.
    pub dir_from_env: bool,
}

/// T3's state dir: `$T3CODE_HOME/userdata`, else `<home>/.t3/userdata`, on every OS.
pub fn state_dir(home: &Path, t3code_home: Option<&Path>) -> PathBuf {
    t3code_home
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| home.join(".t3"), Path::to_path_buf)
        .join("userdata")
}

/// Removes scratch copies an earlier import left in `scratch` (a crash before its cleanup ran).
pub fn sweep(scratch: &Path) {
    let Ok(entries) = std::fs::read_dir(scratch) else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name().to_string_lossy().starts_with(COPY_PREFIX) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Reads T3's projects and threads from `state` (its `userdata` dir). A copy, when one is needed, goes in a private
/// dir under `scratch` and is deleted before this returns, error or not.
pub fn read(state: &Path, scratch: &Path) -> Result<Snapshot> {
    if migrating(state) {
        bail!("T3 Code is migrating its data. Try again once T3 Code has finished starting.");
    }
    let db = state.join("statev2.sqlite");
    if !db.is_file() {
        bail!("No T3 Code data was found.");
    }
    let instances = instances(&state.join("settings.json"))?;
    let wal = sidecar(&db, "-wal");
    if sidecar(&db, "-journal").exists() {
        bail!("T3 Code is busy writing its data. Try again in a moment.");
    }
    let mut snap = if wal.exists() && sidecar(&db, "-shm").exists() {
        let conn = Connection::open_with_flags(
            format!("file:{}?mode=ro", uri_path(&db)),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .context("opening T3 Code's data")?;
        read_conn(&conn)?
    } else {
        let copy = copy_db(&db, scratch)?;
        let conn = Connection::open(copy.path().join("statev2.sqlite"))
            .context("opening the copy of T3 Code's data")?;
        let out = read_conn(&conn);
        drop(conn);
        drop(copy); // deleted here, whatever `out` is
        out?
    };
    snap.instances = instances;
    Ok(snap)
}

fn sidecar(db: &Path, suffix: &str) -> PathBuf {
    let mut s = db.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// SQLite's URI form of a path: `%`, `?` and `#` escaped, `\` as `/`.
fn uri_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3f"),
            '#' => out.push_str("%23"),
            c => out.push(c),
        }
    }
    if out.starts_with('/') {
        out
    } else {
        format!("/{out}")
    }
}

/// T3 is copying its v1 database into v2 (`.v2-import-<pid>-…` dirs).
fn migrating(state: &Path) -> bool {
    std::fs::read_dir(state).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".v2-import-"))
    })
}

/// The size and change time of `p`, to tell whether it moved while it was copied.
fn stamp(p: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Copies the database (and a `-wal` left behind) into a new private dir under `scratch`; retried while T3 changes
/// them under the copy.
fn copy_db(db: &Path, scratch: &Path) -> Result<tempfile::TempDir> {
    private_dir(scratch)?;
    let wal = sidecar(db, "-wal");
    for _ in 0..3 {
        let before = (stamp(db), stamp(&wal));
        let dir = tempfile::Builder::new()
            .prefix(COPY_PREFIX)
            .tempdir_in(scratch)
            .context("making a private copy dir")?;
        private_dir(dir.path())?;
        copy_private(db, &dir.path().join("statev2.sqlite"))?;
        if before.1.is_some() {
            copy_private(&wal, &dir.path().join("statev2.sqlite-wal"))?;
        }
        if (stamp(db), stamp(&wal)) == before {
            return Ok(dir);
        }
    }
    bail!("T3 Code is busy writing its data. Try again in a moment.")
}

/// Creates `dir` (and its parents) readable by this user only.
fn private_dir(dir: &Path) -> Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).context("making a private dir")?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .context("making the copy dir private")?;
    Ok(())
}

fn copy_private(from: &Path, to: &Path) -> Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut out = opts.open(to).context("making the copy")?;
    let mut src = std::fs::File::open(from).context("reading T3 Code's data")?;
    std::io::copy(&mut src, &mut out).context("copying T3 Code's data")?;
    Ok(())
}

/// The provider instances in settings.json: driver and config dir only. No file means none; a file that can't be read
/// whole is refused, since a lost `homePath` would point an instance at the default dir.
fn instances(path: &Path) -> Result<Vec<Instance>> {
    let file = match std::fs::File::open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        file => file.context("reading T3 Code's settings.json")?,
    };
    let mut text = String::new();
    file.take(MAX_SETTINGS + 1)
        .read_to_string(&mut text)
        .context("reading T3 Code's settings.json")?;
    if text.len() as u64 > MAX_SETTINGS {
        bail!("T3 Code's settings.json is too large to read.");
    }
    let v: Value =
        serde_json::from_str(&text).context("T3 Code's settings.json isn't valid JSON")?;
    let Value::Object(map) = &v["providerInstances"] else {
        return Ok(Vec::new());
    };
    const DIR_VARS: [&str; 2] = ["CLAUDE_CONFIG_DIR", "CODEX_HOME"];
    Ok(map
        .iter()
        .map(|(id, v)| Instance {
            id: id.clone(),
            provider: v["driver"].as_str().and_then(driver),
            home: v["config"]["homePath"]
                .as_str()
                .map(str::trim)
                .filter(|h| !h.is_empty())
                .map(PathBuf::from),
            dir_from_env: v["environment"].as_array().is_some_and(|env| {
                env.iter()
                    .any(|e| e["name"].as_str().is_some_and(|n| DIR_VARS.contains(&n)))
            }),
        })
        .collect())
}

fn driver(d: &str) -> Option<Provider> {
    match d {
        "claudeAgent" => Some(Provider::Claude),
        "codex" => Some(Provider::Codex),
        "cursor" => Some(Provider::Cursor),
        "antigravity" => Some(Provider::Antigravity),
        _ => None,
    }
}
