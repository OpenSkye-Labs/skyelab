//! #197: a real GPUI window that is key from the moment it opens names its focused control to Accessibility. That is
//! how a user's launch goes (Finder, the Dock, `open`): the app is active, so its first window is key before GPUI
//! makes AccessKit's adapter, and the adapter thought its view unfocused until the window lost and regained key, so
//! the app answered `AXFocusedUIElement` with the window. A bare binary started from a shell opens its window
//! inactive, which hid this from every live check. macOS only (it needs a window server); elsewhere it does nothing.
#![allow(unsafe_code)]

/// nextest lists a `harness = false` binary with `--list --format terse`, then runs it by name: answer the list with
/// this binary's one test, and run the whole test for any other call.
fn listed() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.iter().any(|a| a == "--list") {
        return false;
    }
    if !args.iter().any(|a| a == "--ignored") {
        println!("{}: test", env!("CARGO_CRATE_NAME"));
    }
    true
}

#[cfg(not(target_os = "macos"))]
fn main() {
    listed();
}

#[cfg(target_os = "macos")]
fn main() {
    if !listed() {
        mac::run();
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::time::{Duration, Instant};

    use gpui::{
        AnyWindowHandle, AppContext as _, AsyncApp, IntoElement, ParentElement as _, Render,
        Styled as _, WindowOptions, div,
    };
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWindow};
    use objc2_foundation::NSString;
    use skyelab_ui::{Button, window_root};

    struct Content;

    impl Render for Content {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            div()
                .size_full()
                .child(Button::new("near").label("Near").on_click(|_, _, _| {}))
        }
    }

    pub fn run() {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(60));
            eprintln!("ax_focus: timed out");
            std::process::exit(2);
        });
        gpui_platform::application().run(|cx| {
            skyelab_ui::init(cx);
            skyelab_ui::bind_keys(cx);
            // Active first, as a launch from Finder or `open` is: the window is then key as it opens.
            let mtm = MainThreadMarker::new().expect("gpui runs this on the main thread");
            let app = NSApplication::sharedApplication(mtm);
            // A bundled app is a regular one; a test binary isn't until it says so, and can't activate before.
            app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
            // `activate` is a request the frontmost app may refuse (it is a shell here); this one is not.
            // SAFETY: NSApplication implements it, taking a BOOL and returning nothing.
            let _: () = unsafe { msg_send![&*app, activateIgnoringOtherApps: true] };
            cx.spawn(async move |cx| {
                let code = match open_and_check(cx).await {
                    Ok(()) => 0,
                    Err(e) => {
                        eprintln!("ax_focus: {e:#}");
                        1
                    }
                };
                std::process::exit(code);
            })
            .detach();
        });
    }

    async fn open_and_check(cx: &mut AsyncApp) -> anyhow::Result<()> {
        let mtm = MainThreadMarker::new().expect("main thread");
        let open = |cx: &mut AsyncApp| {
            let options = WindowOptions {
                show: true,
                focus: true,
                ..WindowOptions::default()
            };
            cx.open_window(options, |window, cx| {
                let content = cx.new(|_| Content).into();
                cx.new(|cx| window_root(content, window, cx))
            })
        };
        // A first window gets the app activated; the second opens while it is active, so it is key as it opens,
        // as a launch from Finder or `open` (and a New Window) is.
        let _first = open(cx)?;
        let until = Instant::now() + Duration::from_secs(10);
        while !NSApplication::sharedApplication(mtm).isActive() {
            anyhow::ensure!(
                Instant::now() < until,
                "the app never became active: this test needs a logged-in window server"
            );
            frames(cx, 50).await;
        }
        let window = open(cx)?;
        check(window.into(), cx).await
    }

    /// What the AX server answers an app's `AXFocusedUIElement` with: NSApp's focused element.
    fn app_focus() -> Option<Retained<AnyObject>> {
        let mtm = MainThreadMarker::new().expect("main thread");
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: NSApplication implements the NSAccessibility method; it returns an autoreleased object or nil.
        unsafe { msg_send![&*app, accessibilityFocusedUIElement] }
    }

    fn describe(el: &AnyObject) -> (String, String) {
        // SAFETY: AppKit and AccessKit elements answer both with an autoreleased NSString or nil.
        let role: Option<Retained<NSString>> = unsafe { msg_send![el, accessibilityRole] };
        let mut label: Option<Retained<NSString>> = unsafe { msg_send![el, accessibilityLabel] };
        if label.as_ref().is_none_or(|l| l.length() == 0) {
            // SAFETY: as above; AccessKit names a button by its title.
            label = unsafe { msg_send![el, accessibilityTitle] };
        }
        (
            role.map(|s| s.to_string()).unwrap_or_default(),
            label.map(|s| s.to_string()).unwrap_or_default(),
        )
    }

    async fn frames(cx: &mut AsyncApp, ms: u64) {
        cx.background_executor()
            .timer(Duration::from_millis(ms))
            .await;
    }

    async fn check(window: AnyWindowHandle, cx: &mut AsyncApp) -> anyhow::Result<()> {
        let mtm = MainThreadMarker::new().expect("main thread");
        let key = || NSApplication::sharedApplication(mtm).keyWindow().is_some();
        let until = Instant::now() + Duration::from_secs(10);
        while !key() {
            anyhow::ensure!(
                Instant::now() < until,
                "the window never became key: this test needs a logged-in window server where the app can activate"
            );
            frames(cx, 50).await;
        }
        cx.update_window(window, |_, window, cx| window.focus_next(cx))?;
        // The first ask turns AccessKit on; GPUI sends the real tree on its next frame.
        let mut last = String::from("nothing");
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            match app_focus() {
                Some(el) if el.downcast_ref::<NSWindow>().is_some() => last = "the window".into(),
                Some(el) => {
                    let (role, label) = describe(&el);
                    if role == "AXButton" && label == "Near" {
                        println!("ax_focus: ok ({role} {label:?})");
                        return Ok(());
                    }
                    last = format!("{role} {label:?}");
                }
                None => last = "nil".into(),
            }
            frames(cx, 100).await;
        }
        anyhow::bail!("the app's focused element is {last}, not the focused button \"Near\"")
    }
}
