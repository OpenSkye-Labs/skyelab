use super::devices::{DeviceSource, DevicesPanel};
use gpui::TestAppContext;
use skyelab_devices::{Device, Listing};
use std::sync::Arc;

struct Fake;
impl DeviceSource for Fake {
    fn list(&self) -> Listing {
        Listing { ios: Ok(Vec::new()), android: Ok(Vec::new()) }
    }
    fn boot(&self, _: &Device) -> anyhow::Result<()> { Ok(()) }
    fn shutdown(&self, _: &Device) -> anyhow::Result<()> { Ok(()) }
    fn install(&self, _: &Device, _: &std::path::Path) -> anyhow::Result<()> { Ok(()) }
    fn open_url(&self, _: &Device, _: &str) -> anyhow::Result<()> { Ok(()) }
    fn input(&self, _: &Device, _: &skyelab_devices::Input) -> anyhow::Result<()> { Ok(()) }
    fn screenshot(&self, _: &Device) -> anyhow::Result<Vec<u8>> { anyhow::bail!("unused") }
}

#[gpui::test]
fn a_bomb_screenshot_is_dropped_and_a_good_one_clears_the_error(cx: &mut TestAppContext) {
    let (panel, cx) = cx.add_window_view(|window, cx| DevicesPanel::new(Arc::new(Fake), window, cx));
    cx.run_until_parked();
    let id = "emulator-5554";
    let real = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    panel.update(cx, |p, cx| {
        p.show_screenshot(id, real.clone(), cx);
        let start = std::time::Instant::now();
        p.show_screenshot(id, crate::ui::image_bombs::png(100_000, 100_000), cx);
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    });
    panel.read_with(cx, |p, _| {
        let ops = &p.ops[id];
        assert!(ops.screenshot.is_none(), "the bomb isn't kept, nor the shot before it");
        assert_eq!(ops.error.as_deref(), Some("The screenshot is too large to preview"));
    });
    panel.update(cx, |p, cx| p.show_screenshot(id, real, cx));
    panel.read_with(cx, |p, _| {
        let ops = &p.ops[id];
        assert!(ops.screenshot.is_some(), "the good shot is kept");
        assert_eq!(ops.error, None, "the refusal is cleared");
    });
}
