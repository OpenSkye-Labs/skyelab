//! The large image dialog (T3's `chat/ExpandedImageDialog.tsx`): an image the thread still holds, on the dimmed
//! backdrop, fitted to the window, with zoom steps over that fit. Esc or a click on the backdrop closes it
//! (the old kit's `Dialog`). Sources: a user message's image attachments (kept with the thread in the store, #252)
//! and the Preview tab's image file.

use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::image_limits::Refused;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, App, AppContext as _, Context, Image, ImageFormat, ImageSource, IntoElement,
    ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use skyelab_agent::{Attachment, AttachmentKind};
use std::sync::Arc;

/// Zoom steps over the fitted size; step 0 is Fit.
pub(in crate::workspace) const ZOOMS: [f32; 6] = [1.0, 1.5, 2.0, 3.0, 4.0, 6.0];

/// A sent message's images, named, for its thumbnails.
pub(in crate::workspace) type Sent = Vec<(SharedString, Result<Arc<Image>, Refused>)>;

/// The image attachments of a message, as the viewer shows them. Other kinds are left out.
pub(in crate::workspace) fn images_of(attachments: &[Attachment]) -> Sent {
    attachments
        .iter()
        .filter_map(|a| Some((a.name.clone().into(), image_of(a)?)))
        .collect()
}

/// A message's image attachments as the store keeps them with its thread (#252).
pub(in crate::workspace) fn to_store(
    shown: &str,
    attachments: &[Attachment],
) -> Vec<skyelab_store::SentImage> {
    attachments
        .iter()
        .filter(|a| matches!(a.kind, AttachmentKind::Image(_)))
        .map(|a| skyelab_store::SentImage {
            shown: shown.to_owned(),
            name: a.name.clone(),
            data: a.data.clone(),
            saved_at: 0,
        })
        .collect()
}

/// Keeps `images` with thread `thread`. Best effort: a store that refuses them leaves the message's file names.
pub(in crate::workspace) fn save(
    store: &super::SharedStore,
    thread: i64,
    images: &[skyelab_store::SentImage],
) {
    if let Err(e) = super::lock(store).and_then(|s| s.save_sent_images(thread, images)) {
        eprintln!("skyelab: the sent images weren't kept: {e:#}");
    }
}

/// Stored sent images by message, as the thumbnails draw them: each checked again as an attachment (its size cap
/// and kind by content) and decoded through the image limits.
pub(in crate::workspace) fn from_store(
    rows: Vec<skyelab_store::SentImage>,
) -> std::collections::HashMap<String, Sent> {
    // A message sent again with the same text shows the later send's images, as `keep_images` keeps them.
    let mut by: std::collections::HashMap<String, (i64, Sent)> = Default::default();
    for r in rows {
        let Ok(a) = Attachment::new(r.name, r.data) else {
            continue;
        };
        if let Some(image) = image_of(&a) {
            let (at, sent) = by.entry(r.shown).or_insert((r.saved_at, Vec::new()));
            if *at != r.saved_at {
                (*at, *sent) = (r.saved_at, Vec::new());
            }
            sent.push((a.name.into(), image));
        }
    }
    by.into_iter()
        .map(|(shown, (_, sent))| (shown, sent))
        .collect()
}

/// An image attachment as GPUI may draw it, through the shared decode gate; `None` for other kinds.
pub(in crate::workspace) fn image_of(a: &Attachment) -> Option<Result<Arc<Image>, Refused>> {
    match a.kind {
        AttachmentKind::Image(mime) => {
            let format = ImageFormat::from_mime_type(mime)?;
            Some(crate::ui::image_limits::image(format, a.data.clone()))
        }
        _ => None,
    }
}

/// What a tile shows in place of an image it won't decode.
pub(in crate::workspace) fn refused_why(refused: Refused) -> &'static str {
    match refused {
        Refused::TooLarge(_) => "Too large to preview",
        Refused::Unreadable => "Can't be previewed",
    }
}

/// A shown prompt (`shown_prompt`) without the names of the images its bubble draws: they'd show twice (#248).
/// Other files keep their "Attached:" line.
pub(in crate::workspace) fn without_images(shown: &str, images: &Sent) -> String {
    let (text, files) = match shown.rsplit_once("\n\nAttached: ") {
        Some((text, files)) => (text, files),
        None => match shown.strip_prefix("Attached: ") {
            Some(files) => ("", files),
            None => return shown.to_owned(),
        },
    };
    // Image names are matched whole before splitting, so a name holding ", " is still dropped (longest first).
    let mut names: Vec<&str> = images.iter().map(|(name, _)| name.as_ref()).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut rest: Vec<&str> = Vec::new();
    let mut left = files;
    while !left.is_empty() {
        if let Some(name) = names
            .iter()
            .find(|n| left == **n || left.strip_prefix(**n).is_some_and(|t| t.starts_with(", ")))
        {
            left = left[name.len()..].strip_prefix(", ").unwrap_or("");
            continue;
        }
        let (head, tail) = left.split_once(", ").unwrap_or((left, ""));
        rest.push(head);
        left = tail;
    }
    match (text.is_empty(), rest.is_empty()) {
        (_, true) => text.to_owned(),
        (true, false) => format!("Attached: {}", rest.join(", ")),
        (false, false) => format!("{text}\n\nAttached: {}", rest.join(", ")),
    }
}

/// The next zoom step from `ix` toward `dir` (−1 out, +1 in), held at the ends.
pub(in crate::workspace) fn zoom_step(ix: usize, dir: i32) -> usize {
    ix.saturating_add_signed(dir as isize).min(ZOOMS.len() - 1)
}

pub(in crate::workspace) struct ImageViewer {
    /// Bytes, never a path: GPUI caches a path's image for the session, so an edited file would show stale.
    shown: Arc<Image>,
    name: SharedString,
    zoom: usize,
}

