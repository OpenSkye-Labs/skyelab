//! A sent message's chips (#326, T3's user message context chips): the context and file chips and image thumbnails
//! the composer had, drawn in its bubble. Its prompt row keeps what the agent got; the chips are kept beside it, by
//! the message's text and which send of that text it was (`nth`), in memory and in the store (`sent_messages`, its
//! files in `sent_files`). A message sent before #326 has none: its text ends in an "Attached: …" line instead.

use super::image_viewer::{Sent as Images, image_of};
use super::thread::composer::composer_context::ChipKind;
use super::thread::composer::composer_inline::{find_markers, unmarked};
use super::thread_items::{ItemsView, clip};
use super::thread_model::Item;
use crate::ui::{self, ActiveTheme as _, Button, Icon, SkyeIcon, h_flex, v_flex};
use crate::ui::{A11yScrollArea as _, TestSupportExt as _};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
use skyelab_agent::{Attachment, AttachmentKind};
use std::collections::HashMap;

/// The most sends whose chips wait for their prompt row (a send refused before it is pushed leaves one behind).
const MAX_PENDING: usize = 16;

/// A pushed prompt row on another machine whose chips weren't fetched (the connection dropped): its seq, text and
/// send number there.
pub(crate) type Owed = (i64, String, usize);

/// One context chip as it was sent.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SentContext {
    pub kind: ChipKind,
    pub label: String,
    /// What the agent got under its heading (already capped when it was added).
    pub text: String,
    /// A thread or pull request chip's thread, which a click opens.
    #[serde(default)]
    pub thread: Option<i64>,
    /// A quote's comment, sent right after it.
    #[serde(default)]
    pub comment: String,
}

/// What a send keeps besides its text: the store's `sent_messages.meta`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SentMeta {
    /// The prompt as typed, each chip a marker (`composer_inline.rs`).
    pub body: String,
    #[serde(default)]
    pub contexts: Vec<SentContext>,
    /// Every file's name, in order.
    #[serde(default)]
    pub files: Vec<String>,
}

/// A send's chips and files, as its bubble draws them.
#[derive(Default)]
pub(crate) struct SentMessage {
    pub images: Images,
    /// Text files' contents by name, for their chip's preview.
    pub texts: Vec<(String, String)>,
    /// `None`: sent before #326 (its text holds an "Attached:" line).
    pub meta: Option<SentMeta>,
}

/// What the store keeps of one send.
#[derive(Default)]
pub(crate) struct Kept {
    pub files: Vec<skyelab_store::SentImage>,
    pub message: Option<skyelab_store::SentMessage>,
}

/// A thread's sends, by text, then by which send of that text (`None`: a row from before #326, found by text alone).
#[derive(Default)]
pub(crate) struct SentMessages {
    by: HashMap<String, HashMap<Option<usize>, SentMessage>>,
    /// Chips a send took (`take_contexts`), by the text the agent got, until its prompt row is pushed.
    pending: Vec<(String, SentMeta)>,
    /// Queued sends' chips, by queue id (`hold`), so two queued sends of one text keep their own.
    held: Vec<(u64, String, SentMeta)>,
    /// Another machine's pushed rows whose chips a dropped connection kept from us (`thread_remote_sent.rs`).
    pub(crate) owed: Vec<Owed>,
}

fn same(i: &Item, text: &str) -> bool {
    matches!(i, Item::Prompt(t) | Item::Steer(t) if t == text)
}

impl SentMessages {
    /// Row `ix`'s send, when one was kept.
    pub(crate) fn get(&self, items: &[Item], ix: usize) -> Option<&SentMessage> {
        let (Item::Prompt(text) | Item::Steer(text)) = items.get(ix)? else {
            return None;
        };
        let sends = self.by.get(text)?;
        let nth = items[..ix].iter().filter(|i| same(i, text)).count();
        sends.get(&Some(nth)).or_else(|| sends.get(&None))
    }

    /// Notes the chips of a send whose agent text is `sent`, typed as `body`.
    pub(crate) fn note(&mut self, sent: &str, body: &str, contexts: Vec<SentContext>) {
        // An earlier send of this text refused before its push left its chips here: never this one's.
        self.pending.retain(|(t, _)| t != sent);
        if find_markers(body).is_empty() {
            return; // nothing to draw but its text and files, which the push has
        }
        if self.pending.len() == MAX_PENDING {
            self.pending.remove(0);
        }
        let meta = SentMeta {
            body: body.to_owned(),
            contexts,
            files: Vec::new(),
        };
        self.pending.push((sent.to_owned(), meta));
    }

