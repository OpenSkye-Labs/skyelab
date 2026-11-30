use super::{icons, provider_logo};
use gpui::{Hsla, Pixels};

const BRAND_MARK: &str = "icons/skyelab-mark.svg";

const PEEK_MARK: &str = "icons/skyelab-peek.svg";

pub fn brand_mark(size: Pixels, color: Hsla) -> gpui::Svg {
    brand_svg(BRAND_MARK, size, color)
}

pub fn peek_mark(size: Pixels, color: Hsla) -> gpui::Svg {
    brand_svg(PEEK_MARK, size, color)
}

fn brand_svg(path: &'static str, size: Pixels, color: Hsla) -> gpui::Svg {
    use gpui::Styled as _;

    gpui::svg()
        .path(path)
        .w(size)
        .h(size)
        .flex_shrink_0()
        .text_color(color)
}

/// SkyeLab's artwork: the brand marks, our icons and the provider logos. Nothing else is served.
pub struct AppAssets;

impl gpui::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let bytes = match path {
            BRAND_MARK => Some(include_bytes!("../icons/mark.svg").as_slice()),
            PEEK_MARK => Some(include_bytes!("../icons/peek.svg").as_slice()),
            _ => icons::bytes(path).or_else(|| provider_logo::bytes(path)),
        };
        Ok(bytes.map(std::borrow::Cow::Borrowed))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        let mut paths: Vec<gpui::SharedString> = icons::PATHS
            .iter()
            .chain(provider_logo::PATHS)
            .copied()
            .chain([BRAND_MARK, PEEK_MARK])
            .filter(|asset| asset.starts_with(path))
            .map(gpui::SharedString::from)
            .collect();
        paths.sort();
        Ok(paths)
    }
}
