//! The Preview tab's save (docs/decisions/files.md). The thread's folder belongs to the agent too: it can plant a
//! symlink where a temp file would go and swap a folder of the path for a symlink while the save runs. On Unix every
//! folder below the root is opened without following links, and the temp file is created (exclusively, with a random
//! name, owner-only) and renamed relative to that folder handle, so neither can redirect the write.

use super::inside;
use anyhow::{Context as _, Result};
use std::path::Path;

/// What [`save_text`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    Written,
    /// The file on disk is no longer what was loaded (an agent or git wrote it): nothing was written.
    Changed,
}

/// The file `path` of `root` no longer holds exactly `base` (or is gone, or isn't a file): the Preview tab's
/// "Changed on disk" check.
pub fn changed_on_disk(root: &Path, path: &Path, base: &str) -> bool {
    let Some(full) = inside(root, path) else {
        return true;
    };
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    // A FIFO put where the file was would block the open until a writer comes.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(
        &mut open,
        rustix::fs::OFlags::NONBLOCK.bits() as i32,
    );
    let Ok(file) = open.open(full) else {
        return true;
    };
    !file.metadata().is_ok_and(|m| m.is_file()) || !holds(file, base.as_bytes()).unwrap_or(false)
}

/// `file` holds exactly `base`, read no further than one byte past it (an agent can swap in a huge file).
fn holds(file: std::fs::File, base: &[u8]) -> std::io::Result<bool> {
    let mut now = Vec::with_capacity(base.len() + 1);
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, base.len() as u64 + 1),
        &mut now,
    )?;
    Ok(now == base)
}

const NOT_INSIDE: &str = "Not a file in this thread's folder.";

/// Writes `text` over the file `path` of `root` (relative, or absolute under it), through a temp file and a rename,
/// keeping its permissions. Refused unless it resolves to an existing file inside `root` ([`inside`]: `..`, foreign
/// roots and symlinks pointing out are refused). With `base` (the text loaded), a file that no longer holds exactly
/// that is left alone and [`Saved::Changed`] comes back; `None` overwrites.
pub fn save_text(root: &Path, path: &Path, text: &str, base: Option<&str>) -> Result<Saved> {
    let full = inside(root, path).context(NOT_INSIDE)?;
    let root = root.canonicalize().context(NOT_INSIDE)?;
    let rel = full.strip_prefix(&root).context(NOT_INSIDE)?;
    imp::save(&root, rel, text.as_bytes(), base.map(str::as_bytes))
}

/// What [`create_text`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Created {
    Written,
    /// A file is already there: nothing was written (ask, then [`replace_text`] over it).
    Exists,
}

/// Writes `text` to a new file `path` of `root` (relative, or absolute under it); its folder must already be inside
/// `root` ([`inside`]). A file already at `path` is left alone and [`Created::Exists`] comes back; a link or anything
/// else there is an error, so it is never offered for [`replace_text`].
pub fn create_text(root: &Path, path: &Path, text: &str) -> Result<Created> {
    let name = path.file_name().context(NOT_INSIDE)?;
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    let dir = inside(root, parent.unwrap_or(Path::new("."))).context(NOT_INSIDE)?;
    let root = root.canonicalize().context(NOT_INSIDE)?;
    let rel = dir.strip_prefix(&root).context(NOT_INSIDE)?.join(name);
    imp::create(&root, &rel, text.as_bytes())
}

/// Writes `text` over the regular file `path` of `root`, a path below it with no `..`. Unlike [`save_text`] it never
/// resolves links: a link at `path` (or in a folder of it) is refused, so a planted `plan.md -> .git/config` can't
/// redirect what the user agreed to replace.
pub fn replace_text(root: &Path, path: &Path, text: &str) -> Result<()> {
    if !path
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        anyhow::bail!(NOT_INSIDE);
    }
    let root = root.canonicalize().context(NOT_INSIDE)?;
    imp::save(&root, path, text.as_bytes(), None).map(|_| ())
}

#[cfg(unix)]
mod imp {
    use super::{Created, NOT_INSIDE, Saved, holds};
    use anyhow::{Context as _, Result, bail};
    use rustix::fd::OwnedFd;
    use rustix::fs::{AtFlags, Mode, OFlags};
    use std::io::Write as _;
    use std::path::{Component, Path};

    const DIR: OFlags = OFlags::DIRECTORY
        .union(OFlags::RDONLY)
        .union(OFlags::CLOEXEC);

