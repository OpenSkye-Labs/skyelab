//! The composer's attachments: images in a tray of thumbnails, decoded once through the shared gate, each opening the
//! viewer (T3's `ComposerImageThumbnail`), or saying why not when over the limits. Other files are chips inline in the
//! prompt (`composer_inline.rs`); one without a chip there (given back by the queue or a refused send) shows here.

use super::thread::ThreadView;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::image_limits::Refused;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, ObjectFit, SharedString, div, img, prelude::*, px};
use skyelab_agent::Attachment;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

impl ThreadView {
    /// The attached files above the prompt: images as a tray of square thumbnails, each with its own × (T3's
    /// `ComposerAttachmentMediaRow`), then other files with no chip in the prompt as removable chips. A tile opens its
    /// image in the viewer, or says why it can't.
    pub(super) fn render_attachments(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Before the early return: an emptied composer lets go of its images.
        let thumbs = self.composer.thumbs.of(&self.composer.attachments);
        if self.composer.attachments.is_empty() {
            return None;
        }
        let (mut tiles, mut chips) = (Vec::new(), Vec::new());
        let prompt = self.prompt.read(cx).value();
        for (ix, (a, thumb)) in self.composer.attachments.iter().zip(thumbs).enumerate() {
            let name = SharedString::from(a.name.clone());
            match thumb {
                Some(thumb) => tiles.push(self.render_tile(ix, name, thumb, cx)),
                None if prompt.contains(&super::composer_inline::file_marker(&a.name)) => {}
                None => chips.push(self.render_chip(ix, name, cx)),
            }
        }
        if tiles.is_empty() && chips.is_empty() {
            return None;
        }
        let row = || h_flex().flex_wrap().items_center().gap_2();
        Some(
            // Two rows of tiles, then it scrolls: many images never push the prompt and Send out of the window.
            v_flex()
                .id("composer-attachments")
                .debug_selector(|| "composer-attachments".into())
                .max_h(px(160.))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .gap_2()
                .px_3()
                .pt_3()
                .when(!tiles.is_empty(), |d| d.child(row().children(tiles)))
                .when(!chips.is_empty(), |d| {
                    d.child(row().gap_1p5().children(chips))
                })
                .into_any_element(),
        )
    }

    /// One image in the tray: a 64 px square of the image (or why it can't be shown) with a × at its corner.
    fn render_tile(
        &self,
        ix: usize,
        name: SharedString,
        thumb: Result<Arc<gpui::Image>, Refused>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let tile = div()
            .id(SharedString::from(format!("attachment-{ix}")))
            .debug_selector(|| "composer-image-tile".into())
            .relative()
            .flex_none()
            .size(px(64.))
            .rounded(ui::RADIUS)
            .overflow_hidden()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background);
        let tile = match thumb {
            Ok(image) => tile
                .role(gpui::accesskit::Role::Button)
                .aria_label(format!("Open image {name}"))
                .cursor_pointer()
                .child(
                    div()
                        .debug_selector(|| "composer-image-thumb".into())
                        .size_full()
                        .child(img(image.clone()).size_full().object_fit(ObjectFit::Cover)),
                )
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
            Err(refused) => {
                let why = crate::workspace::image_viewer::refused_why(refused);
                tile.role(gpui::accesskit::Role::Image)
                    .aria_label(format!("Image {name}, {}", why.to_lowercase()))
                    .tooltip(ui::Tooltip::text(format!("{name}: {why}")))
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(SkyeIcon::Image)
                                    .size_4()
                                    .text_color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(|| "composer-image-refused".into())
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .px_1()
                            .bg(theme.background.opacity(0.85))
                            .text_size(ui::MICRO)
                            .text_color(theme.foreground)
                            .truncate()
                            .child(why),
                    )
            }
        };
        tile.test_support()
            .child(
                div()
                    .absolute()
                    .top_1()
                    .right_1()
                    .child(self.remove_button(ix, &name, cx).secondary()),
            )
            .into_any_element()
    }

    /// One file other than an image: its icon and name, and a ×.
    fn render_chip(&self, ix: usize, name: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .id(SharedString::from(format!("attachment-{ix}")))
            .debug_selector(|| "composer-file-chip".into())
            .role(gpui::accesskit::Role::Group)
            .aria_label(format!("Attachment {name}"))
            .max_w(px(220.))
            .h(px(28.))
            .pl_2()
            .gap_1()
            .rounded(ui::RADIUS)
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .text_size(ui::META)
            .child(
                Icon::new(SkyeIcon::File)
                    .size_3()
                    .text_color(theme.muted_foreground),
            )
            .child(div().min_w_0().truncate().child(name.clone()))
            .test_support()
            .child(self.remove_button(ix, &name, cx).ghost())
            .into_any_element()
    }

    fn remove_button(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> Button {
        Button::new(SharedString::from(format!("remove-attachment-{ix}")))
            .xsmall()
            .icon(Icon::new(SkyeIcon::X))
            .tooltip("Remove")
            .accessibility_label(format!("Remove {name}"))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.remove_attachment(ix, cx);
                this.restore_draft(window, cx);
            }))
    }
}

/// The composer's image thumbnails, kept between draws: making a GPUI image hashes and copies every byte.
#[derive(Default)]
pub(crate) struct Thumbs(RefCell<HashMap<u64, Thumb>>);

type Thumb = Option<Result<Arc<gpui::Image>, Refused>>;

impl Thumbs {
    /// The images held now, for tests.
    #[cfg(all(test, unix))] // its tests run the fake agent, a shell script
    pub(crate) fn held(&self) -> Vec<Arc<gpui::Image>> {
        self.0
            .borrow()
            .values()
            .filter_map(|t| t.clone()?.ok())
            .collect()
    }

    /// Each attachment's thumbnail, made on its first draw; ones no longer attached are dropped.
    fn of(&self, attachments: &[Attachment]) -> Vec<Thumb> {
        let mut kept = self.0.borrow_mut();
        let mut next = HashMap::new();
        let out = attachments
            .iter()
            .map(|a| {
                let key = thumb_key(a);
                // The same image attached twice shares one entry.
                next.entry(key)
                    .or_insert_with(|| {
                        kept.remove(&key)
                            .unwrap_or_else(|| crate::workspace::image_viewer::image_of(a))
                    })
                    .clone()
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