    /// The send of `sent` just noted waits in the queue as `id`: its chips wait with it, not by its text.
    pub(crate) fn hold(&mut self, sent: &str, id: u64) {
        let Some(at) = self.pending.iter().position(|(t, _)| t == sent) else {
            return;
        };
        if self.held.len() == MAX_PENDING {
            self.held.remove(0);
        }
        let (text, meta) = self.pending.remove(at);
        self.held.push((id, text, meta));
    }

    /// Queued send `id` goes out now: its chips wait for its prompt row again.
    pub(crate) fn release(&mut self, id: u64) {
        let Some(at) = self.held.iter().position(|(i, ..)| *i == id) else {
            return;
        };
        let (_, text, meta) = self.held.remove(at);
        self.pending.retain(|(t, _)| *t != text);
        self.pending.push((text, meta));
    }

    /// Queued send `id` left the queue unsent (removed, or back in the composer): its chips go with it.
    pub(crate) fn drop_held(&mut self, id: u64) {
        self.held.retain(|(i, ..)| *i != id);
    }

    /// Keeps the send whose prompt row (`shown`) was just pushed onto `items`: its chips and files for its bubble, and
    /// what the store keeps of them.
    pub(crate) fn keep(&mut self, items: &[Item], shown: &str, attachments: &[Attachment]) -> Kept {
        let pending =
            (self.pending.iter().position(|(t, _)| t == shown)).map(|at| self.pending.remove(at).1);
        let mut meta = match pending {
            Some(meta) => meta,
            None if !attachments.is_empty() => SentMeta {
                body: shown.to_owned(),
                ..Default::default()
            },
            None => return Kept::default(),
        };
        meta.files = attachments.iter().map(|a| a.name.clone()).collect();
        let nth = Self::last_nth(items, shown);
        let kept =
            |a: &&Attachment| matches!(a.kind, AttachmentKind::Image(_) | AttachmentKind::Text);
        let files = (attachments.iter().filter(kept))
            .map(|a| skyelab_store::SentImage {
                shown: shown.to_owned(),
                nth: Some(nth as i64),
                name: a.name.clone(),
                data: a.data.clone(),
                saved_at: 0,
            })
            .collect();
        let message = serde_json::to_string(&meta)
            .ok()
            .map(|meta| skyelab_store::SentMessage {
                shown: shown.to_owned(),
                nth: nth as i64,
                meta,
            });
        let sent = SentMessage {
            images: super::image_viewer::images_of(attachments),
            texts: attachments.iter().filter_map(text_of).collect(),
            meta: Some(meta),
        };
        let sends = self.by.entry(shown.to_owned()).or_default();
        sends.insert(Some(nth), sent);
        Kept { files, message }
    }

    /// Which send of `shown` the last such row of `items` is.
    pub(crate) fn last_nth(items: &[Item], shown: &str) -> usize {
        (items.iter().filter(|i| same(i, shown)).count()).saturating_sub(1)
    }

    /// Keeps another machine's send `nth` of `shown`: its chips and file names, with no file bytes.
    pub(crate) fn put(&mut self, shown: &str, nth: usize, mut meta: SentMeta) {
        // Its thread ids are that machine's: a click here would open this machine's thread of that id.
        meta.contexts.iter_mut().for_each(|c| c.thread = None);
        self.entry(shown, Some(nth)).meta = Some(meta);
    }

    /// The store's rows for a thread: each file checked again as an attachment (its size cap and kind by content) and
    /// each image decoded through the image limits. Rows of a text sent again before #326 show the later send's.
    pub(crate) fn load(
        &mut self,
        files: Vec<skyelab_store::SentImage>,
        messages: Vec<skyelab_store::SentMessage>,
    ) {
        let mut at: HashMap<(String, Option<usize>), i64> = HashMap::new();
        for r in files {
            let Ok(a) = Attachment::new(r.name, r.data) else {
                continue;
            };
            let nth = r.nth.map(|n| n as usize);
            let sent = self.entry(&r.shown, nth);
            let when = at.entry((r.shown, nth)).or_insert(r.saved_at);
            if *when != r.saved_at {
                (*when, *sent) = (r.saved_at, SentMessage::default());
            }
            if let Some(image) = image_of(&a) {
                sent.images.push((a.name.clone().into(), image));
            }
            sent.texts.extend(text_of(&a));
        }
        for m in messages {
            if let Ok(meta) = serde_json::from_str(&m.meta) {
                self.entry(&m.shown, Some(m.nth as usize)).meta = Some(meta);
            }
        }
    }