    /// `rel`'s folder, each step below `root` opened without following a link.
    fn open_parent(root: &Path, rel: &Path) -> Result<OwnedFd> {
        let mut dir = rustix::fs::open(root, DIR, Mode::empty()).context(NOT_INSIDE)?;
        for c in rel.parent().into_iter().flat_map(Path::components) {
            let Component::Normal(name) = c else {
                bail!(NOT_INSIDE)
            };
            dir = rustix::fs::openat(&dir, name, DIR | OFlags::NOFOLLOW, Mode::empty())
                .context(NOT_INSIDE)?;
        }
        Ok(dir)
    }

    pub(super) fn create(root: &Path, rel: &Path, bytes: &[u8]) -> Result<Created> {
        let name = rel.file_name().context(NOT_INSIDE)?;
        let dir = open_parent(root, rel)?;
        // EXCL with NOFOLLOW: a link planted at the name is "there", never followed.
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let fd = match rustix::fs::openat(&dir, name, flags, Mode::from_raw_mode(0o644)) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::EXIST) => {
                let st = rustix::fs::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW)
                    .context("Can't save this file.")?;
                if !rustix::fs::FileType::from_raw_mode(st.st_mode).is_file() {
                    bail!("Something other than a file is already there.");
                }
                return Ok(Created::Exists);
            }
            Err(e) => return Err(e).context("Can't save this file."),
        };
        let mut out = std::fs::File::from(fd);
        if let Err(e) = out.write_all(bytes).and_then(|()| out.sync_all()) {
            // A half-written file would read as "already there" next time.
            let _ = rustix::fs::unlinkat(&dir, name, AtFlags::empty());
            return Err(e).context("Can't save this file.");
        }
        Ok(Created::Written)
    }

    pub(super) fn save(
        root: &Path,
        rel: &Path,
        bytes: &[u8],
        base: Option<&[u8]>,
    ) -> Result<Saved> {
        let name = rel.file_name().context(NOT_INSIDE)?;
        let dir = open_parent(root, rel)?;
        let file = rustix::fs::openat(
            &dir,
            name,
            // NONBLOCK: a FIFO there would block the open; fstat below refuses it.
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .context(NOT_INSIDE)?;
        let stat = rustix::fs::fstat(&file).context("Can't read this file.")?;
        if !rustix::fs::FileType::from_raw_mode(stat.st_mode).is_file() {
            bail!("Not a file.");
        }
        if let Some(base) = base
            && !holds(std::fs::File::from(file), base).context("Can't read this file.")?
        {
            return Ok(Saved::Changed);
        }
        let (tmp, fd) = create_temp(&dir, name)?;
        let written = (|| {
            let mut out = std::fs::File::from(fd);
            out.write_all(bytes)?;
            // The file's group too; when it can't be kept, its group bits go rather than apply to another group.
            let mut mode = stat.st_mode & 0o7777;
            let gid = rustix::fs::Gid::from_raw(stat.st_gid);
            if rustix::fs::fchown(&out, None, Some(gid)).is_err() {
                mode &= !0o070;
            }
            rustix::fs::fchmod(&out, Mode::from_raw_mode(mode))?;
            out.sync_all()?;
            rustix::fs::renameat(&dir, &tmp, &dir, name)?;
            std::io::Result::Ok(())
        })();
        if written.is_err() {
            let _ = rustix::fs::unlinkat(&dir, &tmp, AtFlags::empty()); // best effort; the file is untouched
        }
        written.context("Can't save this file.")?;
        Ok(Saved::Written)
    }

    /// A new owner-only `.<name>.<random>.tmp` in `dir`, never through anything already there.
    fn create_temp(dir: &OwnedFd, name: &std::ffi::OsStr) -> Result<(String, OwnedFd)> {
        use std::hash::{BuildHasher as _, Hasher as _};
        for attempt in 0..16u32 {
            let mut h = std::hash::RandomState::new().build_hasher();
            h.write_u32(attempt);
            h.write_u32(std::process::id());
            let tmp = format!(".{}.{:016x}.tmp", name.to_string_lossy(), h.finish());
            let flags =
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            match rustix::fs::openat(dir, tmp.as_str(), flags, Mode::from_raw_mode(0o600)) {
                Ok(fd) => return Ok((tmp, fd)),
                Err(rustix::io::Errno::EXIST) => continue,
                Err(e) => return Err(e).context("Can't save this file."),
            }
        }
        bail!("Can't save this file.")
    }
}

