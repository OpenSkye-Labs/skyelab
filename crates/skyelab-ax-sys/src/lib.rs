//! macOS: GPUI's windows don't answer an Accessibility hit test (`AXUIElementCopyElementAtPosition`, what VoiceOver
//! and agent-desktop ask for the element under a point) with their content: every point gives the window itself.
//! [`forward_hit_tests`] gives GPUI's window classes an `accessibilityHitTest:` that asks the window's content view,
//! where GPUI's tree answers. The focused element (`AXFocusedUIElement`) has the same gap: AppKit answers with the
//! window, so a client never sees which control has keyboard focus (#125); the window's `accessibilityFocusedUIElement`
//! asks the content view too, falling back to AppKit's answer when the view has none. That view answers nil while
//! AccessKit thinks it unfocused, which it does from the start when the window was already key as GPUI made the
//! adapter (a launch from Finder or `open`, #197): a window key at patch time replays GPUI's own `windowDidBecomeKey:`
//! once to tell it. Off macOS it does nothing.
#![allow(unsafe_code)]

use raw_window_handle::HasWindowHandle;

mod nodes;
pub use nodes::{FOLDER_COLLAPSED, FOLDER_EXPANDED, MENU_ID_PREFIX, disclosed, patch_nodes};

/// Makes `window`'s GPUI window class forward Accessibility hit tests and the focused-element query to the window's
/// content view.
///
/// True when this call added the method. False, touching nothing, when: not on macOS, not on the main thread, the
/// handle isn't an AppKit one (GPUI's test windows), the window is no GPUI window (`GPUIWindow` / `GPUIPanel` by
/// class name; AppKit's own `NSWindow` and `NSPanel` are never patched), or the class already has its own method (a
/// second window of the same class, or a GPUI that implements it).
pub fn forward_hit_tests(window: &impl HasWindowHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::forward(window).unwrap_or(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        false
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::ffi::class_addMethod;
    use objc2::runtime::{AnyClass, AnyObject, MethodImplementation, NSObjectProtocol, Sel};
    use objc2::{ClassType, MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{NSView, NSWindow};
    use objc2_foundation::NSPoint;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::CStr;
    use std::ptr::null_mut;

    /// GPUI's own window classes (gpui-macos `window.rs`), registered at runtime under these names.
    const GPUI_CLASSES: [&CStr; 2] = [c"GPUIWindow", c"GPUIPanel"];

    /// `accessibilityHitTest:`'s type: an object returned, the receiver, the selector, an `NSPoint` (64-bit only).
    pub(crate) const HIT_TEST_TYPES: &CStr = c"@@:{CGPoint=dd}";
    /// `accessibilityFocusedUIElement`'s type: an object returned, the receiver, the selector.
    pub(crate) const FOCUSED_TYPES: &CStr = c"@@:";
    /// `skyelabSyncKey:`'s type: nothing returned, the receiver, the selector, an object.
    pub(crate) const SYNC_TYPES: &CStr = c"v@:@";

    pub(super) fn forward(window: &impl HasWindowHandle) -> Option<bool> {
        let _main = MainThreadMarker::new()?;
        let borrowed = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(handle) = borrowed.as_raw() else {
            return None;
        };
        // SAFETY: an AppKit handle's `ns_view` is the window's live NSView while `borrowed` lives (to the end of this
        // function, so `view` never outlives it), and we're on the main thread, where AppKit objects may be used.
        let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        let ns_window = view.window()?;
        let class = GPUI_CLASSES
            .iter()
            .filter_map(|name| AnyClass::get(name))
            .find(|class| ns_window.isKindOfClass(class))?;
        let imp = hit_test as extern "C" fn(_, _, _) -> _;
        // SAFETY: `class` is a registered class, `imp` has the signature `HIT_TEST_TYPES` names (a unit test checks
        // the encoding against objc2's), and `class_addMethod` refuses a class that already has its own method.
        let added = unsafe {
            class_addMethod(
                (class as *const AnyClass).cast_mut(),
                sel!(accessibilityHitTest:),
                imp.__imp(),
                HIT_TEST_TYPES.as_ptr(),
            )
        };
        let focused = focused as extern "C" fn(_, _) -> _;
        // SAFETY: as above, with `FOCUSED_TYPES` naming `focused`'s signature (checked by the same unit test).
        unsafe {
            class_addMethod(
                (class as *const AnyClass).cast_mut(),
                sel!(accessibilityFocusedUIElement),
                focused.__imp(),
                FOCUSED_TYPES.as_ptr(),
            )
        };
        let sync = sync_key as extern "C" fn(_, _, _);
        // SAFETY: as above, with `SYNC_TYPES` naming `sync_key`'s signature (checked by the same unit test).
        unsafe {
            class_addMethod(
                (class as *const AnyClass).cast_mut(),
                sel!(skyelabSyncKey:),
                sync.__imp(),
                SYNC_TYPES.as_ptr(),
            )
        };
        if ns_window.isKeyWindow() {
            // GPUI makes AccessKit's adapter after the window is shown, and the adapter learns its view is focused
            // only from a key change: tell it once, on the next run-loop pass (outside GPUI's update).
            // SAFETY: NSObject's method; the class has `skyelabSyncKey:` (just added, or by an earlier window).
            let _: () = unsafe {
                msg_send![
                    &*ns_window,
                    performSelector: sel!(skyelabSyncKey:),
                    withObject: null_mut::<AnyObject>(),
                    afterDelay: 0.0_f64
                ]
            };
        }
        Some(added.as_bool())
    }

    /// Replays GPUI's `windowDidBecomeKey:` while the window is still key (GPUI resigns a window that gets it
    /// unkeyed), so AccessKit learns its view has the focus (#197).
    extern "C" fn sync_key(this: &NSWindow, _cmd: Sel, _arg: *mut AnyObject) {
        if this.isKeyWindow() {
            // SAFETY: GPUI's window class implements it, taking the notification (unused) and returning nothing.
            let _: () = unsafe { msg_send![this, windowDidBecomeKey: null_mut::<AnyObject>()] };
        }
    }

    /// The content view's focused element (GPUI's focused node), else what AppKit's NSWindow answers.
    extern "C" fn focused(this: &NSWindow, _cmd: Sel) -> *mut AnyObject {
        let from_view: *mut AnyObject = this.contentView().map_or(null_mut(), |view| {
            // SAFETY: `accessibilityFocusedUIElement` takes nothing and returns an autoreleased object or nil (+0).
            unsafe { msg_send![&*view, accessibilityFocusedUIElement] }
        });
        if !from_view.is_null() {
            return from_view;
        }
        // SAFETY: NSWindow implements the method; `this` is an NSWindow subclass instance, and the answer is +0.
        unsafe {
            msg_send![
                super(this, NSWindow::class()),
                accessibilityFocusedUIElement
            ]
        }
    }

    /// AppKit calls this on the main thread: the content view's answer, or nil without a content view. `extern "C"`:
    /// a panic here aborts rather than unwinding into AppKit, as the old kit's forwarder did.
    extern "C" fn hit_test(this: &NSWindow, _cmd: Sel, point: NSPoint) -> *mut AnyObject {
        this.contentView().map_or(null_mut(), |view| {
            // SAFETY: `accessibilityHitTest:` takes an NSPoint and returns an autoreleased object or nil (+0), which
            // we hand back to AppKit as is.
            unsafe { msg_send![&*view, accessibilityHitTest: point] }
        })
    }

    #[cfg(test)]
    mod tests {
        use objc2::encode::{Encode, EncodeArguments, EncodeReturn};
        use objc2::runtime::{AnyObject, Sel};
        use objc2_foundation::NSPoint;

        #[test]
        fn the_method_type_is_objc2s_encoding() {
            let expected = format!(
                "{}{}{}{}",
                <*mut AnyObject as EncodeReturn>::ENCODING_RETURN,
                <*mut AnyObject>::ENCODING,
                Sel::ENCODING,
                <(NSPoint,) as EncodeArguments>::ENCODINGS[0],
            );
            assert_eq!(super::HIT_TEST_TYPES.to_str().expect("ascii"), expected);
            let focused = format!(
                "{}{}{}",
                <*mut AnyObject as EncodeReturn>::ENCODING_RETURN,
                <*mut AnyObject>::ENCODING,
                Sel::ENCODING,
            );
            assert_eq!(super::FOCUSED_TYPES.to_str().expect("ascii"), focused);
            let sync = format!(
                "{}{}{}{}",
                <() as EncodeReturn>::ENCODING_RETURN,
                <*mut AnyObject>::ENCODING,
                Sel::ENCODING,
                <*mut AnyObject>::ENCODING,
            );
            assert_eq!(super::SYNC_TYPES.to_str().expect("ascii"), sync);
        }
    }
}
