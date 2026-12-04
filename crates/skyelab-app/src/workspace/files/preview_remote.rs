//! The preview of another machine's file (protocol 1.12) and of an image here. Another machine's file is read there
//! (`git read_file`: inside the thread's folder, the preview's own size cap) and shown read-only: no edit, no save,
//! no folder watch, no editor to open it in. Its root is a name, never a folder on this disk.

use super::{Body, PreviewPanel};
use crate::environment::RemoteEnv;
use anyhow::Context as _;
use gpui::{Context, Entity, Window};
use skyelab_core::files::Preview;
use skyelab_protocol::{FileContent, GitAt, GitOp, GitReply};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The root a remote tab names its files under: never a folder here.
pub(in crate::workspace) fn remote_root(host: &str, at: GitAt) -> PathBuf {
    let at = match at {
        GitAt::Thread(id) => format!("thread-{id}"),
        GitAt::Project(id) => format!("project-{id}"),
    };
    PathBuf::from(format!("remote:{host}#{at}"))
}

/// `root` names another machine's folder ([`remote_root`]).
pub(in crate::workspace) fn is_remote(root: &Path) -> bool {
    root.to_str().is_some_and(|r| r.starts_with("remote:"))
}

impl PreviewPanel {
    /// Shows `rel` of thread (or project) `at` on `env`'s machine, read-only.
    pub(in crate::workspace) fn show_remote(
        &mut self,
        env: &Entity<RemoteEnv>,
        at: GitAt,
        rel: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.edit.dirty {
            let env = env.clone();
            return self.leave(
                Box::new(move |this, window, cx| this.show_remote(&env, at, rel, window, cx)),
                window,
                cx,
            );
        }
        if let Body::Image(old) = std::mem::replace(&mut self.body, Body::Loading) {
            old.remove_asset(cx);
        }
        let (host, client) = {
            let e = env.read(cx);
            (e.host.clone(), e.client())
        };
        (
            self.edit.on,
            self.edit.watch,
            self.edit.base,
            self.edit.checking,
        ) = (false, None, None, None);
        self.window = Some(window.window_handle());
        self.root = remote_root(&host, at);
        self.path = PathBuf::from(&rel);
        self.end_find(cx);
        let pending = client.git(at, GitOp::ReadFile { path: rel });
        self._load = Some(cx.spawn_in(window, async move |this, cx| {
            let read = match pending.recv_async().await {
                Ok(GitReply::File(FileContent::Text(t))) => Ok((Preview::Text(t), None)),
                Ok(GitReply::File(FileContent::TooLarge(n))) => Ok((Preview::TooLarge(n), None)),
                Ok(GitReply::File(FileContent::Binary)) => Ok((Preview::Binary, None)),
                Ok(_) => Err(anyhow::anyhow!("That machine answered something else.")),
                Err(e) => Err(anyhow::anyhow!("{e}")),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.loaded(read, None, window, cx);
                // Read-only: with no base text, Edit and Save never turn on.
                this.edit.base = None;
            });
        }));
        cx.notify();
    }
}

/// The image file `full` (already checked by `read_preview`: inside the folder, at most its size cap), read once. Its
/// format comes from its bytes, as GPUI's path loader did, and is one of `read_preview`'s rasters: never SVG (it can
/// load files from its hrefs).
pub(in crate::workspace) fn image(full: &Path) -> anyhow::Result<Arc<gpui::Image>> {
    // The cap again: the file may have grown since it was checked.
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(
            std::fs::File::open(full).context("Can't read this file.")?,
            skyelab_core::files::MAX_IMAGE_BYTES + 1,
        ),
        &mut bytes,
    )
    .context("Can't read this file.")?;
    if bytes.len() as u64 > skyelab_core::files::MAX_IMAGE_BYTES {
        anyhow::bail!("This file is too large to preview.");
    }
    use gpui::ImageFormat as F;
    let format = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => F::Png,
        [0xFF, 0xD8, 0xFF, ..] => F::Jpeg,
        [b'G', b'I', b'F', b'8', ..] => F::Gif,
        b if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") => F::Webp,
        [b'B', b'M', ..] => F::Bmp,
        _ => anyhow::bail!("This file isn't an image this preview draws."),
    };
    use crate::ui::image_limits::Refused;
    crate::ui::image_limits::image(format, bytes).map_err(|refused| match refused {
        Refused::TooLarge(_) => anyhow::anyhow!("This image is too large to preview."),
        Refused::Unreadable => anyhow::anyhow!("This file isn't an image this preview draws."),
    })
}
