//! The Files view of another machine's thread (1.12): `list_dir` and `read_file` in a folder `Reach::folder` checked,
//! with the Files view's own code (`skyelab_core::files`: nothing outside the folder, links never followed out). On
//! top, R5's rule below the folder: nothing hidden (so never `.git`), nothing denied, whatever a link points at.

use std::path::Path;

use skyelab_core::files;
use skyelab_protocol::{
    DirEntry, DirListing, EntryKind, ErrorCode, FileContent, GitReply, MAX_DIR_ENTRIES, RpcError,
};

use crate::folders::{Reach, private};

fn gone() -> RpcError {
    RpcError::new(
        ErrorCode::NotFound,
        "no such file or folder in the thread's folder",
    )
}

/// `rel` as asked: `/`-separated, relative, no `..`, no hidden part. Checked by its text before the disk is touched.
fn checked(rel: &str) -> Result<&str, RpcError> {
    let rel = rel.trim_matches('/');
    let parts = || rel.split('/').filter(|p| !p.is_empty());
    if rel.contains('\\') || rel.contains('\0') || parts().any(|p| p == "..") {
        return Err(RpcError::new(
            ErrorCode::BadRequest,
            "a path in the thread's folder can't climb out of it",
        ));
    }
    if parts().any(|p| p.starts_with('.')) {
        return Err(private());
    }
    Ok(rel)
}

/// The entries of `rel` in `folder`, folders first, at most [`MAX_DIR_ENTRIES`], without hidden or denied ones.
pub(crate) fn list(reach: &Reach, folder: &Path, rel: &str) -> Result<GitReply, RpcError> {
    let rel = checked(rel)?;
    // Checked as typed and as the disk resolves it (any case on macOS and Windows), before anything is listed.
    let here = folder.join(rel);
    if !reach.keeps(folder, &here) {
        return Err(private());
    }
    // `list_dir` refuses a link on the way, so the listed folder is `folder/rel` itself.
    let listing = files::list_dir(folder, rel, MAX_DIR_ENTRIES).map_err(|_| gone())?;
    // A link is listed only when where it leads may be read too (`keeps` follows it).
    let entries = listing
        .entries
        .into_iter()
        .filter(|e| !e.name.starts_with('.') && reach.keeps(folder, &here.join(&e.name)))
        .map(|e| DirEntry {
            kind: match e.kind {
                files::EntryKind::Dir => EntryKind::Dir,
                files::EntryKind::File => EntryKind::File,
                files::EntryKind::Link => EntryKind::Link,
            },
            name: e.name,
        })
        .collect();
    Ok(GitReply::Dir(DirListing {
        entries,
        truncated: listing.truncated,
    }))
}

/// `rel`'s text, or that it is binary or too large: the preview's own read, with its size cap.
pub(crate) fn read(reach: &Reach, folder: &Path, rel: &str) -> Result<GitReply, RpcError> {
    let rel = Path::new(checked(rel)?);
    // A link inside may point anywhere in the folder, never out (`inside`), and never into a hidden or denied part.
    let full = files::inside(folder, rel).ok_or_else(gone)?;
    if !reach.keeps(folder, &full) {
        return Err(private());
    }
    // Read from one handle, never by the path again: opened without following a link, and checked to be the file
    // at `full` now, so a link swapped in after the checks above reads nothing.
    let file = crate::folders::open_head(&full).ok_or_else(gone)?;
    let meta = file.metadata().map_err(|_| gone())?;
    let now = std::fs::canonicalize(&full).ok().filter(|p| *p == full);
    if !meta.is_file() || !now.is_some_and(|p| same_file(&meta, &p)) {
        return Err(gone());
    }
    Ok(GitReply::File(content(file, meta.len())))
}

/// The preview's rules (`read_preview`): its size cap, a NUL in the first 8 KB or bad UTF-8 is binary. An image isn't
/// sent: the preview here shows only text for another machine's files.
fn content(file: std::fs::File, len: u64) -> FileContent {
    use std::io::Read as _;
    if len > files::MAX_TEXT_BYTES {
        return FileContent::TooLarge(len);
    }
    let mut bytes = Vec::new();
    // The cap again: the file may have grown since its size was read.
    let read = file.take(files::MAX_TEXT_BYTES + 1).read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 > files::MAX_TEXT_BYTES {
        return FileContent::TooLarge(len.max(bytes.len() as u64));
    }
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return FileContent::Binary;
    }
    String::from_utf8(bytes).map_or(FileContent::Binary, FileContent::Text)
}

/// The opened file is the one at `path` now (same device and inode).
#[cfg(unix)]
fn same_file(opened: &std::fs::Metadata, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata(path).is_ok_and(|m| m.dev() == opened.dev() && m.ino() == opened.ino())
}

// shortcut: no inode on Windows' std metadata; `open_head` refuses a link at the last part, and `path` was just
// canonicalized. Compare file ids once std exposes them.
#[cfg(not(unix))]
fn same_file(opened: &std::fs::Metadata, path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == opened.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_reads_by_the_previews_rules_and_only_the_checked_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (a, b) = (dir.path().join("a.txt"), dir.path().join("b.bin"));
        std::fs::write(&a, "hi\n").expect("a");
        std::fs::write(&b, [0u8, 1]).expect("b");
        let open = |p: &Path| std::fs::File::open(p).expect("open");
        assert_eq!(content(open(&a), 3), FileContent::Text("hi\n".into()));
        assert_eq!(content(open(&b), 2), FileContent::Binary);
        let big = files::MAX_TEXT_BYTES + 1;
        assert_eq!(content(open(&a), big), FileContent::TooLarge(big));
        let opened = open(&a).metadata().expect("meta");
        assert!(same_file(&opened, &a));
        #[cfg(unix)]
        assert!(
            !same_file(&opened, &b),
            "another file at the path is refused"
        );
    }
}
