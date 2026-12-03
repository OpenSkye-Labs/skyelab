//! How the palette draws: a row per entry (its icon by kind or action name), T3's footer of key hints and a page's
//! Back row.

use super::super::match_ranges;
use super::{Entry, Kind, Palette, back};
use crate::ui::ActiveTheme as _;
use crate::ui::{CommandRow, Kbd, SkyeIcon};
use crate::ui::{Icon, h_flex};
use gpui::{
    App, InteractiveElement as _, Keystroke, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, div, prelude::*, px,
};

/// The icon a row shows when its entry names none: by kind, and for actions by a word in their name.
fn icon_for(entry: &Entry) -> SkyeIcon {
    if let Some(icon) = entry.icon {
        return icon;
    }
    let name = match entry.kind {
        Kind::Project => return SkyeIcon::Folder,
        Kind::Thread => return SkyeIcon::MessageCircle,
        Kind::Tab => return SkyeIcon::PanelBottom,
        Kind::Action(name) => name.rsplit("::").next().unwrap_or(name),
    };
    const BY_WORD: &[(&str, SkyeIcon)] = &[
        ("NewThread", SkyeIcon::NewThread),
        ("NewScratch", SkyeIcon::NewThread),
        ("SideChat", SkyeIcon::MessagesSquare),
        ("Usage", crate::settings::Section::Usage.skye_icon()),
        ("Scheduled", crate::settings::Section::Scheduled.skye_icon()),
        ("Onboarding", SkyeIcon::Sparkles),
        ("Home", SkyeIcon::Home),
        ("Bots", SkyeIcon::Bot),
        ("Settings", SkyeIcon::Settings),
        ("Theme", SkyeIcon::Palette),
        ("Script", SkyeIcon::Play),
        ("GoForward", SkyeIcon::ChevronRight),
        ("GoBack", SkyeIcon::ChevronLeft),
        ("Forward", SkyeIcon::Plug),
        ("Focus", SkyeIcon::Keyboard),
        ("Import", SkyeIcon::ArrowDown),
        ("Reopen", SkyeIcon::Undo2),
        ("Snooze", SkyeIcon::AlarmClock),
        ("Settle", SkyeIcon::Check),
        ("Close", SkyeIcon::X),
        ("Terminal", SkyeIcon::SquareTerminal),
        ("Sidebar", SkyeIcon::PanelLeft),
        ("BottomPanel", SkyeIcon::PanelBottom),
        ("RightPanel", SkyeIcon::PanelRight),
        ("FilePicker", SkyeIcon::File),
        ("Find", SkyeIcon::Search),
        ("Search", SkyeIcon::Search),
        ("Browser", SkyeIcon::Browser),
        ("Device", SkyeIcon::Smartphone),
        ("Environment", SkyeIcon::Remote),
        ("Remote", SkyeIcon::Remote),
        ("Sharing", SkyeIcon::Remote),
        ("PullRequest", SkyeIcon::GitPullRequest),
        ("ThreadPr", SkyeIcon::GitPullRequest),
        ("Issues", SkyeIcon::CircleDot),
        ("Changes", SkyeIcon::FileDiff),
        ("Worktree", SkyeIcon::GitBranch),
        ("Branch", SkyeIcon::GitBranch),
        ("Commit", SkyeIcon::GitCommitVertical),
        ("Copy", SkyeIcon::Copy),
        ("Archive", SkyeIcon::Archive),
        ("Delete", SkyeIcon::Trash),
        ("Pin", SkyeIcon::Pin),
        ("Rename", SkyeIcon::PenLine),
        ("Project", SkyeIcon::FolderPlus),
        ("Folder", SkyeIcon::FolderOpen),
        ("Account", SkyeIcon::User),
        ("Update", SkyeIcon::RefreshCw),
        ("Stop", SkyeIcon::Square),
        ("Interrupt", SkyeIcon::Square),
        ("Schedule", SkyeIcon::Clock),
        ("Dictation", SkyeIcon::Mic),
        ("Editor", SkyeIcon::SquareCode),
        ("Gallery", SkyeIcon::Rows3),
        ("Debug", SkyeIcon::Code),
        ("Keymap", SkyeIcon::Keyboard),
        ("Window", SkyeIcon::Monitor),
        ("Quit", SkyeIcon::X),
        // Provider logos draw only as images in their own colors, never as a palette glyph.
        ("Codex", SkyeIcon::Bot),
        ("Claude", SkyeIcon::Bot),
        ("Antigravity", SkyeIcon::Bot),
        ("Thread", SkyeIcon::MessageCircle),
    ];
    BY_WORD
        .iter()
        .find(|(word, _)| name.contains(word))
        .map_or(SkyeIcon::SquareMenu, |&(_, icon)| icon)
}

pub(super) fn row(entry: &Entry, query: &str) -> CommandRow {
    let title = entry.shown().clone();
    let strong = match_ranges(query, &title, entry.bold.clone());
    CommandRow::new(icon_for(entry), title)
        .strong(strong)
        .subtitle(entry.subtitle.clone())
        .checked(entry.checked)
        .shortcut(entry.binding.clone())
        .submenu(entry.submenu.is_some() || entry.page.is_some())
}

