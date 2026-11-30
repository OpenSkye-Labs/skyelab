//! `forward_hit_tests` on real AppKit windows, on the main thread (`harness = false`): stand-in `GPUIWindow` and
//! `GPUIPanel` classes get the forwarder, AppKit's own `NSWindow` and `NSPanel` never do, and nothing happens off the
//! main thread or without an AppKit handle.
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
    if listed() {
        return;
    }
    // Off macOS the function exists and does nothing.
    struct NoHandle;
    impl raw_window_handle::HasWindowHandle for NoHandle {
        fn window_handle(
            &self,
        ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
            Err(raw_window_handle::HandleError::Unavailable)
        }
    }
    assert!(!skyelab_ax_sys::forward_hit_tests(&NoHandle));
    println!("hit_test: off macOS, nothing to do");
}

#[cfg(target_os = "macos")]
fn main() {
    if listed() {
        return;
    }
    macos::run();
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSBackingStoreType, NSPanel, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use raw_window_handle::{
        AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
    };
    use std::ptr::NonNull;

    define_class!(
        // Stands in for gpui-macos's window class, registered under the same name.
        #[unsafe(super(NSWindow))]
        #[name = "GPUIWindow"]
        struct GpuiWindow;
    );

    define_class!(
        #[unsafe(super(NSPanel))]
        #[name = "GPUIPanel"]
        struct GpuiPanel;
    );

    define_class!(
        // A content view whose hit test answers with one known object.
        #[unsafe(super(NSView))]
        #[name = "SkyeHitView"]
        struct HitView;

        impl HitView {
            #[unsafe(method(accessibilityHitTest:))]
            fn hit(&self, _point: NSPoint) -> *mut AnyObject {
                answer()
            }

            // GPUI's focused node, or nil while the view reports none.
            #[unsafe(method(accessibilityFocusedUIElement))]
            fn focused(&self) -> *mut AnyObject {
                if VIEW_HAS_FOCUS.get() { answer() } else { std::ptr::null_mut() }
            }
        }
    );

    thread_local!(static ANSWER: Retained<NSObject> = NSObject::new());
    thread_local!(static VIEW_HAS_FOCUS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) });

    /// The window's focused element, as AppKit asks it for the app's `AXFocusedUIElement`.
    fn focus_of(window: &NSWindow) -> *mut AnyObject {
        // SAFETY: `accessibilityFocusedUIElement` on a window, on the main thread; the answer is +0.
        unsafe { msg_send![window, accessibilityFocusedUIElement] }
    }

    fn answer() -> *mut AnyObject {
        ANSWER.with(|a| Retained::as_ptr(a) as *mut AnyObject)
    }

    /// A window handle naming `view`, as GPUI's windows give one.
    struct Handle(NonNull<std::ffi::c_void>);

    impl HasWindowHandle for Handle {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let raw = RawWindowHandle::AppKit(AppKitWindowHandle::new(self.0));
            // SAFETY: the view outlives every use of the handle in this test.
            Ok(unsafe { WindowHandle::borrow_raw(raw) })
        }
    }

    struct NoHandle;

    impl HasWindowHandle for NoHandle {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            Err(HandleError::Unavailable)
        }
    }

    fn rect() -> NSRect {
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(200., 100.))
    }

    /// A window of `class` (`NSWindow`, `NSPanel` or a subclass) holding a `HitView`, and a handle to that view.
    fn window(mtm: MainThreadMarker, class: &AnyClass) -> (Retained<NSWindow>, Handle) {
        // SAFETY: `class` is NSWindow or a subclass of it, allocated on the main thread.
        let alloc: Allocated<NSWindow> = unsafe { msg_send![class, alloc] };
        // SAFETY: NSWindow's designated initializer on a fresh instance, on the main thread.
        let window: Retained<NSWindow> = unsafe {
            msg_send![
                alloc,
                initWithContentRect: rect(),
                styleMask: NSWindowStyleMask::Titled,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        // SAFETY: the window must stay alive while the test holds it; it isn't released when closed.
        unsafe { window.setReleasedWhenClosed(false) };
        // SAFETY: initWithFrame: on a fresh NSView subclass, main thread.
        let view: Retained<HitView> =
            unsafe { msg_send![super(HitView::alloc(mtm).set_ivars(())), initWithFrame: rect()] };
        let view: Retained<NSView> = Retained::into_super(view);
        window.setContentView(Some(&view));
        let handle = Handle(NonNull::from(&*view).cast());
        (window, handle)
    }

    /// The window's answer for a point on its titlebar (screen coordinates), outside the content view: AppKit's own
    /// answer there isn't the content view's, the forwarder's is.
    fn asked(window: &NSWindow) -> *mut AnyObject {
        let f = window.frame();
        let titlebar = NSPoint::new(f.origin.x + 50., f.origin.y + f.size.height - 8.);
        // SAFETY: `accessibilityHitTest:` on a window, on the main thread; the answer is +0.
        unsafe { msg_send![window, accessibilityHitTest: titlebar] }
    }

    /// The implementation `class` answers `accessibilityHitTest:` with (its own or inherited).
    fn imp_of(class: &AnyClass) -> usize {
        class
            .instance_method(sel!(accessibilityHitTest:))
            .map_or(0, |m| m.implementation() as usize)
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("harness = false runs on the main thread");
        let _app = NSApplication::sharedApplication(mtm);
        let (appkit_window, appkit_panel) = (imp_of(NSWindow::class()), imp_of(NSPanel::class()));
        assert_ne!(appkit_window, 0, "AppKit implements the hit test");

        // AppKit's own classes are never patched, even when passed first.
        let (plain, plain_handle) = window(mtm, NSWindow::class());
        assert!(
            !skyelab_ax_sys::forward_hit_tests(&plain_handle),
            "NSWindow is never patched"
        );
        assert_ne!(
            asked(&plain),
            answer(),
            "a plain NSWindow keeps AppKit's answer"
        );
        let (panel, panel_handle) = window(mtm, NSPanel::class());
        assert!(
            !skyelab_ax_sys::forward_hit_tests(&panel_handle),
            "NSPanel is never patched"
        );
        assert_ne!(
            asked(&panel),
            answer(),
            "a plain NSPanel keeps AppKit's answer"
        );

        // No handle, and a call off the main thread: nothing happens.
        assert!(!skyelab_ax_sys::forward_hit_tests(&NoHandle));
        let (gpui, gpui_handle) = window(mtm, GpuiWindow::class());
        let view = gpui_handle.0.as_ptr() as usize;
        let off_main = std::thread::spawn(move || {
            let handle = Handle(NonNull::new(view as *mut std::ffi::c_void).expect("non-null"));
            skyelab_ax_sys::forward_hit_tests(&handle)
        })
        .join()
        .expect("the thread ran");
        assert!(!off_main, "off the main thread nothing is patched");
        assert_ne!(asked(&gpui), answer(), "not patched yet");
        assert_ne!(
            focus_of(&gpui),
            answer(),
            "AppKit's window doesn't ask its view (#125)"
        );

        // GPUI's window class: patched once, and the window answers with its content view's answer.
        assert!(
            skyelab_ax_sys::forward_hit_tests(&gpui_handle),
            "GPUIWindow gets the method"
        );
        assert_eq!(asked(&gpui), answer(), "the content view answers");
        assert_eq!(
            focus_of(&gpui),
            answer(),
            "the content view names the focused element"
        );
        VIEW_HAS_FOCUS.set(false);
        assert_ne!(
            focus_of(&gpui),
            answer(),
            "no focus in the view: AppKit's answer"
        );
        VIEW_HAS_FOCUS.set(true);
        assert_ne!(
            focus_of(&plain),
            answer(),
            "NSWindow keeps AppKit's focus answer"
        );
        assert!(
            !skyelab_ax_sys::forward_hit_tests(&gpui_handle),
            "a second call adds nothing"
        );
        assert_eq!(asked(&gpui), answer());
        let (second, _) = window(mtm, GpuiWindow::class());
        assert_eq!(
            asked(&second),
            answer(),
            "every window of the class forwards"
        );
        assert_ne!(
            asked(&plain),
            answer(),
            "NSWindow itself still isn't patched"
        );
        assert_eq!(
            imp_of(NSWindow::class()),
            appkit_window,
            "NSWindow keeps AppKit's method"
        );
        assert_ne!(
            imp_of(GpuiWindow::class()),
            appkit_window,
            "GPUIWindow has a method of its own"
        );

        let (gpanel, gpanel_handle) = window(mtm, GpuiPanel::class());
        assert!(
            skyelab_ax_sys::forward_hit_tests(&gpanel_handle),
            "GPUIPanel gets the method"
        );
        assert_eq!(asked(&gpanel), answer());
        assert_ne!(
            asked(&panel),
            answer(),
            "NSPanel itself still isn't patched"
        );
        assert_eq!(
            imp_of(NSPanel::class()),
            appkit_panel,
            "NSPanel keeps AppKit's method"
        );

        // Without a content view the forwarder answers nil.
        gpui.setContentView(None);
        assert!(asked(&gpui).is_null(), "no content view, no answer");
        assert_ne!(
            focus_of(&gpui),
            answer(),
            "no content view: AppKit's focus answer"
        );

        drop((plain, panel, second, gpanel));
        println!("hit_test: passed");
    }
}