impl ImageViewer {
    fn zoom(&mut self, dir: i32, cx: &mut Context<Self>) {
        self.zoom = if dir == 0 {
            0
        } else {
            zoom_step(self.zoom, dir)
        };
        cx.notify();
    }
}

/// Opens `shown` in the dialog over the window.
pub(in crate::workspace) fn open(
    shown: Arc<Image>,
    name: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let viewer = cx.new(|_| ImageViewer {
        shown,
        name: name.clone(),
        zoom: 0,
    });
    let label = SharedString::from(format!("Image: {name}"));
    crate::ui::open_dialog(window, cx, move |dialog, window, _| {
        let viewer = viewer.clone();
        dialog
            .accessibility_label(label.clone())
            .w(window.viewport_size().width * 0.92)
            .margin_top(px(24.))
            .p_2()
            .close_button(false)
            .content(move |content, _, _| content.child(viewer.clone()))
    });
}

impl Render for ImageViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("ImageViewer");
        let theme = cx.theme();
        let viewport = window.viewport_size();
        let (w, h) = (viewport.width * 0.92 - px(16.), viewport.height * 0.8);
        let z = ZOOMS[self.zoom];
        let label = format!("{}%", (z * 100.) as u32);
        let button = |id: &'static str, icon: Icon, tip: &'static str| {
            Button::new(id).ghost().xsmall().icon(icon).tooltip(tip)
        };
        v_flex()
            .id("image-viewer")
            .gap_2()
            .child(
                h_flex()
                    .h(px(28.))
                    .px_1()
                    .gap_1()
                    .text_size(ui::META)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(self.name.clone()),
                    )
                    .child(
                        button("image-zoom-out", Icon::new(SkyeIcon::Minus), "Zoom out")
                            .disabled(self.zoom == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.zoom(-1, cx))),
                    )
                    .child(
                        div()
                            .w(px(40.))
                            .text_center()
                            .text_color(theme.muted_foreground)
                            .child(label),
                    )
                    .child(
                        button("image-zoom-in", Icon::new(SkyeIcon::Plus), "Zoom in")
                            .disabled(self.zoom == ZOOMS.len() - 1)
                            .on_click(cx.listener(|this, _, _, cx| this.zoom(1, cx))),
                    )
                    .child(
                        Button::new("image-fit")
                            .ghost()
                            .xsmall()
                            .label("Fit")
                            .on_click(cx.listener(|this, _, _, cx| this.zoom(0, cx))),
                    )
                    .child(
                        button("image-close", Icon::new(SkyeIcon::X), "Close (Esc)")
                            .on_click(|_, window, cx| crate::ui::close_dialog(window, cx)),
                    ),
            )
            .child(
                div()
                    .id("image-viewer-body")
                    .w(w)
                    .h(h)
                    .rounded(ui::RADIUS)
                    .bg(theme.muted)
                    // Centered while it fits; zoomed, it starts at the top left so every edge scrolls into view.
                    .map(|el| match self.zoom {
                        0 => el.flex().items_center().justify_center(),
                        _ => el.overflow_scroll().a11y_scroll_area(),
                    })
                    // img() takes its height from its width and aspect ratio: max_h keeps it to the box.
                    .child(
                        img(self.shown.clone())
                            .flex_none()
                            .w(w * z)
                            .h(h * z)
                            .max_h(h * z)
                            .object_fit(ObjectFit::Contain),
                    ),
            )
    }
}

/// A message's image thumbnails, inside its bubble; a click opens the image in the viewer.
pub(in crate::workspace) fn thumbnails(id: u64, images: &Sent, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_1p5()
        .children(images.iter().enumerate().map(|(i, (name, image))| {
            let (name, image) = (name.clone(), image.clone());
            let image = match image {
                Ok(image) => image,
                Err(refused) => return refused_tile(id, i, &name, refused, cx),
            };
            div()
                .id(SharedString::from(format!("sent-image-{id}-{i}")))
                .role(gpui::accesskit::Role::Button)
                .aria_label(format!("Open image {name}"))
                .size(px(72.))
                .rounded(ui::RADIUS)
                .overflow_hidden()
                .cursor_pointer()
                .child(
                    img(ImageSource::from(image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .on_click(move |_, window, cx| open(image.clone(), name.clone(), window, cx))
                .test_support()
                .into_any_element()
        }))
        .into_any_element()
}

fn refused_tile(id: u64, i: usize, name: &str, refused: Refused, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let why = refused_why(refused);
    div()
        .id(SharedString::from(format!("sent-image-{id}-{i}")))
        .debug_selector(|| "sent-image-refused".into())
        .role(gpui::accesskit::Role::Image)
        .aria_label(format!("Image {name}, {}", why.to_lowercase()))
        .size(px(72.))
        .p_1()
        .rounded(ui::RADIUS)
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .text_color(theme.muted_foreground)
        .flex()
        .items_center()
        .justify_center()
        .text_center()
        .text_xs()
        // A fixed width to wrap at: the timeline lays rows out at max-content, where `w_full` gives none.
        .child(
            div()
                .w(px(64.))
                .debug_selector(|| "sent-image-refused-text".into())
                .child(why),
        )
        .test_support()
        .into_any_element()
}

impl super::thread::ThreadView {
    /// Keeps a sent message's images for its thumbnails.
    // shortcut: keyed by the message's shown text, so two identical messages show the later one's images; key by
    // row if that ever matters.
    pub(in crate::workspace) fn keep_images(&mut self, shown: &str, attachments: &[Attachment]) {
        let images = images_of(attachments);
        if !images.is_empty() {
            self.sent_images.insert(shown.to_owned(), images);
        }
    }
}
