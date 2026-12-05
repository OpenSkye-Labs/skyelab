//! SkyeLab's design system on GPUI: the theme, the spacing, radius and type rules every view uses,
//! the semantic colors (an account's color, a thread status's color), and a few small components.
//!
//! Spacing stays on gpui's 4 px helpers (`1` = 4 px, `2p5` = 10 px, `6` = 24 px, …). Colors only ever come from the
//! theme.

mod a11y_clip;
pub mod keyboard_ring;
pub mod shown_text;
pub use a11y_clip::{Shown as A11yShown, a11y_clipped};
mod a11y_disabled;
pub use a11y_disabled::a11y_disabled;
mod a11y_hidden;
mod by_width;
pub use by_width::by_width;
mod a11y_scroll;
pub use a11y_scroll::A11yScrollArea;

/// `view` drawn as a cached view, except while an accessibility client is attached: GPUI 0.3.14 doesn't re-emit a
/// reused view's a11y nodes, so a cached view would drop out of the tree on every frame that redraws only others.
pub fn cached_view(
    view: gpui::AnyView,
    style: gpui::StyleRefinement,
    window: &gpui::Window,
) -> gpui::AnyElement {
    use gpui::IntoElement as _;
    if window.is_a11y_active() {
        view.into_any_element()
    } else {
        view.cached(style).into_any_element()
    }
}
mod button;
mod choice;
mod code_cursors;
mod code_editor;
mod code_edits;
mod code_element;
mod code_fold;
mod code_gutter;
mod code_keys;
mod code_layout;
mod code_paint;
mod code_pairs;
mod code_syntax;
mod command_row;
mod components;
mod context_menu;
pub mod debug_renders;
pub mod dialog;
mod dialog_layer;
pub mod dock;
mod dropdown;
pub mod edge_fade;
pub mod focus_scroll;
mod highlight_theme;
mod kbd;
mod menu;
mod menu_render;
pub mod motion;
mod motion_spring;
mod one_open;
mod overscroll;
mod popover;
mod popup_place;
mod pressable;
mod scroll_bounce;
mod scrollbar;
mod scrollbar_input;
mod scrollbar_motion;
pub mod selection;
mod surface;
pub mod syntax;
mod tab_list;
mod text_area;
mod text_area_element;
mod text_area_keys;
mod text_area_tokens;
mod text_cursors;
mod text_edit;
mod text_field;
mod text_input;
mod text_input_a11y;
mod text_input_blink;
mod text_undo;
mod tree_item;
pub use text_input_blink::CursorBlink;
pub mod color;
mod control_colors;
mod text_input_element;
mod text_input_handler;
pub mod text_input_keys;
mod text_input_mouse;
mod text_input_tokens;
mod text_tokens;
mod text_wrap;
pub mod theme;
pub mod theme_load;
pub use highlight_theme::HighlightTheme;
#[cfg(any(test, feature = "test-support"))]
pub mod image_bombs;
pub mod image_limits;
pub mod markdown;
mod observe;
pub use observe::{ObservedElement, TestSupportExt};
#[cfg(any(test, feature = "test-support"))]
mod focus_stop;
pub mod focus_trap;
mod focusable_rows;
pub mod modal_guard;
pub use focusable_rows::FocusableRows;
mod list_walk;
pub use list_walk::{ListWalk, replay_after_draw};
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod themes;
pub mod toast;
mod toggle;
pub mod tooltip;
mod window_border;
pub mod window_controls;
pub mod window_root;
pub use focus_trap::FocusTrapExt;

