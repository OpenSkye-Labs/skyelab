//! Settings → Keybindings' areas (#254): where each action works, as T3 groups its keybindings page. Every listed
//! action is in the table (`keys_areas_test` fails on a new one without an area).

/// An area of the window, in the order the page lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Area {
    Composer,
    Timeline,
    Sidebar,
    Panels,
    Terminal,
    Navigation,
    Accounts,
    Machines,
    App,
}

impl Area {
    #[cfg(test)]
    pub(super) const ALL: &[Area] = &[
        Area::Composer,
        Area::Timeline,
        Area::Sidebar,
        Area::Panels,
        Area::Terminal,
        Area::Navigation,
        Area::Accounts,
        Area::Machines,
        Area::App,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            Area::Composer => "Composer",
            Area::Timeline => "Timeline",
            Area::Sidebar => "Sidebar",
            Area::Panels => "Panels",
            Area::Terminal => "Terminal",
            Area::Navigation => "Navigation",
            Area::Accounts => "Accounts",
            Area::Machines => "Machines & sharing",
            Area::App => "App",
        }
    }
}

/// Each area's actions, by name without the `skyelab::` namespace.
const TABLE: &[(Area, &[&str])] = &[
    (
        Area::Composer,
        &[
            "SendPrompt",
            "SendAlternate",
            "SendQueuedNow",
            "EditQueued",
            "AttachFiles",
            "PasteInline",
            "StashPrompt",
            "HistoryUp",
            "HistoryDown",
            "AcceptSuggestion",
            "DismissSuggestion",
            "MenuUp",
            "MenuDown",
            "MenuAccept",
            "MenuClose",
            "PickerUp",
            "PickerDown",
            "PickerAccept",
            "PickerClose",
            "PickerJump",
            "ToggleDictation",
            "CancelDictation",
            "FocusComposer",
            "SchedulePrompt",
            "ScheduleText",
        ],
    ),
    (
        Area::Timeline,
        &[
            "Interrupt",
            "Stop",
            "StopChildren",
            "RestartAgentSession",
            "FindInThread",
            "FindNext",
            "FindPrevious",
            "CloseFind",
            "FocusQuestion",
            "ForkThread",
            "EditFromHere",
            "HandOffThread",
            "ContinueInCodex",
            "ContinueInClaude",
            "ContinueInCursor",
            "ContinueInAntigravity",
            "NewSideChat",
            "OpenSideChat",
            "OpenInEditor",
            "OpenInEditorWith",
            "ToggleWorktree",
            "DiscardWorktree",
        ],
    ),
    (
        Area::Sidebar,
        &[
            "ToggleSidebar",
            "NewThread",
            "NewThreadIn",
            "NewScratchThread",
            "NewScratchThreadFor",
            "PreviousThread",
            "NextThread",
            "JumpToThread1",
            "JumpToThread2",
            "JumpToThread3",
            "JumpToThread4",
            "JumpToThread5",
            "JumpToThread6",
            "JumpToThread7",
            "JumpToThread8",
            "JumpToThread9",
            "OpenThread",
            "RenameThread",
            "TogglePinThread",
            "ArchiveThread",
            "DeleteThread",
            "ManageThread",
            "SettleThread",
            "SnoozeThread",
            "ShelveThread",
            "RefreshThreads",
            "ToggleArchivedThreads",
            "ToggleProjectScope",
            "ToggleRemoteScope",
            "AddProject",
            "SelectProject",
            "ShowAllProjects",
            "RenameProject",
            "RemoveProject",
            "ManageProject",
            "SaveSidebarView",
            "ApplySidebarView",
            "DeleteSidebarView",
            "ImportSessions",
            "ImportFromT3Code",
        ],
    ),
    (
        Area::Panels,
        &[
            "ToggleRightPanel",
            "HideRightPanel",
            "ToggleThreadDetails",
            "ToggleBottomPanel",
            "CloseTab",
            "ReopenClosedView",
            "OpenChanges",
            "OpenThreadChanges",
            "RefreshChanges",
            "FindInChanges",
            "OpenThreadPr",
            "OpenPrDiff",
            "OpenCompare",
            "ToggleCompareGroup",
            "KeepCompare",
            "OpenFilePicker",
            "SearchFiles",
            "OpenFileTree",
            "SaveFile",
            "OpenBrowser",
            "BrowserZoomIn",
            "BrowserZoomOut",
            "BrowserZoomReset",
            "BrowserFind",
            "BrowserCloseFind",
            "BrowserReload",
            "BrowserDuplicate",
            "BrowserCopyUrl",
            "BrowserOpenExternal",
            "BrowserDevTools",
            "OpenDevices",
            "HideDevices",
        ],
    ),
    (
        Area::Terminal,
        &[
            "NewTerminal",
            "SplitTerminal",
            "SplitTerminalDown",
            "CloseTerminal",
            "FocusNextTerminal",
            "FocusPreviousTerminal",
            "CancelTerminalRename",
            "OpenWorktreeTerminal",
            "RunProjectScript",
        ],
    ),
    (
        Area::Navigation,
        &[
            "GoBack",
            "GoForward",
            "FocusNextArea",
            "FocusPreviousArea",
            "OpenHome",
            "OpenSettings",
            "OpenSettingsSection",
            "ShowProviderAccount",
            "AddProviderAccount",
            "OpenUsage",
            "CloseUtility",
            "EscapeUtility",
            "OpenScheduledTasks",
            "OpenBots",
            "OpenPullRequests",
            "OpenIssues",
            "OpenOnboarding",
        ],
    ),
    (
        Area::Accounts,
        &[
            "SaveAccount",
            "EditAccount",
            "RemoveAccount",
            "LogInAccount",
            "GhLogIn",
            "SignInGitHub",
            "BindFolder",
            "BindTested",
            "RemoveBinding",
            "ReconfirmBinding",
            "FocusSearch",
            "ConnectOutsideApp",
            "AllowOutsideApp",
            "RevokeOutsideApp",
            "UseInAnotherApp",
        ],
    ),
    (
        Area::Machines,
        &[
            "OpenRemote",
            "ToggleSharing",
            "AllowDevice",
            "DenyDevice",
            "RevokeDevice",
            "SetDeviceScope",
            "DisconnectPeer",
            "AllowDelegation",
            "DenyDelegation",
            "RevokeDelegation",
            "ToggleDelegationTarget",
            "ToggleEnvironments",
            "ShowEnvironments",
            "ForgetEnvironment",
            "ToggleLinkedEnvironment",
            "RetryEnvironment",
            "TrustRemoteNode",
            "NewThreadOn",
            "PickDraftMachine",
            "OpenLinkedThread",
        ],
    ),
    (
        Area::App,
        &[
            "Quit",
            "NewWindow",
            "CloseWindow",
            "CheckForUpdates",
            "OpenUiGallery",
            "ToggleDebugOverlay",
            "OpenDebugLog",
            "DumpDebugState",
        ],
    ),
];

/// The area `action` (`skyelab::NewTerminal`) works in, or None for one the table doesn't name.
pub(super) fn area(action: &str) -> Option<Area> {
    let short = action.strip_prefix("skyelab::")?;
    TABLE
        .iter()
        .find(|(_, names)| names.contains(&short))
        .map(|(area, _)| *area)
}

#[cfg(test)]
#[test]
fn each_action_is_in_one_area() {
    let mut seen = std::collections::HashSet::new();
    for (_, names) in TABLE {
        for name in *names {
            assert!(seen.insert(*name), "{name} is in two areas");
        }
    }
}
