//! The Files view of another machine's thread (1.12): `list_dir` and `read_file` in a folder `Reach::folder` checked,
//! with the Files view's own code (`skyelab_core::files`: nothing outside the folder, links never followed out). On
//! top, R5's rule below the folder: nothing hidden (so never `.git`), nothing denied, whatever a link points at.

use std::path::Path;

use skyelab_core::files::{self, Preview};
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
    // `list_dir` refuses a link on the way, so the listed folder is `folder/rel` itself.
    let listing = files::list_dir(folder, rel, MAX_DIR_ENTRIES).map_err(|_| gone())?;
    let here = folder.join(rel);
    if reach.private_below(folder, &here) {
        return Err(private());
    }
    let entries = listing
        .entries
        .into_iter()
        .filter(|e| !e.name.starts_with('.') && !reach.private_below(folder, &here.join(&e.name)))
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
    if reach.private_below(folder, &full) {
        return Err(private());
    }
    let content = match files::read_preview(folder, rel).map_err(|_| gone())? {
        Preview::Text(text) => FileContent::Text(text),
        // An image isn't sent: the preview here shows text only for another machine's files.
        Preview::Image(_) | Preview::Binary => FileContent::Binary,
        Preview::TooLarge(n) => FileContent::TooLarge(n),
    };
    Ok(GitReply::File(content))
}
