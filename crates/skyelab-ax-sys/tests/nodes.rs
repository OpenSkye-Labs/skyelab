//! `patch_nodes` on a stand-in for AccessKit's node class, on the main thread (`harness = false`, #125): a folder row
//! gets AXDisclosing (read from its description, set by a press), a file row doesn't, an element whose id starts with
//! `MENU_ID_PREFIX` lists AXShowMenu and answers it with a right press at its centre, and every other question still
//! gets AccessKit's own answer.
#![allow(unsafe_code)]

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
    assert!(
        !skyelab_ax_sys::patch_nodes(),
        "off macOS nothing is patched"
    );
    assert_eq!(
        skyelab_ax_sys::disclosed("folder, expanded, level 1"),
        Some(true)
    );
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
    use objc2::runtime::{AnyObject, Bool, NSObject, Sel};
    use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSBackingStoreType, NSEvent, NSWindow, NSWindowStyleMask};
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
    use std::cell::{Cell, RefCell};

    thread_local! {
        static HELP: RefCell<String> = const { RefCell::new(String::new()) };
        static ID: RefCell<String> = const { RefCell::new(String::new()) };
        static PRESSES: Cell<u32> = const { Cell::new(0) };
        static LEGACY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static SENT: RefCell<Vec<(usize, isize, Option<NSPoint>)>> = const { RefCell::new(Vec::new()) };
        static WINDOW: RefCell<Option<Retained<NSWindow>>> = const { RefCell::new(None) };
        /// The node's frame and its parent's (the part of a list on screen), from the window's origin.
        static FRAME: Cell<(f64, f64, f64, f64)> = const { Cell::new((20., 30., 100., 20.)) };
        static PARENT_FRAME: Cell<(f64, f64, f64, f64)> = const { Cell::new((0., 0., 300., 200.)) };
        static PARENT: RefCell<Option<Retained<Parent>>> = const { RefCell::new(None) };
    }

    /// A frame from the window's origin, in screen coordinates.
    fn on_window((x, y, w, h): (f64, f64, f64, f64)) -> NSRect {
        let origin = WINDOW
            .with(|w| w.borrow().as_ref().map(|w| w.frame().origin))
            .unwrap_or(NSPoint::new(0., 0.));
        NSRect::new(NSPoint::new(origin.x + x, origin.y + y), NSSize::new(w, h))
    }

    fn set(help: &str, id: &str) {
        HELP.with(|h| *h.borrow_mut() = help.into());
        ID.with(|i| *i.borrow_mut() = id.into());
    }

    define_class!(
        // Stands in for accesskit_macos's node class, registered under the same name, with the methods ours wrap.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "AccessKitNode"]
        struct Node;

        impl Node {
            #[unsafe(method_id(accessibilityHelp))]
            fn help(&self) -> Option<Retained<NSString>> {
                Some(NSString::from_str(&HELP.with(|h| h.borrow().clone())))
            }

            #[unsafe(method_id(accessibilityIdentifier))]
            fn identifier(&self) -> Option<Retained<NSString>> {
                Some(NSString::from_str(&ID.with(|i| i.borrow().clone())))
            }

            #[unsafe(method(isAccessibilitySelectorAllowed:))]
            fn allowed(&self, selector: Sel) -> bool {
                selector == sel!(accessibilityPerformPress)
            }

            #[unsafe(method(accessibilityPerformPress))]
            fn press(&self) -> bool {
                PRESSES.set(PRESSES.get() + 1);
                true
            }

            #[unsafe(method_id(accessibilityActionNames))]
            fn names(&self) -> Retained<NSArray<NSString>> {
                NSArray::from_retained_slice(&[NSString::from_str("AXScrollToVisible")])
            }

            #[unsafe(method(accessibilityPerformAction:))]
            fn perform(&self, action: &NSString) {
                LEGACY.with(|l| l.borrow_mut().push(action.to_string()));
            }

            #[unsafe(method_id(accessibilityWindow))]
            fn window(&self) -> Option<Retained<AnyObject>> {
                WINDOW.with(|w| w.borrow().clone().map(Retained::into_super).map(Retained::into_super).map(Retained::into_super))
            }

            #[unsafe(method(accessibilityFrame))]
            fn frame(&self) -> NSRect {
                on_window(FRAME.get())
            }

            #[unsafe(method_id(accessibilityParent))]
            fn parent(&self) -> Option<Retained<AnyObject>> {
                PARENT.with(|p| p.borrow().clone().map(Retained::into_super).map(Retained::into_super))
            }
        }
    );

    define_class!(
        // The node's parent: a scroll area whose frame is the part of the list on screen; its parent is the window.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "SkyeParentNode"]
        struct Parent;

        impl Parent {
            #[unsafe(method(accessibilityFrame))]
            fn frame(&self) -> NSRect {
                on_window(PARENT_FRAME.get())
            }

            #[unsafe(method_id(accessibilityParent))]
            fn parent(&self) -> Option<Retained<AnyObject>> {
                WINDOW.with(|w| w.borrow().clone().map(Retained::into_super).map(Retained::into_super).map(Retained::into_super))
            }
        }
    );

    define_class!(
        // Records what reaches it instead of handling it.
        #[unsafe(super(NSWindow))]
        #[name = "SkyeRecordingWindow"]
        struct Recording;

        impl Recording {
            #[unsafe(method(sendEvent:))]
            fn send(&self, event: &NSEvent) {
                SENT.with(|s| s.borrow_mut().push((event.r#type().0, event.buttonNumber(), event.window(MainThreadMarker::from(self)).map(|_| event.locationInWindow()))));
            }
        }
    );

    fn allowed(node: &Node, sel: Sel) -> bool {
        // SAFETY: the method takes a selector and returns a BOOL.
        let b: Bool = unsafe { msg_send![node, isAccessibilitySelectorAllowed: sel] };
        b.as_bool()
    }

    fn disclosed(node: &Node) -> bool {
        // SAFETY: added by `patch_nodes`, returning a BOOL.
        let b: Bool = unsafe { msg_send![node, isAccessibilityDisclosed] };
        b.as_bool()
    }

    fn set_disclosed(node: &Node, open: bool) {
        // SAFETY: added by `patch_nodes`; takes a BOOL and returns nothing.
        let _: () = unsafe { msg_send![node, setAccessibilityDisclosed: Bool::new(open)] };
    }

    fn show_menu(node: &Node) -> bool {
        // SAFETY: added by `patch_nodes`; returns a BOOL.
        let b: Bool = unsafe { msg_send![node, accessibilityPerformShowMenu] };
        b.as_bool()
    }

    fn perform(node: &Node, action: &str) {
        // SAFETY: the stand-in's (patched) legacy action method takes an NSString and returns nothing.
        let _: () =
            unsafe { msg_send![node, accessibilityPerformAction: &*NSString::from_str(action)] };
    }

    fn new_node(mtm: MainThreadMarker) -> Retained<Node> {
        // SAFETY: NSObject's init on a fresh instance of the stand-in class, on the main thread.
        unsafe { msg_send![super(Node::alloc(mtm).set_ivars(())), init] }
    }

    /// A titled window of the recording class over `frame`, kept alive by the caller.
    fn recording_window(frame: NSRect) -> Retained<Recording> {
        // SAFETY: allocating an NSWindow subclass on the main thread (`run` holds the marker).
        let alloc: Allocated<Recording> = unsafe { msg_send![Recording::class(), alloc] };
        // SAFETY: NSWindow's designated initializer on that fresh instance.
        let window: Retained<Recording> = unsafe {
            msg_send![alloc, initWithContentRect: frame, styleMask: NSWindowStyleMask::Titled,
                backing: NSBackingStoreType::Buffered, defer: false]
        };
        // SAFETY: the test holds the window; it must not be released when closed.
        unsafe { window.setReleasedWhenClosed(false) };
        window
    }

    fn names(node: &Node) -> Vec<String> {
        // SAFETY: returns an autoreleased array of strings.
        let a: Retained<NSArray<NSString>> = unsafe { msg_send![node, accessibilityActionNames] };
        a.to_vec().iter().map(|s| s.to_string()).collect()
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("harness = false runs on the main thread");
        let _app = NSApplication::sharedApplication(mtm);
        assert!(
            !skyelab_ax_sys::patch_nodes(),
            "no node class yet: nothing to patch"
        );

        let node = new_node(mtm);
        assert!(
            !allowed(&node, sel!(accessibilityPerformShowMenu)),
            "unpatched: no ShowMenu"
        );
        assert!(skyelab_ax_sys::patch_nodes(), "the class exists: patched");
        assert!(skyelab_ax_sys::patch_nodes(), "a second call is a no-op");

        // A file row: no disclosure, no menu; AccessKit's own answers stand.
        set("file, level 1", "file-tree-row");
        assert!(!allowed(&node, sel!(isAccessibilityDisclosed)));
        assert!(!allowed(&node, sel!(setAccessibilityDisclosed:)));
        assert!(!allowed(&node, sel!(accessibilityPerformShowMenu)));
        assert!(
            allowed(&node, sel!(accessibilityPerformPress)),
            "AccessKit's answer"
        );
        assert!(
            !allowed(&node, sel!(accessibilityPerformPick)),
            "AccessKit's answer"
        );
        assert_eq!(names(&node), ["AXScrollToVisible"]);
        set_disclosed(&node, true);
        assert_eq!(PRESSES.get(), 0, "a file row is never pressed to open");

        // A closed folder row: disclosed false, opening it presses it once, asking for its state again doesn't.
        set("folder, collapsed, level 2", "");
        assert!(allowed(&node, sel!(isAccessibilityDisclosed)));
        assert!(allowed(&node, sel!(setAccessibilityDisclosed:)));
        assert!(!disclosed(&node));
        set_disclosed(&node, false);
        assert_eq!(PRESSES.get(), 0, "already closed");
        set_disclosed(&node, true);
        assert_eq!(PRESSES.get(), 1, "opened by one press");
        set("folder, expanded, level 2", "");
        assert!(disclosed(&node));
        set_disclosed(&node, true);
        assert_eq!(PRESSES.get(), 1, "already open");

        // An element with a menu id: AXShowMenu listed and answered with a right press and release at its centre.
        let frame = NSRect::new(NSPoint::new(200., 200.), NSSize::new(300., 200.));
        let window = recording_window(frame);
        // On screen, as the app's windows are: AppKit maps the press back into a window it knows (CI's runner
        // returned an off-screen window's event in screen coordinates).
        window.orderFrontRegardless();
        // The window server places a window asynchronously; the app's windows are long settled when a client asks,
        // so let this one settle before its frame is read (CI's runner mapped the press against an older frame).
        objc2_foundation::NSRunLoop::currentRunLoop()
            .runUntilDate(&objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.5));
        WINDOW.with(|w| *w.borrow_mut() = Some(Retained::into_super(window.clone())));
        // SAFETY: NSObject's init on a fresh instance of the stand-in class, on the main thread.
        let parent: Retained<Parent> =
            unsafe { msg_send![super(Parent::alloc(mtm).set_ivars(())), init] };
        PARENT.with(|p| *p.borrow_mut() = Some(parent));
        set(
            "file, level 1",
            &format!("{}file-tree:README.md", skyelab_ax_sys::MENU_ID_PREFIX),
        );
        assert!(allowed(&node, sel!(accessibilityPerformShowMenu)));
        assert_eq!(names(&node), ["AXScrollToVisible", "AXShowMenu"]);
        assert!(show_menu(&node));
        perform(&node, "AXShowMenu");
        let sent = SENT.with(|s| s.borrow().clone());
        // RightMouseDown is 3, RightMouseUp 4; button 1 is the right one (GPUI reads the button number).
        let kinds: Vec<(usize, isize)> = sent.iter().map(|(k, b, _)| (*k, *b)).collect();
        assert_eq!(kinds, [(3, 1), (4, 1), (3, 1), (4, 1)], "{sent:?}");
        // A press AppKit hands back without a window (no window session) has no place in it to check.
        let placed: Vec<NSPoint> = sent.iter().filter_map(|(_, _, at)| *at).collect();
        if placed.is_empty() {
            eprintln!(
                "nodes: no window session here; the press's place in the window isn't checked"
            );
        }
        for at in &placed {
            assert!(
                (at.x - 70.).abs() < 0.5 && (at.y - 40.).abs() < 0.5,
                "at the element's centre: {at:?}"
            );
        }
        // A reply taller than the list (#194): its centre is far below the window, so the press goes to the centre of
        // the part the list shows.
        SENT.with(|s| s.borrow_mut().clear());
        FRAME.set((20., -1000., 100., 1150.));
        PARENT_FRAME.set((0., 50., 300., 100.));
        assert!(show_menu(&node));
        let sent = SENT.with(|s| s.borrow().clone());
        assert_eq!(sent.len(), 2, "{sent:?}");
        for at in sent.iter().filter_map(|(_, _, at)| *at) {
            assert!(
                (at.x - 70.).abs() < 0.5 && (at.y - 100.).abs() < 0.5,
                "at the centre of the shown part: {at:?}"
            );
        }
        // Nothing of it shown: no press.
        SENT.with(|s| s.borrow_mut().clear());
        FRAME.set((20., -1000., 100., 500.));
        assert!(
            !show_menu(&node),
            "an element out of view has no place to press"
        );
        assert!(SENT.with(|s| s.borrow().is_empty()));
        FRAME.set((20., 30., 100., 20.));
        PARENT_FRAME.set((0., 0., 300., 200.));

        // Another action still reaches AccessKit.
        perform(&node, "AXScrollToVisible");
        assert_eq!(LEGACY.with(|l| l.borrow().clone()), ["AXScrollToVisible"]);

        // Without the prefix the menu is gone again.
        set("file, level 1", "file-tree:README.md");
        assert!(!allowed(&node, sel!(accessibilityPerformShowMenu)));
        assert_eq!(names(&node), ["AXScrollToVisible"]);
        println!("nodes: passed");
    }
}
