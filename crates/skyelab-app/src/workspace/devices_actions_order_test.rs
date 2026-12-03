//! #260 item 5: a booted simulator's buttons lead with what you came for (Screenshot, Open URL…, Install app…) and end
//! with Shut down, drawn as a quiet destructive button (danger ink on a faint tint), never the solid red fill.

use super::devices_names_test::opened;
use crate::ui::ActiveTheme as _;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use gpui::accesskit::Role;

const NAME: &str = "iPhone 17 Pro Max"; // booted in `Sims`

#[gpui::test]
fn shut_down_comes_last_and_quiet(cx: &mut TestAppContext) {
    let cx = opened(cx);
    let mut buttons: Vec<(gpui::Bounds<gpui::Pixels>, String)> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Button) && s.label().is_some_and(|l| l.ends_with(NAME)))
        .map(|s| (s.bounds(), s.label().unwrap_or_default().to_owned()))
        .collect();
    // Reading order: line by line, left to right (the row wraps at the panel's width).
    buttons.sort_by(|a, b| {
        let key = |b: &gpui::Bounds<gpui::Pixels>| (f32::from(b.top()).round() as i64, f32::from(b.left()) as i64);
        key(&a.0).cmp(&key(&b.0))
    });
    let names: Vec<&str> = buttons.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            format!("Screenshot {NAME}"),
            format!("Open URL on {NAME}"),
            format!("Install app on {NAME}"),
            format!("Shut down {NAME}"),
        ],
        "ORDER: Shut down leads"
    );
    let shut = buttons.last().expect("Shut down").0;
    let solid = cx.update(|window, cx| {
        let (danger, scale) = (cx.theme().danger, window.scale_factor());
        window.painted_quads().into_iter().any(|q| {
            let at = q.bounds;
            let center = gpui::point(
                gpui::px((at.origin.x.0 + at.size.width.0 / 2.) / scale),
                gpui::px((at.origin.y.0 + at.size.height.0 / 2.) / scale),
            );
            q.background.as_solid() == Some(danger) && shut.contains(&center)
        })
    });
    assert!(!solid, "LOUD: Shut down is still a solid red fill");
}
