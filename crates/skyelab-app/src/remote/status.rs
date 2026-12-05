//! Whether this machine is sharing, as Settings and the status bar say it.

use crate::ui::Theme;
use gpui::{Hsla, SharedString};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Off,
    Starting,
    /// `name` is the MagicDNS name clients dial; the TLS certificate is for it and valid until `cert_until`.
    Sharing {
        name: String,
        port: u16,
        cert_until: String,
    },
    Failed(String),
}

impl Status {
    pub fn label(&self) -> SharedString {
        match self {
            Status::Off => "Not sharing".into(),
            Status::Starting => "Starting sharing…".into(),
            Status::Sharing {
                name,
                port,
                cert_until,
            } => format!("Sharing on {name}:{port} · certificate valid until {cert_until}").into(),
            Status::Failed(e) => format!("Not sharing: {e}").into(),
        }
    }

    /// The long part of `label`, shown on its own line under the short pill (#156): where it shares and until when
    /// its certificate holds, or why it failed.
    pub fn details(&self) -> Option<SharedString> {
        match self {
            Status::Sharing {
                name,
                port,
                cert_until,
            } => {
                // No-break spaces: the date, time and "UTC" never wrap apart (#286).
                let until = cert_until.replace(' ', "\u{a0}");
                Some(format!("On {name}:{port} · certificate valid until {until}").into())
            }
            Status::Failed(e) => Some(e.clone().into()),
            Status::Off | Status::Starting => None,
        }
    }

    /// The status bar's word for it; `label` has the details.
    pub fn short_label(&self) -> &'static str {
        match self {
            Status::Off => "Not sharing",
            Status::Starting => "Starting…",
            Status::Sharing { .. } => "Sharing",
            Status::Failed(_) => "Sharing failed",
        }
    }

    pub fn color(&self, theme: &Theme) -> Hsla {
        match self {
            Status::Sharing { .. } => theme.success,
            Status::Failed(_) => theme.danger,
            _ => theme.muted_foreground,
        }
    }
}
