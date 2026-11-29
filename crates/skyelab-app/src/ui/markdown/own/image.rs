//! Images in replies, as the engine shows them: a `data:` URL decoded here (GPUI's loader only fetches), any other
//! URL handed to GPUI's loader; sized by laying the image out once, a small square while it hasn't loaded; a linked
//! image opens its link.

use super::text::LinkFn;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AvailableSpace, ClickEvent, Image, ImageFormat, ImageSource,
    InteractiveElement as _, IntoElement, MouseButton, ObjectFit, Pixels, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, img, px, relative,
    size,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// `data:` images decoded once, by URL; those a frame didn't draw are dropped after it.
#[derive(Default)]
pub(crate) struct ImageCache {
    decoded: HashMap<String, Option<Arc<Image>>>,
    used: HashSet<String>,
}

impl ImageCache {
    pub fn source(&mut self, url: &str) -> ImageSource {
        self.used.insert(url.to_owned());
        let decoded = self
            .decoded
            .entry(url.to_owned())
            .or_insert_with(|| data_url_image(url))
            .clone();
        match decoded {
            Some(image) => ImageSource::Image(image),
            None => SharedString::from(url.to_owned()).into(),
        }
    }

    pub fn sweep(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.decoded.retain(|url, _| used.contains(url));
    }
}

fn data_url_image(url: &str) -> Option<Arc<Image>> {
    let data = data_url::DataUrl::process(url).ok()?;
    let mime = data.mime_type();
    let format = ImageFormat::from_mime_type(&format!("{}/{}", mime.type_, mime.subtype))?;
    let (bytes, _) = data.decode_to_vec().ok()?;
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// Opens `url` through the view's link handler, or, without one, in the browser for a left or middle click.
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

/// The image, `id` among its flow's, at `at` (its own size when none), opening `link` on click.
pub(super) fn element(
    id: usize,
    source: &ImageSource,
    link: Option<SharedString>,
    at: Option<Size<Pixels>>,
    on_link: Option<LinkFn>,
) -> AnyElement {
    let image = img(source.clone())
        .id(id)
        .debug_selector(|| "own-image".into())
        .object_fit(ObjectFit::Contain)
        .max_w(relative(1.))
        .when_some(at, |i, s| i.w(s.width).h(s.height));
    let Some(url) = link else {
        return image.into_any_element();
    };
    let (aux_url, aux_on_link) = (url.clone(), on_link.clone());
    image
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

/// The size an image takes in a line `line_height` tall: its own once loaded, else a square of three quarters of it.
pub(super) fn measure(
    id: usize,
    source: &ImageSource,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Size<Pixels> {
    let mut probe = img(source.clone())
        .id(id)
        .object_fit(ObjectFit::Contain)
        .max_w(relative(1.))
        .into_any_element();
    let measured = probe.layout_as_root(AvailableSpace::min_size(), window, cx);
    if measured.width > Pixels::ZERO && measured.height > Pixels::ZERO {
        measured
    } else {
        let side = (line_height * 0.75).max(px(1.));
        size(side, side)
    }
}