pub use button::{Button, Variant, icon_button};
pub use choice::{SegmentedControl, Tabs};
pub use command_row::CommandRow;
pub use components::{
    AccountBadge, EmptyState, KeyHint, Monogram, Pill, SectionHeader, StatusDot, body_text, group,
    group_row, header, mono, page_title, row, row_surface, section_title, subsection_title,
};
#[cfg(any(test, feature = "test-support"))]
pub use dialog::top_dialog_entrance;
pub use dialog::{
    DialogEntrance, close_dialog, dialog_cancel, dialog_drawn, dialog_footer, has_active_dialog,
    open_dialog,
};
pub fn bind_keys(cx: &mut gpui::App) {
    window_root::bind_keys(cx);
    dialog_layer::bind_keys(cx);
    selection::bind_keys(cx);
    command_list::bind_keys(cx);
    menu::bind_keys(cx);
    popover::bind_keys(cx);
    text_input_keys::bind_keys(cx);
}
pub use a11y_hidden::{A11yHidden, a11y_hidden};
pub use code_editor::CodeEditor;
pub use context_menu::{ContextMenu, ContextMenuExt};
pub use kbd::{Kbd, keys};
pub use menu::{PopupMenu, PopupMenuItem};
pub use popover::{Close as ClosePopover, HoverCard, Popover, Toggle as TogglePopover};
pub use scroll_bounce::ScrollBounce;
pub use scrollbar::{Scrollbar, ScrollbarHandle};
#[cfg(test)]
use scrollbar_motion::{ScrollbarMode, set_scrollbar_mode};
/// An element whose accessibility id starts with this opens its right-click menu on macOS's AXShowMenu.
pub use skyelab_ax_sys::MENU_ID_PREFIX;
pub use surface::{Card, Divider};
pub use tab_list::TabList;
pub use text_field::TextField;
pub use text_input::{TextInput, TextInputEvent};
pub use text_input_mouse::on_field_menu;
pub use text_tokens::{TextContent, Token, TokenContext};
pub use toggle::{Checkbox, Switch};
pub use tooltip::Tooltip;
pub use tree_item::tree_item;
pub use window_controls::{WindowControls, drag_area, no_drag};
pub use window_root::{focus_is_live, tab_key, window_root};

use gpui::{Hsla, Pixels, Rems, px, rems};
pub use theme::{ActiveTheme, Theme};

/// Start-up for the UI.
pub fn init(cx: &mut gpui::App) {
    window_root::init_direction(cx);
    scrollbar_motion::init(cx);
    cx.set_app_identity("dev.openskye.skyelab", "SkyeLab");
    toast::init_system(cx);
}

/// Checks SkyeLab's theme families (T3 Code's zinc light and true-black dark tokens are the default, see
/// docs/design/t3-reference.md) and applies the default appearance. Call once at start; then
/// [`themes::load`] applies the saved choice. Views read colors only from the active theme.
pub fn install_theme(cx: &mut gpui::App) -> anyhow::Result<()> {
    themes::register()?;
    themes::apply(cx);
    Ok(())
}

/// The caret blinks while you type, then holds still: each blink re-renders the thread page around the composer (not
/// its timeline rows, docs/gpui/redraw.md), so an idle window should not redraw twice a second forever.
pub const CURSOR_BLINK: CursorBlink = CursorBlink {
    phase: std::time::Duration::from_millis(500),
    idle: std::time::Duration::from_secs(5),
};

/// Follows the Appearance setting (System follows the window's appearance). Debug builds only:
/// `SKYELAB_VERIFY_THEME=dark|light` forces one, so `/loop-verify-ui` can capture both without changing the system.
pub fn sync_appearance(window: &mut gpui::Window, cx: &mut gpui::App) {
    themes::sync(window, cx);
}

/// The window's top row (T3's 52 px topbar): the sidebar's first row beside the page header ([`HEADER_H`]). There is
/// no separate title strip: on macOS the traffic lights sit in this row over the sidebar (or over the page header's
/// start while the sidebar is hidden), on Windows `ui::window_controls` draws the caption buttons in theme colors.
pub const TOP_ROW_H: Pixels = HEADER_H;
/// Width of the slim left navigation rail on the far left of the main window.
pub const RAIL_W: Pixels = px(48.);
/// Room the macOS traffic lights extend past the 48 px rail (`76 - 48 = 28 px`).
pub const MAC_TOP_PAD: Pixels = px(76. - 48.);

/// The titlebar every SkyeLab window opens with: transparent (Linux ignores it) so the app's own surfaces reach the top,
/// traffic lights in [`TOP_ROW_H`]. `app_owns_titlebar_drag` stays false, so AppKit still drags the window from its own
/// titlebar band (about 28 px) and zooms on a double click.
pub fn titlebar_options() -> gpui::TitlebarOptions {
    gpui::TitlebarOptions {
        title: Some("SkyeLab".into()),
        appears_transparent: true,
        // Centred in the 52 px top row (the buttons are about 14 px tall).
        traffic_light_position: Some(gpui::point(px(16.), px(19.))),
    }
}

