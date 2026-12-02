//! #240: a `data:` image in a reply that declares 100000×100000 never reaches GPUI's decoder; the reply draws
//! "Image too large to preview" in its place. Other URLs are never fetched or read from disk.

use super::image::{ImageCache, element, refused};
use crate::image_bombs as bombs;
use gpui::{
    Context, ImageSource, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div,
};
use std::time::{Duration, Instant};

fn data_url(mime: &str, bytes: &[u8]) -> String {
    use base64::Engine as _;
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

#[test]
fn a_bomb_data_url_resolves_to_the_refusal_quickly() {
    let url = data_url("image/png", &bombs::png(100_000, 100_000));
    let mut cache = ImageCache::default();
    let start = Instant::now();
    let source = cache.source(&url);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
    assert!(
        refused(&source).is_some(),
        "the bomb is refused, not handed to GPUI"
    );
    match &source {
        ImageSource::Image(image) => assert!(
            image.bytes().len() < 4096,
            "the placeholder, not the bomb's bytes"
        ),
        _ => panic!("a refused data URL must not fall back to a URL GPUI loads"),
    }
}

#[test]
fn a_gif_frame_bomb_data_url_is_refused() {
    let url = data_url("image/gif", &bombs::gif(1000, 1000, 5000));
    assert!(refused(&ImageCache::default().source(&url)).is_some());
}

#[test]
fn an_svg_data_url_wrapping_a_bomb_is_refused() {
    let url = data_url("image/svg+xml", &bombs::svg_wrapping_png(100_000));
    assert!(refused(&ImageCache::default().source(&url)).is_some());
}

#[test]
fn a_real_data_url_still_draws() {
    let url = data_url("image/png", &bombs::real(image::ImageFormat::Png, 16));
    let source = ImageCache::default().source(&url);
    assert!(refused(&source).is_none());
    assert!(matches!(source, ImageSource::Image(_)));
}

struct One(ImageSource);

impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(element(0, &self.0, None, (None, None), None))
    }
}

#[gpui::test]
fn the_refusal_draws_its_text(cx: &mut TestAppContext) {
    let url = data_url("image/png", &bombs::png(100_000, 100_000));
    let source = ImageCache::default().source(&url);
    let (_, cx) = cx.add_window_view(|_, _| One(source));
    cx.run_until_parked();
    let cx: &mut VisualTestContext = cx;
    assert!(
        cx.debug_bounds("own-image-refused").is_some(),
        "the placeholder text is drawn"
    );
    assert!(
        cx.debug_bounds("own-image").is_none(),
        "no img() for the bomb"
    );
}

#[test]
fn a_file_url_is_left_to_the_loader_which_has_no_http_client() {
    // Not a data URL: handed on as a URI. gpui's default client (skyelab never sets one) fetches nothing.
    let source = ImageCache::default().source("file:///tmp/bomb.png");
    assert!(refused(&source).is_none());
    assert!(matches!(
        source,
        ImageSource::Resource(gpui::Resource::Uri(_))
    ));
}
