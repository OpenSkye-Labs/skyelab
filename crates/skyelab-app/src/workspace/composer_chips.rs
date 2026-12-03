//! The composer's file chips: an image chip shows its image, decoded once through the shared gate, and opens the
//! viewer (T3's `ComposerImageThumbnail`); one over the limits says why instead.

use super::thread::ThreadView;
use crate::ui;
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
    /// Removable chips for the attached files, above the prompt. An image chip shows the image and opens it in the
    /// viewer (T3's `ComposerImageThumbnail`), or says why it can't.
    pub(super) fn render_attachments(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Before the early return: an emptied composer lets go of its images.
        let thumbs = self.composer.thumbs.of(&self.composer.attachments);
        if self.composer.attachments.is_empty() {
            return None;
        }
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
