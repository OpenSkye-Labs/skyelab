//! The machine name the composer footer shows, and its chip.

use crate::ui::TestSupportExt as _;
use crate::ui::{self, Icon, SkyeIcon, h_flex};
use gpui::{SharedString, prelude::*, px};

/// The machine name every test sees, as long as CI runners' names get.
const TEST_MACHINE: &str = "Continuous-Integration-Runner-macOS-arm64-Build-Host-07";

/// This machine's name as people know it (macOS's Computer Name), read once.
pub(in crate::workspace) fn machine_name() -> Option<String> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        // Tests see one long name on every host: a short local name once hid a footer that broke on CI's (#150).
        if cfg!(test) {
            return Some(TEST_MACHINE.to_owned());
        }
        // Debug builds only: a generic name for screenshots, so no real machine name lands in the docs.
        if cfg!(debug_assertions)
            && let Ok(name) = std::env::var("SKYELAB_VERIFY_MACHINE")
        {
            return Some(name);
        }
        #[cfg(target_os = "macos")]
        {
            // Absolute path and an empty env: nothing of ours leaks into the child.
            let mut cmd = std::process::Command::new("/usr/sbin/scutil");
            cmd.args(["--get", "ComputerName"]).env_clear();
            let out = skyelab_core::process::output(&mut cmd, None).ok()?;
            let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            (out.status.success() && !name.is_empty()).then_some(name)
        }
        #[cfg(windows)]
        {
            std::env::var("COMPUTERNAME").ok().filter(|n| !n.is_empty())
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let name = std::fs::read_to_string("/proc/sys/kernel/hostname")
                .or_else(|_| std::fs::read_to_string("/etc/hostname"))
                .ok()?;
            Some(name.trim().to_owned()).filter(|n| !n.is_empty())
        }
    })
    .clone()
}

/// The machine the thread runs on, as a chip that opens the machine menu (T3's environment selector).
pub(in crate::workspace) fn machine_chip(
    name: SharedString,
    icon: SkyeIcon,
    hover: gpui::Hsla,
    choices: bool,
) -> crate::ui::ObservedElement<gpui::Stateful<gpui::Div>> {
    let tip: SharedString = format!("Runs on {name}. Click to switch machine").into();
    h_flex()
        .id("composer-machine")
        .test_support()
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!("Machines ({name})"))
        // A narrow footer (a side chat) cuts the name rather than draw over its neighbours (#83).
        .min_w_0()
        .gap_1p5()
        .px_1p5()
        .py_0p5()
        .rounded(ui::RADIUS)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .tooltip(move |window, cx| crate::ui::Tooltip::new(tip.clone()).build(window, cx))
        .on_click(|e, window, cx| {
            crate::workspace::dispatch(
                Box::new(crate::workspace::env_picker::ShowEnvironments::at(
                    e.position(),
                )),
                window,
                cx,
            )
        })
        .child(Icon::new(icon).size_3().flex_shrink_0())
        // Without room for the whole name (up to the chip's cap) the footer moves the chip into its "…" (#252).
        .child(
            crate::workspace::shown_text::label("footer-machine-text", name)
                .min_w(px(28.))
                .truncate(),
        )
        // The ↕ only where there is a machine to switch to (a draft whose project another machine holds too).
        .when(choices, |chip| {
            chip.child(Icon::new(SkyeIcon::ChevronsUpDown).size_3().flex_shrink_0())
        })
}
