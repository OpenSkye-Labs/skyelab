#!/usr/bin/env bash
# Fails when mobile/ pins a different GPUI than the desktop (two GPUIs can't share views): gpui-pre and its platform,
# gpui-component at the desktop's GPUI Kit release, and gpui-pre-wgpu / -ios in lockstep.
set -euo pipefail
cd "$(dirname "$0")/../.."
pins() { grep -oE '^(gpui|gpui_platform) = \{ package = "[^"]+", version = "=[^"]+"' "$1"; }
if ! diff <(pins Cargo.toml | sort) <(pins mobile/Cargo.toml | sort); then
    echo "mobile/Cargo.toml GPUI pins differ from the root Cargo.toml (< root, > mobile)" >&2
    exit 1
fi
[[ $(pins Cargo.toml | wc -l) -eq 2 ]] || { echo "expected 2 GPUI pins in the root Cargo.toml" >&2; exit 1; }
# The desktop no longer uses gpui-component, but its gpui-webview is the same GPUI Kit release (both pin gpui-pre
# exactly), so mobile's gpui-component follows that release.
webview=$(grep -oE '^gpui-webview = "[^"]+"' Cargo.toml | grep -oE '[0-9][^"]*' || true)
component=$(grep -oE '^gpui-component = (\{ version = )?"=[^"]+"' mobile/Cargo.toml | grep -oE '=[0-9][^"]*' || true)
[[ -n $webview && "=$webview" == "$component" ]] || {
    echo "mobile/Cargo.toml: gpui-component ($component) must be the GPUI Kit release of the root's gpui-webview (=$webview)" >&2
    exit 1
}
# gpui-pre-wgpu (the Android text system, tested on the host) ships in lockstep with gpui-pre.
gpui=$(grep -oE '^gpui = \{ package = "gpui-pre", version = "=[^"]+"' mobile/Cargo.toml | grep -oE '=[0-9][^"]*')
wgpu=$(grep -oE '^gpui_wgpu = \{ package = "gpui-pre-wgpu", version = "=[^"]+"' mobile/Cargo.toml | grep -oE '=[0-9][^"]*')
[[ -n $gpui && $gpui == "$wgpu" ]] || { echo "mobile/Cargo.toml: gpui-pre-wgpu ($wgpu) must match gpui-pre ($gpui)" >&2; exit 1; }
ios=$(grep -oE '^gpui_ios = \{ package = "gpui-pre-ios", version = "=[^"]+"' mobile/Cargo.toml | grep -oE '=[0-9][^"]*')
[[ $gpui == "$ios" ]] || { echo "mobile/Cargo.toml: gpui-pre-ios ($ios) must match gpui-pre ($gpui)" >&2; exit 1; }