/// The least room an overlay keeps from the window's edges.
pub const SPACE_LG: Pixels = px(16.);
/// Corner radii (docs/design/t3-reference.md §3): badges and keys `SM`, sidebar rows `MD`, controls and cards `BASE`,
/// grouped settings `LG`, the composer and message bubbles `XL`.
pub const RADIUS_SM: Pixels = px(4.);
pub const RADIUS_MD: Pixels = px(6.);
pub const RADIUS: Pixels = px(8.);
pub const RADIUS_LG: Pixels = px(12.);
pub const RADIUS_XL: Pixels = px(16.);

/// Type scale (§2): `MICRO` for counters and compact badges, `META` for times, paths, labels and section captions,
/// `SUBTEXT` for control labels and settings descriptions, `CODE` for mono, `BODY` for rows and prose, `SECTION` for a
/// settings section title, `PAGE` for a page title, `HERO` for onboarding headings, `DISPLAY` for large totals.
/// Weights: titles semibold, labels and selected rows medium. In rems of the theme's font size (`WindowRoot`
/// sets the rem to it), so Settings → Appearance's text size scales every view; at the default 14 they are 11, 12, 13,
/// 13, 14, 16, 20, 26 and 30 px.
pub const MICRO: Rems = rems(11. / 14.);
pub const META: Rems = rems(12. / 14.);
pub const SUBTEXT: Rems = rems(13. / 14.);
pub const BODY: Rems = rems(1.);
pub const CODE: Rems = rems(13. / 14.);
pub const SECTION: Rems = rems(16. / 14.);
pub const PAGE: Rems = rems(20. / 14.);
pub const HERO: Rems = rems(26. / 14.);
pub const DISPLAY: Rems = rems(30. / 14.);

/// Control sizes (§6, T3's button `xs` / `sm` / default): the height of a button, text field, segmented control or
/// icon button (square), with its icon size, text size, side padding and gap. One place to resize every control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// 24 px, 12 px text, 14 px icons: dense rows, cards, inline actions. `Sm` and `Md` use 13 px text; `Sm` keeps 14 px icons, `Md` 16.
    Xs,
    /// 28 px: toolbars, headers, the composer, settings rows.
    #[default]
    Sm,
    /// 32 px: page actions, dialog footers, forms.
    Md,
}

impl Size {
    pub fn height(self) -> Pixels {
        match self {
            Self::Xs => px(24.),
            Self::Sm => px(28.),
            Self::Md => px(32.),
        }
    }

    pub fn icon(self) -> Pixels {
        match self {
            Self::Xs | Self::Sm => px(14.),
            Self::Md => px(16.),
        }
    }

    /// 12 px for `Xs`, 13 px otherwise: controls read a step under body text, as the old kit's `text_sm` did.
    pub fn text(self) -> Rems {
        match self {
            Self::Xs => META,
            Self::Sm | Self::Md => SUBTEXT,
        }
    }

    pub fn pad_x(self) -> Pixels {
        match self {
            Self::Xs => px(8.),
            Self::Sm => px(10.),
            Self::Md => px(12.),
        }
    }

    pub fn gap(self) -> Pixels {
        match self {
            Self::Xs => px(4.),
            Self::Sm => px(6.),
            Self::Md => px(8.),
        }
    }

    pub fn radius(self) -> Pixels {
        match self {
            Self::Xs => RADIUS_MD,
            Self::Sm | Self::Md => RADIUS,
        }
    }
}

/// Geometry (§3, §4): sidebar and list rows, a view header, the chat column's width, the settings page's width.
pub const ROW_H: Pixels = px(32.);
pub const HEADER_H: Pixels = px(52.);
pub const CHAT_MAX_W: Pixels = px(736.);
pub const PAGE_MAX_W: Pixels = px(896.);
/// The width of the centered Settings column.
pub const SETTINGS_MAX_W: Pixels = px(780.);

