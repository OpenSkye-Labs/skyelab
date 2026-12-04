//! Embedded terminal: a PTY-backed model on `alacritty_terminal` and a GPUI view that draws it (feature `view`).
//! Without `view` it is the model and [`RawPty`] only, for the daemon that serves terminals to other devices.

#[cfg(feature = "view")]
mod keys;
mod links;
mod model;
mod mouse;
#[cfg(feature = "view")]
mod paint;
mod probe;
mod pty;
#[cfg(feature = "view")]
mod view;

pub use alacritty_terminal::{grid::Scroll, index::Side, selection::SelectionType};
#[cfg(feature = "view")]
pub use keys::{OptionKey, OptionKeys, key_to_bytes};
pub use links::{Found, LinkKind, find_links, path_target};
pub use model::{Event, Link, Listener, RemoteFeed, RemoteInput, SpawnOptions, Terminal};
pub use mouse::{MouseAction, MouseButton, MouseMods, mouse_report};
#[cfg(feature = "view")]
pub use paint::AnsiColors;
pub use probe::{Foreground, Probe};
pub use pty::{Busy, PtyEvent, RawPty};
#[cfg(all(unix, feature = "test-support"))]
pub use pty::{end_inline_for_test, hold_ends_for_test};
#[cfg(feature = "view")]
pub use view::{AddToPrompt, Copy, Paste, TerminalEvent, TerminalView, init};
