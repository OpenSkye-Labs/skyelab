//! OS notifications for a window that isn't in front ([`push_system`]), and their clicks.

use super::{Handler, Toast};
use gpui::{
    AnyWindowHandle, App, Global, SharedString, SystemNotification, SystemNotificationResponse,
    Window,
};

const SYSTEM_TAG: &str = "skyelab/notification/";
/// Older ones only bring the app forward when clicked.
const CLICKABLE_NOTIFICATIONS: usize = 100;

struct Posted {
    tag: SharedString,
    window: AnyWindowHandle,
    on_click: Option<Handler>,
}

/// Oldest first.
#[derive(Default)]
struct SystemNotes {
    next: u64,
    posted: Vec<Posted>,
}

impl Global for SystemNotes {}

/// An OS notification for a window that isn't in front: no in-app toast (the user isn't looking). A click on it
/// brings the window forward and runs the toast's click handler; a toast with the same key replaces it.
pub fn push_system(window: &mut Window, toast: Toast, cx: &mut App) {
    let (title, body) = match toast.title {
        Some(title) => (title, toast.message),
        None => (toast.message, SharedString::default()),
    };
    let notes = cx.default_global::<SystemNotes>();
    let tag: SharedString = match toast.key {
        Some(key) => format!("{SYSTEM_TAG}key/{key}"),
        None => {
            notes.next += 1;
            // With the process id: a notification left over from an earlier run never matches a new one.
            format!("{SYSTEM_TAG}n/{}-{}", std::process::id(), notes.next)
        }
    }
    .into();
    notes.posted.retain(|p| p.tag != tag);
    notes.posted.push(Posted {
        tag: tag.clone(),
        window: window.window_handle(),
        on_click: toast.on_click,
    });
    let extra = notes.posted.len().saturating_sub(CLICKABLE_NOTIFICATIONS);
    notes.posted.drain(..extra);
    cx.show_system_notification(SystemNotification {
        tag,
        title,
        body,
        actions: Vec::new(),
    });
}

/// Answers clicks on our OS notifications. GPUI keeps one handler, the last registered (`ui::init` registers it).
pub fn init_system(cx: &mut App) {
    cx.on_system_notification_response(on_system_click);
}

fn on_system_click(response: SystemNotificationResponse, cx: &mut App) {
    if !response.tag.starts_with(SYSTEM_TAG) {
        return;
    }
    cx.dismiss_system_notification(&response.tag).detach();
    cx.activate(true);
    let notes = cx.default_global::<SystemNotes>();
    let Some(ix) = notes.posted.iter().position(|p| p.tag == response.tag) else {
        return;
    };
    let Posted {
        window, on_click, ..
    } = notes.posted.remove(ix);
    // Err: the window closed since; the app still came forward.
    let _ = window.update(cx, |_, window, cx| {
        window.activate_window();
        if let Some(f) = on_click {
            f(window, cx);
        }
    });
}