    fn entry(&mut self, shown: &str, nth: Option<usize>) -> &mut SentMessage {
        let sends = self.by.entry(shown.to_owned()).or_default();
        sends.entry(nth).or_default()
    }

    /// The images of a message sent before #326, as the store held them then (tests).
    #[cfg(all(test, unix))] // its tests run the fake agent, a shell script
    pub(crate) fn old_rows(shown: &str, files: &[Attachment]) -> Vec<skyelab_store::SentImage> {
        (files
            .iter()
            .filter(|a| matches!(a.kind, AttachmentKind::Image(_))))
        .map(|a| skyelab_store::SentImage {
            shown: shown.to_owned(),
            nth: None,
            name: a.name.clone(),
            data: a.data.clone(),
            saved_at: 0,
        })
        .collect()
    }
}

/// Keeps `kept` with thread `thread`, once its prompt row is stored. Best effort: a store that refuses it leaves the
/// message's text. Its send number is counted again from the stored rows: one counted in memory includes a send that
/// failed before it was stored, which a reopened thread doesn't have.
pub(super) fn save(store: &super::SharedStore, thread: i64, kept: &Kept) {
    let Some(shown) =
        (kept.files.first().map(|f| &f.shown)).or(kept.message.as_ref().map(|m| &m.shown))
    else {
        return;
    };
    let saved = super::lock(store).and_then(|s| {
        let nth = s.sent_nth(thread, shown)?;
        let files: Vec<_> = (kept.files.iter().cloned())
            .map(|f| skyelab_store::SentImage {
                nth: Some(nth),
                ..f
            })
            .collect();
        s.save_sent_images(thread, &files)?;
        match &kept.message {
            Some(m) => {
                s.save_sent_message(thread, &skyelab_store::SentMessage { nth, ..m.clone() })
            }
            None => Ok(()),
        }
    });
    if let Err(e) = saved {
        eprintln!("skyelab: a sent message's files and chips weren't kept: {e:#}");
    }
}

fn text_of(a: &Attachment) -> Option<(String, String)> {
    (a.kind == AttachmentKind::Text).then(|| {
        (
            a.name.clone(),
            String::from_utf8_lossy(&a.data).into_owned(),
        )
    })
}

/// A prompt row's text as its bubble draws it: as typed, each chip as its label, for a send that kept its chips;
/// else its stored text without the names of the images it shows (#248).
pub(super) fn body(sent: Option<&SentMessage>, text: &str) -> String {
    match sent {
        Some(SentMessage { meta: Some(m), .. }) => unmarked(&m.body, false).trim().to_owned(),
        Some(s) if !s.images.is_empty() => super::image_viewer::without_images(text, &s.images),
        _ => text.to_owned(),
    }
}

/// One chip under a bubble's text: its kind (`None`: a file), label, and what a click shows or opens.
pub(super) struct Chip {
    kind: Option<ChipKind>,
    pub(super) label: String,
    /// The whole text as sent, which Copy gives.
    pub(super) text: Option<String>,
    /// What the bubble shows: the text clipped, a quote and its comment each on its own so the comment stays.
    pub(super) preview: Option<String>,
    /// The preview left some of the text out (each part clipped on its own), so the bubble says Copy has it all.
    pub(super) cut: bool,
    thread: Option<i64>,
}

pub(super) fn chips_of(sent: &SentMessage) -> Vec<Chip> {
    let Some(meta) = &sent.meta else {
        return Vec::new();
    };
    let cut = |t: &str| t.chars().nth(super::thread_items::TOOL_PREVIEW).is_some();
    let contexts = meta.contexts.iter().map(|c| Chip {
        kind: Some(c.kind),
        label: c.label.clone(),
        // A quote's comment shows under the quoted text, as the agent got it.
        text: Some(match c.comment.as_str() {
            "" => c.text.clone(),
            note => format!("{}\n\nComment: {note}", c.text),
        }),
        preview: Some(match c.comment.as_str() {
            "" => clip(&c.text),
            note => format!("{}\n\nComment: {}", clip(&c.text), clip(note)),
        }),
        cut: cut(&c.text) || cut(&c.comment),
        thread: c.thread,
    });
    // Each image draws as its thumbnail: one name per image is left out, so a file sharing its name keeps its chip.
    let mut images: Vec<&str> = sent.images.iter().map(|(n, _)| n.as_ref()).collect();
    let files = (meta.files.iter())
        .filter(|n| match images.iter().position(|i| i == n) {
            Some(at) => {
                images.remove(at);
                false
            }
            None => true,
        })
        .map(|n| Chip {
            kind: None,
            label: n.clone(),
            text: sent
                .texts
                .iter()
                .find(|(t, _)| t == n)
                .map(|(_, t)| t.clone()),
            preview: (sent.texts.iter())
                .find(|(t, _)| t == n)
                .map(|(_, t)| clip(t)),
            cut: (sent.texts.iter().find(|(t, _)| t == n)).is_some_and(|(_, t)| cut(t)),
            thread: None,
        });
    contexts.chain(files).collect()
}

