//! macOS: AccessKit's node class (accesskit_macos 0.26, pinned by GPUI) has no disclosure and no AXShowMenu, so an
//! outline row can't say whether it is open and no row offers its menu (#125). [`patch_nodes`] adds both to the
//! class, from facts the node already carries:
//! - a tree row whose description starts with [`FOLDER_EXPANDED`] or [`FOLDER_COLLAPSED`] (`ui::tree_item`) gets
//!   `AXDisclosing` (its state; setting it presses the row, which opens or closes a folder); a file row gets none;
//! - an element whose accessibility id starts with [`MENU_ID_PREFIX`] gets AXShowMenu: a right press at the centre of
//!   the part of it on screen (its frame cut by its ancestors' and its window's), sent to its window as a real one
//!   would be, so the element's own right-click menu opens. A reply taller than the timeline has its centre off
//!   screen, where a press opens nothing (#194).
//!
//! Everything else keeps AccessKit's answers.

/// A folder row's description starts with this when open (`ui::tree_item` writes it).
pub const FOLDER_EXPANDED: &str = "folder, expanded";
/// … and with this when closed.
pub const FOLDER_COLLAPSED: &str = "folder, collapsed";
/// An element whose accessibility id starts with this opens its right-click menu on AXShowMenu.
pub const MENU_ID_PREFIX: &str = "menu:";

/// A row's open state from its description: `None` for anything but a folder row.
pub fn disclosed(description: &str) -> Option<bool> {
    if description.starts_with(FOLDER_EXPANDED) {
        Some(true)
    } else if description.starts_with(FOLDER_COLLAPSED) {
        Some(false)
    } else {
        None
    }
}

