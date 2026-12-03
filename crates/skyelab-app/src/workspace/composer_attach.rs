//! Files for the next message: the paperclip's file dialog, drag-drop and paste, each read off the UI thread and
//! checked against the caps before it shows as a chip.

use super::composer_state::AttachFiles;
use super::thread::ThreadView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::image_limits::Refused;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, AppContext as _, ClipboardEntry, ClipboardItem, Context, ObjectFit, SharedString,
    Window, div, img, prelude::*, px,
};
use skyelab_agent::{Attachment, MAX_ATTACHMENTS};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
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
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update(cx, |this, cx| this.attach_paths(paths, cx));
            }
        })
        .detach();
    }

    /// Reads each file off the UI thread and adds it, or says why not. Over the cap, nothing is read.
    pub(in crate::workspace) fn attach_paths(
        &mut self,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return; // a drop on a thread that can't send
        }
        let room = MAX_ATTACHMENTS.saturating_sub(self.composer.attachments.len());
        let task = cx.background_spawn(async move {
            let mut out = Vec::new();
            for (i, path) in paths.into_iter().enumerate() {
                if i >= room {
                    out.push(Err(format!(
                        "a message can carry up to {MAX_ATTACHMENTS} files"
                    )));
                    break;
                }
                out.push(read_attachment(&path));
            }
            out
        });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |this, cx| {
                this.composer.attach_error = None;
                for r in read {
                    match r {
                        Ok(a) => this.add_attachment(a, cx),
                        Err(e) => this.attach_failed(e, cx),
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
        if self.attach_clipboard(item, cx) {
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
                    self.attach_paths(paths.paths().to_vec(), cx);
                }
                _ => {}
            }
        }
        cx.notify();
        taken
    }

    /// Adds a read file, checked again here: reads finish in any order, and the account may not take its kind.
    fn add_attachment(&mut self, a: Attachment, cx: &mut Context<Self>) {
        if self.composer.attachments.len() >= MAX_ATTACHMENTS {
            let why = format!("a message can carry up to {MAX_ATTACHMENTS} files");
            return self.attach_failed(why, cx);
        }
        let unfit = self
            .composer_account()
            .and_then(|acct| super::composer_state::unfit(&acct, std::slice::from_ref(&a)));
        match unfit {
            Some(why) => self.attach_failed(why, cx),
            None => self.composer.attachments.push(a),
        }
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

    /// "Paste as text": the last long paste leaves its chip and goes into the prompt at the caret.
    pub(in crate::workspace) fn paste_as_text(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((name, text)) = self.composer.pasted.take() else {
            return;
        };
        self.composer.attachments.retain(|a| a.name != name);
        self.prompt.update(cx, |p, cx| p.replace(text, window, cx));
        self.focus_prompt(window, cx);
        cx.notify();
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

    /// Removable chips for the attached files, above the prompt. An image chip shows the image and opens it in the
    /// viewer (T3's `ComposerImageThumbnail`), or says why it can't.
    pub(super) fn render_attachments(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.composer.attachments.is_empty() {
            return None;
        }
        let thumbs = self.composer.thumbs.of(&self.composer.attachments);
        let theme = cx.theme();
        Some(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .px_3()
                .pt_3()
                .children(
                    self.composer
                        .attachments
                        .iter()
                        .zip(thumbs)
                        .enumerate()
                        .map(|(ix, (a, thumb))| {
                            let name = SharedString::from(a.name.clone());
                            let chip = h_flex()
                                .id(SharedString::from(format!("attachment-{ix}")))
                                .max_w(px(220.))
                                .gap_1()
                                .rounded(ui::RADIUS)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.muted)
                                .text_size(ui::META);
                            let label = div().min_w_0().truncate().child(name.clone());
                            let chip = match thumb {
                                None => chip
                                    .role(gpui::accesskit::Role::Group)
                                    .aria_label(format!("Attachment {name}"))
                                    .h(px(28.))
                                    .pl_2()
                                    .child(
                                        Icon::new(SkyeIcon::File)
                                            .size_3()
                                            .text_color(theme.muted_foreground),
                                    )
                                    .child(label),
                                Some(Ok(image)) => chip
                                    .role(gpui::accesskit::Role::Button)
                                    .aria_label(format!("Open image {name}"))
                                    .h(px(40.))
                                    .pl_1()
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .debug_selector(|| "composer-image-thumb".into())
                                            .flex_none()
                                            .size(px(30.))
                                            .rounded(ui::RADIUS)
                                            .overflow_hidden()
                                            .child(
                                                img(image.clone())
                                                    .size_full()
                                                    .object_fit(ObjectFit::Cover),
                                            ),
                                    )
                                    .child(label)
                                    .on_click({
                                        let name = name.clone();
                                        move |_, window, cx| {
                                            crate::workspace::image_viewer::open(
                                                image.clone(),
                                                name.clone(),
                                                window,
                                                cx,
                                            )
                                        }
                                    }),
                                Some(Err(refused)) => {
                                    let why = crate::workspace::image_viewer::refused_why(refused);
                                    chip.role(gpui::accesskit::Role::Image)
                                        .aria_label(format!("Image {name}, {}", why.to_lowercase()))
                                        .h(px(40.))
                                        .pl_2()
                                        .child(
                                            Icon::new(SkyeIcon::Image)
                                                .size_3()
                                                .text_color(theme.muted_foreground),
                                        )
                                        .child(
                                            v_flex().min_w_0().child(label).child(
                                                div()
                                                    .debug_selector(|| {
                                                        "composer-image-refused".into()
                                                    })
                                                    .text_color(theme.muted_foreground)
                                                    .child(why),
                                            ),
                                        )
                                }
                            };
                            chip.test_support().child(
                                Button::new(SharedString::from(format!("remove-attachment-{ix}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(SkyeIcon::X))
                                    .tooltip("Remove")
                                    .accessibility_label(format!("Remove {name}"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.remove_attachment(ix, cx);
                                        this.restore_draft(window, cx);
                                    })),
                            )
                        }),
                )
                .into_any_element(),
        )
    }
}

/// The composer's image thumbnails, kept between draws: making a GPUI image hashes and copies every byte.
#[derive(Default)]
pub(crate) struct Thumbs(RefCell<HashMap<u64, Thumb>>);

type Thumb = Option<Result<Arc<gpui::Image>, Refused>>;

impl Thumbs {
    /// Each attachment's thumbnail, made on its first draw; ones no longer attached are dropped.
    fn of(&self, attachments: &[Attachment]) -> Vec<Thumb> {
        let mut kept = self.0.borrow_mut();
        let mut next = HashMap::new();
        let out = attachments
            .iter()
            .map(|a| {
                let key = thumb_key(a);
                let thumb = kept
                    .remove(&key)
                    .unwrap_or_else(|| crate::workspace::image_viewer::image_of(a));
                next.insert(key, thumb.clone());
                thumb
            })
            .collect();
        *kept = next;
        out
    }
}

/// Which bytes a thumbnail was made from.
// shortcut: hashes the length and the first and last 64 KB, not every byte, so two same-sized images alike at both
// ends share a thumbnail; hash it all if that ever shows (it runs on every composer draw).
fn thumb_key(a: &Attachment) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    const SAMPLE: usize = 64 << 10;
    let data = &a.data;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.len().hash(&mut h);
    data[..SAMPLE.min(data.len())].hash(&mut h);
    data[data.len().saturating_sub(SAMPLE)..].hash(&mut h);
    h.finish()
}
