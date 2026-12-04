//! A machine's resources (1.9): the agent CLIs installed there, their models and modes, its accounts and their usage
//! limits. What another machine needs to show them and to start a thread there. Never paths, emails or tokens.

use serde::{Deserialize, Serialize};

/// The minor version that added `subscribe_resources` and [`crate::ServerMessage::Resources`].
pub const RESOURCES_SINCE_MINOR: u32 = 9;

/// Most entries [`MachineResources::bounded`] keeps in any one list.
pub const MAX_RESOURCE_ITEMS: usize = 64;
/// Most characters it keeps in any one string.
pub const MAX_RESOURCE_TEXT: usize = 120;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineResources {
    #[serde(default)]
    pub providers: Vec<ProviderInfo>,
    /// In the order of that machine's accounts.toml.
    #[serde(default)]
    pub accounts: Vec<AccountInfo>,
}

/// One agent CLI SkyeLab can run there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderInfo {
    /// `claude`, `codex`, `cursor`, `antigravity`; a newer machine may send others.
    pub kind: String,
    pub label: String,
    /// What its `--version` printed; `None`: not installed (or it didn't answer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The models a thread may pick there. Empty: not listed yet (the account's own default runs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelOption>,
    /// The permission modes a thread may start in there (`default`, `plan`, `accept_edits`, `bypass`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permission_modes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelOption {
    pub id: String,
    pub label: String,
    /// Lowest first. Empty: no effort choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_default: bool,
}

/// One account in that machine's accounts.toml.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    pub id: String,
    pub label: String,
    /// A [`ProviderInfo::kind`].
    pub provider: String,
    /// `None`: not checked yet, or the check failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<bool>,
    /// Its newest limit readings there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usage: Vec<UsageLimit>,
    /// The newest reading says the account is refused.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub limited: bool,
    /// Until then (Unix seconds), when that reading said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limited_until: Option<i64>,
    /// What its turns there cost per day, over the last [`SPEND_DAYS`] days (1.14; an older machine sends none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spend: Vec<DaySpend>,
    /// This account's own models, for a provider whose CLI lists them per account (Cursor, Antigravity; 1.14). Empty:
    /// its provider's list holds for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelOption>,
}

/// How many days of spend an account publishes: the Usage page's longest range.
pub const SPEND_DAYS: u16 = 30;
/// The most one day's cost (in millionths of a dollar) or tokens can be, as a client keeps it: about a billion dollars
/// or a quadrillion tokens, far past any real day, and small enough that thirty of them add up without overflowing.
pub const MAX_DAY_VALUE: u64 = 1 << 50;

/// One day of an account's turns, as their agents reported them there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaySpend {
    /// 0 is today there, so machines in other time zones still line up by day.
    pub days_ago: u16,
    /// Millionths of a US dollar.
    pub cost_micros: u64,
    pub tokens: u64,
    pub turns: u32,
}

/// One rate-limit window as last read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageLimit {
    /// `5h`, `Weekly`, …
    pub label: String,
    /// 0 to 100, more once over.
    pub used_percent: u16,
    /// Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<i64>,
    /// When it was read there, Unix ms.
    pub at_ms: i64,
}

impl MachineResources {
    /// What a client keeps of what another machine sent: at most [`MAX_RESOURCE_ITEMS`] per list, each string at most
    /// [`MAX_RESOURCE_TEXT`] characters with no control, bidi or zero-width characters, and percentages up to 1000.
    pub fn bounded(self) -> Self {
        Self {
            providers: cap(self.providers, |p| ProviderInfo {
                kind: clean(&p.kind),
                label: clean(&p.label),
                version: p.version.as_deref().map(clean),
                models: cap(p.models, bounded_model),
                permission_modes: cap(p.permission_modes, |m| clean(&m)),
            }),
            accounts: cap(self.accounts, |a| AccountInfo {
                id: clean(&a.id),
                label: clean(&a.label),
                provider: clean(&a.provider),
                usage: cap(a.usage, |u| UsageLimit {
                    label: clean(&u.label),
                    used_percent: u.used_percent.min(1000),
                    ..u
                }),
                // Each value cut so the thirty days' sum can't overflow where it is added up.
                models: cap(a.models, bounded_model),
                spend: (a.spend.into_iter())
                    .filter(|d| d.days_ago < SPEND_DAYS)
                    .take(usize::from(SPEND_DAYS))
                    .map(|d| DaySpend {
                        cost_micros: d.cost_micros.min(MAX_DAY_VALUE),
                        tokens: d.tokens.min(MAX_DAY_VALUE),
                        ..d
                    })
                    .collect(),
                ..a
            }),
        }
    }
}

fn bounded_model(m: ModelOption) -> ModelOption {
    ModelOption {
        id: clean(&m.id),
        label: clean(&m.label),
        efforts: cap(m.efforts, |e| clean(&e)),
        default_effort: m.default_effort.as_deref().map(clean),
        is_default: m.is_default,
    }
}

fn cap<T>(items: Vec<T>, f: impl FnMut(T) -> T) -> Vec<T> {
    items.into_iter().take(MAX_RESOURCE_ITEMS).map(f).collect()
}

pub(crate) fn clean(s: &str) -> String {
    clean_to(s, MAX_RESOURCE_TEXT)
}

/// `s` without control, bidi or zero-width characters, at most `max` characters, trimmed.
pub(crate) fn clean_to(s: &str, max: usize) -> String {
    // The same set as skyelab_core::hidden_text::invisible (an app test keeps them equal): zero-width, direction,
    // tag and format marks, variation selectors and line separators.
    let hidden = |c: char| {
        matches!(
            c,
            '\u{00AD}'
                | '\u{061C}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E01EF}'
        )
    };
    s.chars()
        .filter(|&c| !c.is_control() && !hidden(c))
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}
