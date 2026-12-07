//! Files for the next message: the paperclip's file dialog, drag-drop and paste, each read off the UI thread and
//! checked against the caps before it shows as a chip.

use super::composer_state::{AttachFiles, PasteInline};
use super::thread::ThreadView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex};
use gpui::{
    AnyElement, AppContext as _, ClipboardEntry, ClipboardItem, Context, SharedString, Window, div,
    prelude::*,
};
use skyelab_agent::{Attachment, MAX_ATTACHMENTS, MAX_TOTAL_BYTES};
use std::path::PathBuf;
use std::time::Duration;

#[path = "composer_image.rs"]
pub(super) mod composer_image;
#[cfg(all(test, unix))] // the fake agent is a shell script
#[path = "composer_attach_test.rs"]
mod tests;

/// How long an attach error stays under the composer when nothing else clears it first.
pub(super) const ATTACH_ERROR_FOR: Duration = Duration::from_secs(8);

impl ThreadView {
    pub(in crate::workspace) fn attach_files(
        &mut self,
        _: &AttachFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| this.attach_paths(paths, window, cx));
            }
        })
        .detach();
    }

    /// Reads each file off the UI thread and adds it, or says why not. Past the caps, nothing more is read. A folder is
    /// never read: on a local thread its path goes into the prompt as a mention (T3's folder drop), for the agent to
    /// read in place; a remote thread refuses it.
    pub(in crate::workspace) fn attach_paths(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return; // a drop on a thread that can't send
        }
        let (max_files, max_bytes) = self.attachment_caps();
        let held = &self.composer.attachments;
        let mut room = max_files.saturating_sub(held.len());
        let mut budget = max_bytes.saturating_sub(held.iter().map(|a| a.data.len()).sum());
        let account = self.composer_account();
        let task = cx.background_spawn(async move {
            let mut out = Vec::new();
            let mut full = None;
            for path in paths {
                if path.is_dir() {
                    out.push(Dropped::Folder(path));
                } else if full.is_none() && room == 0 {
                    full = Some(format!("a message can carry up to {max_files} files"));
                } else if full.is_none() {
                    let read = read_attachment(&path);
                    // A file the account refuses never reaches the composer, so it takes no room and no bytes.
                    let unfit = read
                        .as_ref()
                        .ok()
                        .zip(account.as_ref())
                        .and_then(|(a, acct)| {
                            super::composer_state::unfit(acct, std::slice::from_ref(a))
                        });
                    if let Some(why) = unfit {
                        out.push(Dropped::File(Err(why)));
                        continue;
                    }
                    room -= 1;
                    let len = read.as_ref().map_or(0, |a| a.data.len());
                    if len > budget {
                        full = Some(format!(
                            "a message can carry up to {} MB of files",
                            max_bytes >> 20
                        ));
                    } else {
                        budget -= len;
                        out.push(Dropped::File(read));
                    }
                }
            }
            out.extend(full.map(|why| Dropped::File(Err(why))));
            out
        });
        cx.spawn_in(window, async move |this, cx| {
            let read = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.composer.attach_error = None;
                for r in read {
                    match r {
                        Dropped::File(Ok(a)) => this.add_attachment(a, cx),
                        Dropped::File(Err(e)) => this.attach_failed(e, cx),
                        Dropped::Folder(_) if this.remote.is_some() => this.attach_failed(
                            "Folders can be added only to threads on this machine",
                            cx,
                        ),
                        // The prompt takes no writes while dictating; the folder can be dropped again after.
                        Dropped::Folder(_) if this.composer.dictation.active() => {
                            this.attach_failed("Folders can't be added while dictating", cx)
                        }
                        Dropped::Folder(path) => {
                            let text = folder_mention(&this.cwd, &path);
                            this.insert_mention(&text, window, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The prompt's paste; `true`: the field inserts nothing. A long text that can't be attached goes in whole here,
    /// since the field cuts a paste at its cap, unless no prompt that long could be sent.
    pub(in crate::workspace) fn paste(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.attach_clipboard(item, window, cx) {
            return true;
        }
        match item.text() {
            Some(text) if skyelab_core::prompt::is_long_paste(&text) => {
                match skyelab_core::prompt::over_limit(&text) {
                    Some(why) => self.composer.notice = Some(why.into()),
                    None => self.prompt.update(cx, |p, cx| p.replace(text, window, cx)),
                }
                cx.notify();
                true
            }
            _ => false,
        }
    }

    /// A paste: images and copied files become attachments, and so does long text (T3's fold), with an offer to
    /// paste it as text after all. Other text goes into the prompt as usual (`false`).
    pub(in crate::workspace) fn attach_clipboard(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut taken = false;
        for entry in item.entries() {
            match entry {
                ClipboardEntry::String(s)
                    if !taken && skyelab_core::prompt::is_long_paste(s.text()) =>
                {
                    let names = self.composer.attachments.iter().map(|a| a.name.as_str());
                    let name = skyelab_core::prompt::pasted_file_name(names);
                    let before = self.composer.attachments.len();
                    if let Ok(a) = Attachment::new(name.clone(), s.text().as_bytes().to_vec()) {
                        self.composer.attach_error = None;
                        self.add_attachment(a, cx);
                    }
                    // No chip (no room, too big, a kind the account can't take): it goes in as text, not nowhere.
                    taken = self.composer.attachments.len() > before;
                    if taken {
                        self.composer.pasted = Some((name, s.text().clone()));
                    }
                }
                ClipboardEntry::Image(img) => {
                    taken = true;
                    let n = self.composer.attachments.len() + self.composer.converting + 1;
                    let name = format!("pasted-{n}.{}", img.format.extension());
                    let bytes = img.bytes.clone();
                    if !composer_image::needs_conversion(&bytes) {
                        // Added at once, so a send right after the paste carries it.
                        self.composer.attach_error = None;
                        match composer_image::sendable(&name, bytes) {
                            Ok(a) => self.add_attachment(a, cx),
                            Err(e) => self.attach_failed(e, cx),
                        }
                        continue;
                    }
                    self.composer.converting += 1;
                    let read =
                        cx.background_spawn(async move { composer_image::sendable(&name, bytes) });
                    cx.spawn(async move |this, cx| {
                        let read = read.await;
                        let _ = this.update(cx, |this, cx| {
                            this.composer.converting = this.composer.converting.saturating_sub(1);
                            this.composer.attach_error = None;
                            match read {
                                Ok(a) => this.add_attachment(a, cx),
                                Err(e) => this.attach_failed(e, cx),
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    taken = true;
                    self.attach_paths(paths.paths().to_vec(), window, cx);
                }
                _ => {}
            }
        }
        cx.notify();
        taken
    }

    /// Adds a read file, checked again here: reads finish in any order, and the account may not take its kind.
    fn add_attachment(&mut self, a: Attachment, cx: &mut Context<Self>) {
        let (max_files, max_bytes) = self.attachment_caps();
        let held = &self.composer.attachments;
        if held.len() >= max_files {
            let why = format!("a message can carry up to {max_files} files");
            return self.attach_failed(why, cx);
        }
        if held.iter().map(|h| h.data.len()).sum::<usize>() + a.data.len() > max_bytes {
            let why = format!("a message can carry up to {} MB of files", max_bytes >> 20);
            return self.attach_failed(why, cx);
        }
        let unfit = self
            .composer_account()
            .and_then(|acct| super::composer_state::unfit(&acct, std::slice::from_ref(&a)));
        match unfit {
            Some(why) => self.attach_failed(why, cx),
            None if super::composer_inline::inline_file(&a) => {
                let name = self.unique_file_name(a.name.clone());
                let marker = super::composer_inline::file_marker(&name);
                self.composer.attachments.push(Attachment { name, ..a });
                self.insert_chip(marker, cx);
            }
            None => self.composer.attachments.push(a),
        }
    }

    /// The most files and bytes one message may carry: T3's limits here, the wire's on a thread on another machine.
    pub(super) fn attachment_caps(&self) -> (usize, usize) {
        match self.remote {
            Some(_) => (
                skyelab_protocol::MAX_WIRE_ATTACHMENTS,
                skyelab_protocol::MAX_WIRE_ATTACHMENT_BYTES,
            ),
            None => (MAX_ATTACHMENTS, MAX_TOTAL_BYTES),
        }
    }

    /// Why the composer's files can't go in one message, when they are past [`Self::attachment_caps`].
    pub(super) fn over_caps(&self) -> Option<String> {
        let (max_files, max_bytes) = self.attachment_caps();
        let held = &self.composer.attachments;
        (held.len() > max_files || held.iter().map(|a| a.data.len()).sum::<usize>() > max_bytes).then(|| {
            format!(
                "Remove some files first: a message carries up to {max_files} files of {} MB in all.",
                max_bytes >> 20
            )
        })
    }

    /// Shows why an attach was refused until the next attach, edit or send, [`ATTACH_ERROR_FOR`], or its X (#237).
    fn attach_failed(&mut self, why: impl Into<SharedString>, cx: &mut Context<Self>) {
        let timer = cx.background_executor().timer(ATTACH_ERROR_FOR);
        // Replacing the error drops the older timer, so it never clears a newer error early.
        let clear = cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| this.dismiss_attach_error(cx));
        });
        self.composer.attach_error = Some((why.into(), clear));
        cx.notify();
    }

    pub(in crate::workspace) fn dismiss_attach_error(&mut self, cx: &mut Context<Self>) {
        if self.composer.attach_error.take().is_some() {
            cx.notify();
        }
    }

    pub(in crate::workspace) fn remove_attachment(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.composer.attachments.len() {
            let gone = self.composer.attachments.remove(ix);
            if self
                .composer
                .pasted
                .as_ref()
                .is_some_and(|(n, _)| *n == gone.name)
            {
                self.composer.pasted = None;
            }
        }
        self.composer.notice = None;
        self.composer.attach_error = None;
        cx.notify();
    }

    /// The inline paste (T3's): the clipboard's text goes into the prompt whole instead of becoming a file, unless no
    /// prompt that long could be sent. With no text on the clipboard it pastes as usual.
    pub(in crate::workspace) fn paste_inline(
        &mut self,
        _: &PasteInline,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        if self.read_only || self.composer.dictation.active() {
            return; // the prompt takes no typing now
        }
        match item.text() {
            Some(text) => {
                // The prompt as it would be after the paste: what it holds around the selection, plus the text.
                let prompt = self.prompt.read(cx);
                let (held, range) = (prompt.value(), prompt.selected_range());
                // Counted as the prompt will hold it: line breaks as `\n`, the way the field stores them.
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                let after = format!("{}{text}{}", &held[..range.start], &held[range.end..]);
                match skyelab_core::prompt::over_limit(&after) {
                    Some(why) => self.composer.notice = Some(why.into()),
                    None => self.prompt.update(cx, |p, cx| p.replace(text, window, cx)),
                }
                cx.notify();
            }
            None => {
                self.attach_clipboard(&item, window, cx);
            }
        }
    }

    /// "Paste as text": the last long paste leaves its chip and goes into the prompt at the caret.
    pub(in crate::workspace) fn paste_as_text(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((name, text)) = self.composer.pasted.take() else {
            return;
        };
        let marker = super::composer_inline::file_marker(&name);
        self.composer.attachments.retain(|a| a.name != name);
        self.prompt.update(cx, |p, cx| {
            // The text takes the chip's place (and the space put after it), or the caret's when it went.
            let value = p.value();
            if let Some(at) = value.find(&marker) {
                let end = at + marker.len();
                p.set_selected_range(at..end + usize::from(value[end..].starts_with(' ')), cx);
            }
            p.replace(text, window, cx);
        });
        self.focus_prompt(window, cx);
        cx.notify();
    }
}

/// What a dropped, picked or pasted path turned out to be.
enum Dropped {
    File(Result<Attachment, String>),
    Folder(PathBuf),
}

/// A folder's prompt mention: its path in the project, else its full path (the project itself by its full path too).
fn folder_mention(cwd: &std::path::Path, folder: &std::path::Path) -> String {
    match crate::workspace::files::mention_text(cwd, folder, "") {
        bare if bare == "@ " => format!("@{} ", folder.to_string_lossy().replace('\\', "/")),
        text => text,
    }
}

/// One file from disk as an attachment. Read up to [`composer_image::MAX_FILE_READ`], so a big image can be shrunk;
/// anything else over the attachment cap is refused after reading.
fn read_attachment(path: &std::path::Path) -> Result<Attachment, String> {
    let name = path
        .file_name()
        .map_or_else(|| "file".to_owned(), |n| n.to_string_lossy().into_owned());
    let meta = std::fs::metadata(path).map_err(|e| format!("{name}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{name} isn't a file"));
    }
    if meta.len() > composer_image::MAX_FILE_READ {
        return Err(format!(
            "{name} is over {} MB, too big to attach",
            composer_image::MAX_FILE_READ >> 20
        ));
    }
    // Read no more than the limit allows: the file may have grown since the check above.
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| {
            use std::io::Read as _;
            f.take(composer_image::MAX_FILE_READ + 1)
                .read_to_end(&mut data)
        })
        .map_err(|e| format!("{name}: {e}"))?;
    composer_image::sendable(&name, data)
}

impl ThreadView {
    /// Why the last attach was refused, with an X to dismiss it.
    pub(super) fn render_attach_error(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (why, _) = self.composer.attach_error.as_ref()?;
        let theme = cx.theme();
        Some(
            h_flex()
                .px_2()
                .pt_1()
                .gap_1()
                .text_size(ui::META)
                .text_color(ui::ink(theme, theme.danger))
                .child(div().min_w_0().child(why.clone()))
                .child(
                    Button::new("dismiss-attach-error")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(SkyeIcon::X))
                        .tooltip("Dismiss")
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_attach_error(cx))),
                )
                .into_any_element(),
        )
    }
}