/// FNV-1a (64-bit): stable across runs, builds and platforms, unlike std's `DefaultHasher`.
pub fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The hues an account can take. No red: an account must never read as an error.
pub fn account_palette(theme: &Theme) -> [Hsla; 5] {
    [
        theme.blue,
        theme.magenta,
        theme.cyan,
        theme.green,
        theme.yellow,
    ]
}

const PALETTE_LEN: usize = 5;

/// An id's palette slot by hash alone. The modulo is < 5, so the cast can't truncate.
fn hash_slot(id: &str) -> usize {
    (fnv1a(id) % PALETTE_LEN as u64) as usize
}

/// The color of account `id` by hash alone, the same in every session.
pub fn account_color(theme: &Theme, id: &str) -> Hsla {
    account_palette(theme)[hash_slot(id)]
}

/// Each configured account's palette slot. Hashed first; on a clash the later id (in sorted order) takes the next free
/// slot, so two accounts share a color only when there are more accounts than colors. The result depends only on the
/// set of ids, so it is the same in every session and whatever order accounts.toml lists them in.
pub fn account_slots<'a>(
    ids: impl IntoIterator<Item = &'a str>,
) -> std::collections::HashMap<String, usize> {
    let mut ids: Vec<&str> = ids.into_iter().collect();
    ids.sort_unstable();
    ids.dedup();
    let mut taken = [false; PALETTE_LEN];
    let mut slots = std::collections::HashMap::new();
    for id in ids {
        if taken.iter().all(|t| *t) {
            taken = [false; PALETTE_LEN];
        }
        let mut slot = hash_slot(id);
        while taken[slot] {
            slot = (slot + 1) % PALETTE_LEN;
        }
        taken[slot] = true;
        slots.insert(id.to_owned(), slot);
    }
    slots
}

/// The configured accounts' colors, set whenever the accounts config is (re)loaded.
#[derive(Default)]
pub struct AccountSlots(std::collections::HashMap<String, usize>);

impl gpui::Global for AccountSlots {}

/// Records the configured accounts, so each gets its own color (see [`account_slots`]).
pub fn set_accounts(cx: &mut gpui::App, config: &skyelab_core::AccountsConfig) {
    cx.set_global(AccountSlots(account_slots(
        config.accounts.iter().map(|a| a.id.as_str()),
    )));
}

/// The color of account `id`: its configured slot, else its hash slot (an account that is gone from the config).
pub fn account_color_in(cx: &gpui::App, id: &str) -> Hsla {
    let slot = cx
        .try_global::<AccountSlots>()
        .and_then(|s| s.0.get(id).copied())
        .map(|slot| account_palette(crate::ActiveTheme::theme(cx))[slot]);
    slot.unwrap_or_else(|| account_color(crate::ActiveTheme::theme(cx), id))
}

/// A status color used as text. In light themes the 500-weight status colors are too light to read on the canvas
/// (amber is about 2:1), so text takes them 45% toward the foreground, like T3's `-foreground` 700 shades; dots and
/// icons keep the plain color. Dark themes read fine as is.
pub fn ink(theme: &Theme, color: Hsla) -> Hsla {
    if theme.is_dark() {
        color
    } else {
        color::mix_oklab(color, theme.foreground, 0.55)
    }
}

/// A diff count's colour (`+N` in success, `−N` in danger, as [`ink`]): a zero is muted, since a red "−0" reads as
/// something removed (#252).
pub fn count_ink(theme: &Theme, n: u64, color: Hsla) -> Hsla {
    if n == 0 {
        theme.muted_foreground
    } else {
        ink(theme, color)
    }
}

/// A thread's state as the UI shows it: the store's status strings, plus a stale binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Running,
    Idle,
    Stopped,
    Interrupted,
    Failed,
    Stale,
    /// The account's usage limit holds the agent back.
    Limited,
    Unknown,
}

impl Status {
    pub fn parse(raw: &str) -> Self {
        match raw {
            "starting" => Self::Starting,
            "running" => Self::Running,
            "idle" | "done" => Self::Idle,
            "stopped" | "exited" => Self::Stopped,
            "interrupted" => Self::Interrupted,
            "failed" => Self::Failed,
            _ => Self::Unknown,
        }
    }