/// Patches AccessKit's node class once it exists (AccessKit registers it when a client first reads the tree). True
/// once patched; false off macOS, off the main thread, or before the class exists. Cheap to call every frame.
pub fn patch_nodes() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::patch()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::encode::{Encode, EncodeReturn};
    use objc2::ffi::{class_addMethod, method_setImplementation};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, MethodImplementation, Sel};
    use objc2::{MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSWindow};
    use objc2_core_graphics::{CGEvent, CGEventField};
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
    use std::ffi::CString;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// accesskit_macos registers its node class under this name.
    const NODE_CLASS: &std::ffi::CStr = c"AccessKitNode";
    /// `NSAccessibilityShowMenuAction`.
    const SHOW_MENU: &str = "AXShowMenu";

    static PATCHED: AtomicBool = AtomicBool::new(false);
    /// AccessKit's own `isAccessibilitySelectorAllowed:`, which ours falls back to.
    static ALLOWED: OnceLock<Imp> = OnceLock::new();
    /// … its `accessibilityActionNames` and `accessibilityPerformAction:` (the legacy protocol AppKit lists actions
    /// from: a method added at run time to the newer one isn't listed).
    static NAMES: OnceLock<Imp> = OnceLock::new();
    static PERFORM: OnceLock<Imp> = OnceLock::new();

    type AllowedFn = unsafe extern "C" fn(&AnyObject, Sel, Sel) -> Bool;
    type NamesFn = unsafe extern "C" fn(&AnyObject, Sel) -> *mut NSArray<NSString>;
    type PerformFn = unsafe extern "C" fn(&AnyObject, Sel, &NSString);

    /// Puts `imp` in place of `class`'s own `sel`, keeping the old one in `keep`. False when the class has none.
    ///
    /// # Safety
    /// On the main thread; `imp` has `sel`'s signature.
    unsafe fn replace(class: &AnyClass, sel: Sel, imp: Imp, keep: &OnceLock<Imp>) -> bool {
        let Some(method) = class.instance_method(sel) else {
            return false;
        };
        // Stored before ours is installed: ours reads it on its first call.
        let _ = keep.set(method.implementation());
        // SAFETY: the caller's contract; `method` belongs to `class`.
        unsafe { method_setImplementation(method, imp) };
        true
    }

    fn types(ret: &str, args: &[&str]) -> CString {
        let mut s = format!("{ret}{}{}", <*mut AnyObject>::ENCODING, Sel::ENCODING);
        args.iter().for_each(|a| s.push_str(a));
        CString::new(s).expect("encodings have no NUL")
    }

    pub(super) fn patch() -> bool {
        if PATCHED.load(Ordering::Relaxed) {
            return true;
        }
        if MainThreadMarker::new().is_none() {
            return false;
        }
        let Some(class) = AnyClass::get(NODE_CLASS) else {
            return false;
        };
        let class_ptr = (class as *const AnyClass).cast_mut();
        let bool_ret = <Bool as EncodeReturn>::ENCODING_RETURN.to_string();
        let bool_arg = Bool::ENCODING.to_string();
        // SAFETY: `class` is AccessKit's registered node class and we're on the main thread. Each function has the
        // signature its type string names (built from objc2's encodings). `class_addMethod` never replaces a method
        // the class already has.
        unsafe {
            let getter = is_disclosed as extern "C" fn(_, _) -> _;
            let setter = set_disclosed as extern "C" fn(_, _, _);
            let menu = show_menu as extern "C" fn(_, _) -> _;
            for (sel, imp, ty) in [
                (
                    sel!(isAccessibilityDisclosed),
                    getter.__imp(),
                    types(&bool_ret, &[]),
                ),
                (
                    sel!(setAccessibilityDisclosed:),
                    setter.__imp(),
                    types("v", &[&bool_arg]),
                ),
                (
                    sel!(accessibilityPerformShowMenu),
                    menu.__imp(),
                    types(&bool_ret, &[]),
                ),
            ] {
                class_addMethod(class_ptr, sel, imp, ty.as_ptr());
            }
            let ours = allowed as extern "C" fn(_, _, _) -> _;
            let names = action_names as extern "C" fn(_, _) -> _;
            let perform = perform_action as extern "C" fn(_, _, _);
            let replaced =
                replace(
                    class,
                    sel!(isAccessibilitySelectorAllowed:),
                    ours.__imp(),
                    &ALLOWED,
                ) && replace(class, sel!(accessibilityActionNames), names.__imp(), &NAMES)
                    && replace(
                        class,
                        sel!(accessibilityPerformAction:),
                        perform.__imp(),
                        &PERFORM,
                    );
            if !replaced {
                return false;
            }
        }
        PATCHED.store(true, Ordering::Relaxed);
        true
    }

    fn text(s: Option<Retained<NSString>>) -> String {
        s.map(|s| s.to_string()).unwrap_or_default()
    }

    fn folder_state(this: &AnyObject) -> Option<bool> {
        // SAFETY: AccessKit implements it, returning an autoreleased NSString or nil.
        let help: Option<Retained<NSString>> = unsafe { msg_send![this, accessibilityHelp] };
        super::disclosed(&text(help))
    }

    fn has_menu(this: &AnyObject) -> bool {
        // SAFETY: as above.
        let id: Option<Retained<NSString>> = unsafe { msg_send![this, accessibilityIdentifier] };
        text(id).starts_with(super::MENU_ID_PREFIX)
    }

    extern "C" fn is_disclosed(this: &AnyObject, _: Sel) -> Bool {
        Bool::new(folder_state(this) == Some(true))
    }

    extern "C" fn set_disclosed(this: &AnyObject, _: Sel, open: Bool) {
        if folder_state(this).is_some_and(|now| now != open.as_bool()) {
            // SAFETY: AccessKit implements the press; it sends GPUI the row's Click, which toggles a folder.
            let _: Bool = unsafe { msg_send![this, accessibilityPerformPress] };
        }
    }

    extern "C" fn show_menu(this: &AnyObject, _: Sel) -> Bool {
        Bool::new(right_press(this).is_some())
    }

    /// `a` cut to `b`, or `None` when they don't overlap.
    fn intersect(a: NSRect, b: NSRect) -> Option<NSRect> {
        let (x0, y0) = (a.origin.x.max(b.origin.x), a.origin.y.max(b.origin.y));
        let x1 = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
        let y1 = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);
        (x1 > x0 && y1 > y0)
            .then(|| NSRect::new(NSPoint::new(x0, y0), NSSize::new(x1 - x0, y1 - y0)))
    }

    /// The part of the element on screen: its frame cut by each AX ancestor's (a scroll area's is the part it shows)
    /// and by its window's.
    fn shown_frame(this: &AnyObject, window: &NSWindow) -> Option<NSRect> {
        // SAFETY: AccessKit's frame, in screen coordinates.
        let mut shown = intersect(
            unsafe { msg_send![this, accessibilityFrame] },
            window.frame(),
        )?;
        // SAFETY: AccessKit answers with the node's AX parent (another node, or the window at the top), +0.
        let mut up: Option<Retained<AnyObject>> = unsafe { msg_send![this, accessibilityParent] };
        // Bounded: a tree deeper than this is cut by its nearest ancestors anyway.
        for _ in 0..64 {
            let Some(node) = up.filter(|n| n.downcast_ref::<NSWindow>().is_none()) else {
                break;
            };
            // SAFETY: as above, on the ancestor node.
            let frame: NSRect = unsafe { msg_send![&*node, accessibilityFrame] };
            // AccessKit answers a node with no bounds with an empty frame: it clips nothing.
            if frame.size.width > 0. && frame.size.height > 0. {
                shown = intersect(shown, frame)?;
            }
            // SAFETY: as above.
            up = unsafe { msg_send![&*node, accessibilityParent] };
        }
        Some(shown)
    }

    /// Sends a right press and release at the centre of the element's part on screen to its window.
    fn right_press(this: &AnyObject) -> Option<()> {
        MainThreadMarker::new()?;
        // SAFETY: AccessKit answers with its view's AX parent (the window) or nil, +0.
        let window: Option<Retained<AnyObject>> = unsafe { msg_send![this, accessibilityWindow] };
        let window = window?.downcast::<NSWindow>().ok()?;
        let frame = shown_frame(this, &window)?;
        let centre = NSPoint::new(
            frame.origin.x + frame.size.width / 2.,
            frame.origin.y + frame.size.height / 2.,
        );
        let at = window.convertPointFromScreen(centre);
        for kind in [NSEventType::RightMouseDown, NSEventType::RightMouseUp] {
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind,
                at,
                NSEventModifierFlags::empty(),
                0.,
                window.windowNumber(),
                None,
                0,
                1,
                1.,
            )?;
            // AppKit leaves a made-up mouse event's button at 0, which GPUI reads as the left one: set the right.
            let cg = CGEvent::new_copy(event.CGEvent().as_deref())?;
            CGEvent::set_integer_value_field(Some(&cg), CGEventField::MouseEventButtonNumber, 1);
            // And name the window, or the event comes back with no window and a screen location where the window
            // isn't the one AppKit finds under that point (seen on CI).
            let number = window.windowNumber() as i64;
            for field in [
                CGEventField::MouseEventWindowUnderMousePointer,
                CGEventField::MouseEventWindowUnderMousePointerThatCanHandleThisEvent,
            ] {
                CGEvent::set_integer_value_field(Some(&cg), field, number);
            }
            let right = NSEvent::eventWithCGEvent(&cg)?;
            window.sendEvent(&right);
        }
        Some(())
    }

    extern "C" fn action_names(this: &AnyObject, cmd: Sel) -> *mut NSArray<NSString> {
        let Some(&original) = NAMES.get() else {
            return std::ptr::null_mut();
        };
        // SAFETY: AccessKit's `accessibilityActionNames`, kept by `patch`; it returns an autoreleased array (+0).
        let names = unsafe { std::mem::transmute::<Imp, NamesFn>(original)(this, cmd) };
        if !has_menu(this) {
            return names;
        }
        // SAFETY: `names` is AccessKit's live array or nil.
        let mut all: Vec<Retained<NSString>> = unsafe { names.as_ref() }
            .map(|n| n.to_vec())
            .unwrap_or_default();
        all.push(NSString::from_str(SHOW_MENU));
        Retained::autorelease_return(NSArray::from_retained_slice(&all))
    }

    extern "C" fn perform_action(this: &AnyObject, cmd: Sel, action: &NSString) {
        if has_menu(this) && action.to_string() == SHOW_MENU {
            right_press(this);
            return;
        }
        if let Some(&original) = PERFORM.get() {
            // SAFETY: AccessKit's `accessibilityPerformAction:`, kept by `patch`.
            unsafe { std::mem::transmute::<Imp, PerformFn>(original)(this, cmd, action) }
        }
    }

    extern "C" fn allowed(this: &AnyObject, cmd: Sel, selector: Sel) -> Bool {
        if selector == sel!(isAccessibilityDisclosed)
            || selector == sel!(setAccessibilityDisclosed:)
        {
            return Bool::new(folder_state(this).is_some());
        }
        if selector == sel!(accessibilityPerformShowMenu) {
            return Bool::new(has_menu(this));
        }
        let Some(&original) = ALLOWED.get() else {
            return Bool::NO;
        };
        // SAFETY: `original` is AccessKit's `isAccessibilitySelectorAllowed:`, stored by `patch` before this
        // implementation was installed; it takes the receiver, its selector and the selector asked about.
        unsafe {
            let original = std::mem::transmute::<Imp, AllowedFn>(original);
            original(this, cmd, selector)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folder_rows_have_an_open_state() {
        assert_eq!(disclosed("folder, expanded, level 1"), Some(true));
        assert_eq!(disclosed("folder, collapsed, level 2"), Some(false));
        assert_eq!(disclosed("file, level 1"), None);
        assert_eq!(disclosed(""), None);
    }
}
