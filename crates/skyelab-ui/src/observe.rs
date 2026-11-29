//! `.test_support()`: registers an element for the test snapshots (`test_support::snapshots`). In a normal build it
//! returns the element itself, so production pays nothing.

use gpui::{Element, Hitbox, InteractiveElement};

#[cfg(any(test, feature = "test-support"))]
pub type ObservedElement<E> = crate::test_support::Observed<E>;
#[cfg(not(any(test, feature = "test-support")))]
pub type ObservedElement<E> = E;

/// Registers an element (it needs an id) for test snapshots: its role, a11y fields, bounds, visibility and focus.
/// Call it before `track_focus`, so the snapshot sees the focus handle.
pub trait TestSupportExt:
    Element<PrepaintState = Option<Hitbox>> + InteractiveElement + Sized
{
    fn test_support(self) -> ObservedElement<Self> {
        #[cfg(any(test, feature = "test-support"))]
        {
            crate::test_support::Observed::new(self)
        }
        #[cfg(not(any(test, feature = "test-support")))]
        {
            self
        }
    }
}
impl<E: Element<PrepaintState = Option<Hitbox>> + InteractiveElement> TestSupportExt for E {}

// Fails to build if a normal build's `.test_support()` ever stops returning the element itself.
#[cfg(not(any(test, feature = "test-support")))]
const _: fn(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> = TestSupportExt::test_support;