#[cfg(not(unix))]
mod imp {
    use super::{Created, NOT_INSIDE, Saved};
    use anyhow::{Context as _, Result, bail};
    use std::path::Path;

    // shortcut: by path, like `save` below (a folder swapped for a junction after the check could redirect it).
    pub(super) fn create(root: &Path, rel: &Path, bytes: &[u8]) -> Result<Created> {
        let full = root.join(rel);
        let mut out = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&full)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if !std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
                    bail!("Something other than a file is already there.");
                }
                return Ok(Created::Exists);
            }
            Err(e) => return Err(e).context("Can't save this file."),
        };
        if let Err(e) = std::io::Write::write_all(&mut out, bytes) {
            drop(out);
            let _ = std::fs::remove_file(&full); // a half-written file would read as "already there"
            return Err(e).context("Can't save this file.");
        }
        Ok(Created::Written)
    }

    // shortcut: Windows saves by path (a random, exclusive temp file, then a rename), so a folder swapped for a
    // junction between the check and the rename could redirect it; handle-relative writes need NtCreateFile.
    pub(super) fn save(
        root: &Path,
        rel: &Path,
        bytes: &[u8],
        base: Option<&[u8]>,
    ) -> Result<Saved> {
        let full = root.join(rel);
        if !std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
            bail!("Not a file.");
        }
        if let Some(base) = base
            && !super::holds(
                std::fs::File::open(&full).context("Can't read this file.")?,
                base,
            )
            .context("Can't read this file.")?
        {
            return Ok(Saved::Changed);
        }
        // Checked again right before the write: still this file, inside the folder.
        if super::inside(root, rel).as_deref() != Some(full.as_path()) {
            bail!(NOT_INSIDE);
        }
        crate::write_atomic::write_atomic_at(&full, bytes)?;
        Ok(Saved::Written)
    }
}

/// What a folder or file swapped for a link after [`inside`] passed looks like to the write: refused, nothing written.
#[cfg(all(test, unix))]
#[test]
fn the_write_itself_refuses_links_swapped_in_after_the_check() {
    use std::fs;
    let tmp = tempfile::tempdir().expect("temp dir");
    let base = fs::canonicalize(tmp.path()).expect("canonical");
    let (root, out) = (base.join("proj"), base.join("out"));
    fs::create_dir_all(&root).expect("root");
    fs::create_dir_all(&out).expect("out");
    fs::write(out.join("notes.md"), "keep").expect("victim");
    std::os::unix::fs::symlink(&out, root.join("sub")).expect("folder link");
    std::os::unix::fs::symlink(out.join("notes.md"), root.join("top.md")).expect("file link");
    for rel in ["sub/notes.md", "top.md"] {
        assert!(
            imp::save(&root, Path::new(rel), b"PWNED", None).is_err(),
            "{rel}"
        );
    }
    assert_eq!(
        fs::read_to_string(out.join("notes.md")).expect("read"),
        "keep"
    );
    assert_eq!(
        fs::read_dir(&out).expect("list").count(),
        1,
        "no temp file made outside"
    );
}

/// The changed check reads one byte past the text it compares against, never the whole file.
#[cfg(all(test, unix))]
#[test]
fn the_base_compare_stops_one_byte_past_the_base() {
    let endless = std::fs::File::open("/dev/zero").expect("/dev/zero");
    assert!(
        !holds(endless, b"\0\0\0").expect("read"),
        "longer than the base"
    );
}

/// A save keeps the file's group (here a group of the user's other than the one new files get) with its mode.
#[cfg(all(test, unix))]
#[test]
fn a_save_keeps_the_file_group() {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let tmp = tempfile::tempdir().expect("temp dir");
    let file = tmp.path().join("a.txt");
    std::fs::write(&file, "old").expect("write");
    let own = std::fs::metadata(&file).expect("stat").gid();
    let out =
        crate::process::output(std::process::Command::new("id").arg("-G"), None).expect("id -G");
    let Some(other) = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .filter_map(|g| g.parse::<u32>().ok())
        .find(|g| *g != own)
    else {
        return; // the user has one group: nothing else to keep
    };
    let chgrp = std::process::Command::new("chgrp")
        .arg(other.to_string())
        .arg(&file)
        .status();
    assert!(chgrp.expect("chgrp").success(), "chgrp {other}");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).expect("chmod");
    save_text(tmp.path(), Path::new("a.txt"), "new", Some("old")).expect("save");
    let m = std::fs::metadata(&file).expect("stat");
    assert_eq!((m.gid(), m.permissions().mode() & 0o777), (other, 0o664));
}
