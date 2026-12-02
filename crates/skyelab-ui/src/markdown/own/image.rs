//! Images in replies, as the engine shows them: a `data:` URL decoded here (GPUI's loader only fetches) once
//! `image_limits` passes it, else its refusal as text; any other URL handed to GPUI's loader; sized by laying the
//! image out once, a small square while it hasn't loaded; a linked image opens its link.

use super::text::LinkFn;
use crate::image_limits::{self, Refused};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AbsoluteLength, AnyElement, App, AvailableSpace, ClickEvent, DefiniteLength, Image,
    ImageFormat, ImageSource, InteractiveElement as _, IntoElement, MouseButton, ObjectFit,
    ParentElement as _, Pixels, SharedString, Size, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, px, relative, size,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

/// `data:` images decoded once, by URL; those a frame didn't draw are dropped after it.
#[derive(Default)]
pub struct ImageCache {
    decoded: HashMap<String, Option<Result<Arc<Image>, Refused>>>,
    used: HashSet<String>,
}

impl ImageCache {
    pub fn source(&mut self, url: &str) -> ImageSource {
        if !url.starts_with("data:") {
            return SharedString::from(url.to_owned()).into();
        }
        if !self.used.contains(url) {
            self.used.insert(url.to_owned());
        }
        let decoded = match self.decoded.get(url) {
            Some(decoded) => decoded.clone(),
            None => {
                let decoded = data_url_image(url);
                self.decoded.insert(url.to_owned(), decoded.clone());
                decoded
            }
        };
        match decoded {
            Some(Ok(image)) => ImageSource::Image(image),
            Some(Err(refused)) => ImageSource::Image(placeholder(refused)),
            None => SharedString::from(url.to_owned()).into(),
        }
    }

    pub fn sweep(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.decoded.retain(|url, _| used.contains(url));
    }
}

fn data_url_image(url: &str) -> Option<Result<Arc<Image>, Refused>> {
    let data = data_url::DataUrl::process(url).ok()?;
    let mime = data.mime_type();
    let format = ImageFormat::from_mime_type(&format!("{}/{}", mime.type_, mime.subtype))?;
    let (bytes, _) = data.decode_to_vec().ok()?;
    Some(image_limits::image(format, bytes))
}

/// The empty image standing for a refusal, one per reason, so [`refused`] can tell it from a real one.
fn placeholder(refused: Refused) -> Arc<Image> {
    static TOO_LARGE: LazyLock<Arc<Image>> = LazyLock::new(|| Arc::new(Image::empty()));
    static UNREADABLE: LazyLock<Arc<Image>> = LazyLock::new(|| Arc::new(Image::empty()));
    match refused {
        Refused::TooLarge(_) => TOO_LARGE.clone(),
        Refused::Unreadable => UNREADABLE.clone(),
    }
}

/// Why `source` was refused, when it is a refusal's placeholder.
pub(super) fn refused(source: &ImageSource) -> Option<Refused> {
    let ImageSource::Image(image) = source else {
        return None;
    };
    [Refused::TooLarge(None), Refused::Unreadable]
        .into_iter()
        .find(|r| Arc::ptr_eq(image, &placeholder(*r)))
}

/// Opens `url` through the view's link handler, or, without one, in the browser (not on a right click or a long
/// press).
pub(super) fn open_link(
    on_link: &Option<LinkFn>,
    url: &SharedString,
    event: &ClickEvent,
    window: &mut Window,
    cx: &mut App,
) {
    match on_link {
        Some(on_link) => on_link(url, event, window, cx),
        None => {
            let opens = match event {
                ClickEvent::Mouse(click) => {
                    matches!(click.up.button, MouseButton::Left | MouseButton::Middle)
                }
                ClickEvent::Keyboard(_) => true,
                ClickEvent::Touch(touch) => !touch.long_press,
            };
            if opens {
                cx.open_url(url);
            }
        }
    }
}

/// An HTML image's `width` or `height` as the engine reads it: a percentage is relative, anything else pixels.
pub(super) fn length(value: &str) -> Option<DefiniteLength> {
    match value.strip_suffix('%') {
        Some(percent) => percent.parse::<f32>().ok().map(|v| relative(v / 100.)),
        None => value
            .trim_end_matches("px")
            .parse::<f32>()
            .ok()
            .map(|v| px(v).into()),
    }
}

/// The image, `id` among its flow's, `width` and `height` wide and tall where given, opening `link` (a URL and its
/// accessible name) on click.
pub(super) fn element(
    id: usize,
    source: &ImageSource,
    link: Option<(SharedString, SharedString)>,
    (width, height): (Option<DefiniteLength>, Option<DefiniteLength>),
    on_link: Option<LinkFn>,
) -> AnyElement {
    if let Some(refused) = refused(source) {
        // The reason in the image's place, in the reply's own text style.
        return div()
            .id(id)
            .debug_selector(|| "own-image-refused".into())
            .role(gpui::accesskit::Role::Image)
            .aria_label(refused.message())
            .italic()
            .opacity(0.7)
            .child(refused.message())
            .into_any_element();
    }
    let image = img(source.clone())
        .id(id)
        .debug_selector(|| "own-image".into())
        .object_fit(ObjectFit::Contain)
        .max_w(relative(1.))
        .when_some(width, |i, w| i.w(w))
        .when_some(height, |i, h| i.h(h));
    let Some((url, label)) = link else {
        return image.into_any_element();
    };
    let (aux_url, aux_on_link) = (url.clone(), on_link.clone());
    image
        .role(gpui::accesskit::Role::Link)
        .aria_label(label)
        .cursor_pointer()
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            open_link(&on_link, &url, event, window, cx);
        })
        .on_aux_click(move |event, window, cx| {
            cx.stop_propagation();
            open_link(&aux_on_link, &aux_url, event, window, cx);
        })
        .into_any_element()
}

/// The size an image takes in a line `line_height` tall: `width` and `height` when both are given; one of them with
/// the other from the image's ratio; else its own once loaded, or a square of three quarters of the line height.
pub(super) fn measure(
    id: usize,
    source: &ImageSource,
    (width, height): (Option<DefiniteLength>, Option<DefiniteLength>),
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Size<Pixels> {
    let own = if width.is_some() && height.is_some() {
        None
    } else {
        let mut probe = element(id, source, None, (width, height), None);
        Some(probe.layout_as_root(AvailableSpace::min_size(), window, cx))
            .filter(|s| s.width > Pixels::ZERO && s.height > Pixels::ZERO)
    };
    let (base, rem) = (AbsoluteLength::Pixels(line_height), window.rem_size());
    match (
        width.map(|w| w.to_pixels(base, rem)),
        height.map(|h| h.to_pixels(base, rem)),
    ) {
        (Some(w), Some(h)) => size(w, h),
        (Some(w), None) => size(w, own.map_or(line_height, |s| w * (s.height / s.width))),
        (None, Some(h)) => size(own.map_or(h, |s| h * (s.width / s.height)), h),
        (None, None) => own.unwrap_or_else(|| {
            let side = (line_height * 0.75).max(px(1.));
            size(side, side)
        }),
    }
}