/// A sent message's chips, wrapped under its text, and the text of the one a click opened (one at a time). A thread
/// or pull request chip opens its thread instead; a file kept with no text (a PDF, or one the store's bound dropped)
/// says so.
pub(super) fn chips<V: ItemsView>(
    this: &V,
    key: u64,
    sent: &SentMessage,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let chips = chips_of(sent);
    if chips.is_empty() {
        return None;
    }
    let fold = move |i: usize| format!("sent-chip:{key}:{i}");
    let open = (0..chips.len()).find(|i| this.is_expanded(&fold(*i)));
    let looks: Vec<(SkyeIcon, gpui::Hsla, &str)> = (chips.iter())
        .map(|c| match c.kind {
            Some(k) => {
                let (icon, ink) = k.icon(cx);
                (icon, ink, k.name())
            }
            None => (
                SkyeIcon::File,
                ui::ink(cx.theme(), cx.theme().primary),
                "File",
            ),
        })
        .collect();
    let count = chips.len();
    let mut row = h_flex().flex_wrap().gap_1();
    for (i, (c, (icon, ink, what))) in chips.iter().zip(looks).enumerate() {
        let thread =
            (c.thread).filter(|_| matches!(c.kind, Some(ChipKind::Thread | ChipKind::PullRequest)));
        let click = cx.listener(
            move |this: &mut V, _: &gpui::ClickEvent, window, cx| match thread {
                Some(id) => {
                    let open = Box::new(crate::workspace::OpenThread { id });
                    crate::workspace::dispatch(open, window, cx)
                }
                None => {
                    let others = (0..count).filter(|j| *j != i && this.is_expanded(&fold(*j)));
                    for j in others.collect::<Vec<_>>() {
                        this.toggle_tool(&fold(j), cx);
                    }
                    this.toggle_tool(&fold(i), cx);
                }
            },
        );
        row = row.child(
            Button::new(SharedString::from(format!("sent-chip-{key}-{i}")))
                .debug_selector(|| "sent-chip".into())
                .ghost()
                .xsmall()
                .icon(Icon::new(icon).size(px(14.)))
                .label(c.label.clone())
                .text_color(ink)
                .max_w(px(260.))
                .accessibility_label(format!("{what} chip: {}", c.label))
                .when(thread.is_none(), |b| {
                    b.accessibility_expanded(open == Some(i))
                })
                .on_click(click),
        );
    }
    let theme = cx.theme();
    let shown = open.and_then(|i| chips.get(i)).map(|c| {
        let text = match &c.preview {
            Some(t) => t.clone(),
            None => format!("{}: no preview kept.", c.label),
        };
        // The preview is cut; Copy gives the whole text as it was sent.
        let full = c.text.as_ref().map(|t| {
            h_flex()
                .gap_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .when(c.cut, |r| r.child("Preview cut; Copy has the full text."))
                .child(
                    crate::ui::CopyButton::new(SharedString::from(format!("sent-chip-copy-{key}")))
                        .value(t.clone())
                        .tooltip("Copy full text")
                        .accessibility_label(format!("Copy full text: {}", c.label)),
                )
        });
        let preview = div()
            .id(SharedString::from(format!("sent-chip-text-{key}")))
            .debug_selector(|| "sent-chip-text".into())
            .max_h(px(160.))
            .overflow_y_scroll()
            .a11y_scroll_area()
            .p_2()
            .rounded(ui::RADIUS)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .font_family(theme.mono_font_family.clone())
            .text_xs()
            .whitespace_normal()
            .child(ui::shown_text::label("sent-chip-text", text))
            .test_support();
        v_flex().gap_1().children(full).child(preview)
    });
    Some(
        v_flex()
            .gap_1p5()
            .child(row)
            .children(shown)
            .into_any_element(),
    )
}