    pub fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Starting | Self::Running => theme.info,
            Self::Idle => theme.success,
            Self::Interrupted | Self::Stale | Self::Limited => theme.warning,
            Self::Failed => theme.danger,
            Self::Stopped | Self::Unknown => theme.muted_foreground,
        }
    }

    /// What a thread row shows in place of its time, as T3 does: an icon and a word for states that need a look.
    /// `None` for settled states (idle, stopped), which show the time instead.
    pub fn badge(self) -> Option<(SkyeIcon, &'static str)> {
        use SkyeIcon as I;
        match self {
            Self::Starting | Self::Running => Some((I::LoaderCircle, "Working")),
            Self::Interrupted => Some((I::TriangleAlert, "Interrupted")),
            Self::Failed => Some((I::CircleAlert, "Failed")),
            Self::Stale => Some((I::TriangleAlert, "Stale")),
            Self::Limited => Some((I::TriangleAlert, "Limited")),
            Self::Idle | Self::Stopped | Self::Unknown => None,
        }
    }
}

/// The local time of `ms` (since the epoch): "14:03" today, "Nov 21, 14:03" before.
pub fn clock(ms: i64) -> String {
    use chrono::{Local, TimeZone as _};
    let Some(at) = Local.timestamp_millis_opt(ms).single() else {
        return String::new();
    };
    if at.date_naive() == Local::now().date_naive() {
        at.format("%H:%M").to_string()
    } else {
        at.format("%b %-d, %H:%M").to_string()
    }
}

/// How long ago `then_ms` was, T3 style: `now`, `3m`, `2h`, `5d`, `2w`, `1y`.
pub fn ago(now_ms: i64, then_ms: i64) -> String {
    let secs = now_ms.saturating_sub(then_ms).max(0) / 1000;
    let (m, h, d) = (secs / 60, secs / 3600, secs / 86_400);
    if m < 1 {
        "now".into()
    } else if h < 1 {
        format!("{m}m")
    } else if d < 1 {
        format!("{h}h")
    } else if d < 7 {
        format!("{d}d")
    } else if d < 365 {
        format!("{}w", d / 7)
    } else {
        format!("{}y", d / 365)
    }
}

/// How long a running turn has run, T3's working timer: `12s`, `1m 12s`, `1h 05m`.
pub fn elapsed(ms: i64) -> String {
    let secs = ms.max(0) / 1000;
    let (m, h) = (secs / 60, secs / 3600);
    if m < 1 {
        format!("{secs}s")
    } else if h < 1 {
        format!("{m}m {:02}s", secs % 60)
    } else {
        format!("{h}h {:02}m", m % 60)
    }
}

/// How long a child agent has run, T3's compact form: `12s`, `3m`, `1.5h`, `11h`.
pub fn elapsed_compact(ms: i64) -> String {
    let secs = ms.max(0) / 1000;
    let m = secs / 60;
    if m < 1 {
        format!("{secs}s")
    } else if m < 60 {
        format!("{m}m")
    } else if m >= 600 {
        format!("{}h", m / 60)
    } else {
        // One decimal, dropped when whole: 1.5h, 2h.
        let tenths = m / 6;
        match tenths % 10 {
            0 => format!("{}h", tenths / 10),
            t => format!("{}.{t}h", tenths / 10),
        }
    }
}

/// Milliseconds since the epoch, for [`ago`].
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

mod paths;
#[cfg(test)]
pub(crate) use paths::folder_path_on;
pub use paths::{folder_path, short_path};

mod icon;
mod icons;
mod layout;
pub use icon::Icon;
pub use icons::SkyeIcon;
pub use layout::{h_flex, on_prepaint, v_flex};
pub use pressable::Pressable;
mod provider_logo;
pub use provider_logo::provider_logo;

mod assets;
pub use assets::{AppAssets, brand_mark, peek_mark};

mod spinner;
pub use spinner::Spinner;
mod copy_button;
pub use copy_button::CopyButton;
mod status_bar;
pub use dialog_layer::DismissDialog;
pub use status_bar::StatusBar;
mod command_list;
pub use command_list::{CommandGroup, CommandItem, CommandList, CommandListState, ListIx};

include!("test_mods.rs");