/// A key cap labelled `label`.
fn cap(key: &str, label: impl Into<SharedString>) -> Kbd {
    Kbd::new(Keystroke {
        modifiers: Default::default(),
        key: key.into(),
        key_char: None,
    })
    .with_label(label)
    .strong()
}

/// The footer's Select key: ↩ on macOS as everywhere else in the app (#253), Enter elsewhere.
fn select_cap() -> Kbd {
    cap("enter", crate::ui::keys("↩"))
}

/// T3's footer: ↑ ↓ Navigate, (Tab Complete), ↩ Select (Enter off macOS, as every other hint in the app), (Backspace Back), Esc Close (Back on a page).
pub(crate) fn footer(paged: bool, completes: bool, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    // T3's CommandFooter: `px-4 py-2.5 gap-x-3 text-sm`, each hint a KbdGroup (`gap-1`). Written in px: the
    // rem helpers are 12.5% small at our 14 px rem.
    let hint = |caps: Vec<Kbd>, text: &'static str| h_flex().gap(px(4.)).children(caps).child(text);
    h_flex()
        .w_full()
        .gap(px(12.))
        .px(px(16.))
        .py(px(10.))
        .border_t_1()
        .border_color(theme.foreground.opacity(0.07))
        .bg(theme.foreground.opacity(0.025))
        .text_size(crate::ui::BODY)
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
        .child(hint(vec![cap("up", "↑"), cap("down", "↓")], "Navigate"))
        .when(completes, |f| {
            f.child(hint(vec![cap("tab", "Tab")], "Complete"))
        })
        .child(hint(vec![select_cap()], "Select"))
        .when(paged, |f| {
            f.child(hint(vec![cap("backspace", "Backspace")], "Back"))
        })
        .child(hint(
            vec![cap("escape", "Esc")],
            if paged { "Back" } else { "Close" },
        ))
}

/// Above a page's search field: ‹ and the page's title, back one page on click (T3's Back addon).
pub(super) fn back_row(
    title: SharedString,
    palette: WeakEntity<Palette>,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    h_flex()
        .id("palette-back")
        .role(gpui::accesskit::Role::Button)
        .aria_label(title.clone())
        .debug_selector(|| "palette-back".into())
        .mx(px(8.))
        .mt(px(8.))
        .h(BACK_ROW_H - px(8.))
        .px(px(8.))
        .gap_1p5()
        .rounded(crate::ui::RADIUS_MD)
        .text_size(crate::ui::META)
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
        .hover(|s| s.bg(theme.foreground.opacity(0.06)))
        .child(Icon::new(SkyeIcon::ChevronLeft).size_3p5())
        .child(title)
        .on_click(move |_, window, cx| {
            if let Some(p) = palette.upgrade() {
                back(&p, window, cx);
            }
        })
}

/// A page's Back row, with its 8 px margin above.
pub(super) const BACK_ROW_H: gpui::Pixels = px(32.);
/// T3's search row: `px-2 py-1.5` around a 34 px input.
pub(super) const FIELD_H: gpui::Pixels = px(46.);
/// The footer: 10 + a 20 px key cap + 10, and its 1 px top border.
pub(super) const FOOTER_H: gpui::Pixels = px(41.);

/// The palette's (and the file picker's) search field at T3's large size: a 34 px input in a 46 px row, no line under
/// it. The icon sits at x 19 and the text at x 40, in line with the rows' titles (8 list + 8 row + 16 icon + 8 gap).
pub(crate) fn search_field(
    field: &gpui::Entity<crate::ui::TextInput>,
    label: &'static str,
    loading: bool,
    cx: &App,
) -> gpui::Div {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .debug_selector(|| "palette-search".into())
        .h(FIELD_H)
        .pl(px(8. + 11.))
        .pr(px(16.))
        .gap(px(5.))
        .child(Icon::new(SkyeIcon::Search).size_4().text_color(muted))
        .child(
            div().flex_1().min_w_0().child(
                crate::ui::TextField::new(field)
                    .bare_large()
                    .accessibility_label(label)
                    .accessibility_id("palette-search"),
            ),
        )
        .when(loading, |row| {
            row.child(crate::ui::Spinner::new().size(gpui::rems(1.)).color(muted))
        })
}

#[cfg(test)]
mod icon_test {
    use super::*;
    use crate::palette::Kind;

    #[test]
    fn the_footer_names_select_as_the_rest_of_the_app_does() {
        let want = if cfg!(target_os = "macos") {
            "↩"
        } else {
            "Enter"
        };
        assert_eq!(super::select_cap().label().as_ref(), want);
    }

    #[test]
    fn action_icons_match_whole_words_not_prefixes() {
        let icon = |name: &'static str| {
            icon_for(&Entry::new(
                "x",
                Kind::Action(name),
                std::rc::Rc::new(|_, _| {}),
            ))
        };
        // "Pr" once matched inside Project and Prompt.
        assert_eq!(icon("skyelab::AddProject"), SkyeIcon::FolderPlus);
        assert_eq!(icon("skyelab::SchedulePrompt"), SkyeIcon::Clock);
        assert_eq!(icon("skyelab::OpenThreadPr"), SkyeIcon::GitPullRequest);
        assert_eq!(icon("skyelab::OpenPullRequests"), SkyeIcon::GitPullRequest);
        assert_eq!(icon("skyelab::OpenSettings"), SkyeIcon::Settings);
    }
}
