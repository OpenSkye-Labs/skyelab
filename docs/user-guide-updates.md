# User guide: updates

Once a day at most, when SkyeLab starts (and every hour after that it checks whether a day has passed), it asks
GitHub for the latest release of SkyeLab. When that release is newer than yours, a small pill appears in the
sidebar's bottom row: **Update available**, then **Downloading… 42%**, **Ready to
restart** or **Update failed**. A narrow sidebar shortens the label, and a very narrow one shows only
its icon (hover it for the label). Click the pill (or reach it with Tab, VoiceOver or Accessibility tools: it is a
button named by its label) for the details and the actions: **Download and install** and **Skip this version**,
which hides it until a newer one comes out. **Settings → About** shows the same status and the same actions beside
**Check now**.
Without an update, the bottom row ends in a **Check for updates** button: it turns while it checks, shows a check
mark when SkyeLab is up to date, and an alert when the check failed (its tooltip says why; click to try again).
To reload the thread list, run **Refresh threads** from the command palette (⌘K).
That button, **Check for Updates** (the palette, or the SkyeLab menu on macOS) and **Check now** in **Settings → About** check
right away, skipped version included. Before the first release is published, they say **No release published
yet**. The requests carry nothing about you. **Settings → General → Check for
updates** turns the daily check off.

**Settings → General → Update channel** picks what is offered. **Stable** (the default) offers published releases
only. **Nightly** also offers the nightly builds of the next version (`0.1.8-nightly.20261128`), published when the
maintainers run one, and moves you on to the next stable release once it is out, since `0.1.8` is newer than any
`0.1.8-nightly`. A nightly build starts on Nightly; picking Stable there waits for the next stable release rather
than going back. A version you skipped stays hidden when you switch channels and back. **Restore defaults** on
General puts the channel back to your build's own. When the offer is a nightly, the pill says **Nightly available** and its details name the nightly.
Both channels download and verify the same way.

**Download and install** downloads the release's file for your computer (with its progress in the pill) and checks
it against the `SHA256SUMS` list published with the release. On macOS it also opens the disk image, copies the new
app next to yours; it must be SkyeLab (the same bundle identifier) and, when your SkyeLab is signed with a Developer ID, signed by the
same developer and accepted by Gatekeeper. On Windows a signed SkyeLab runs only an installer validly signed by the
same publisher. While it checks and copies, the pill and the popover show a turning spinner rather than a bar
stuck at 100%. Nothing you run changes yet. When it says **SkyeLab x.y.z is ready**, click **Restart to
update**: SkyeLab replaces itself and opens again.

If a thread is working or waiting on you (or a scheduled task is due shortly), **Restart to update** asks first
instead of stopping active work: choose **Update when threads finish** to install and relaunch automatically once
SkyeLab is idle (including when you keep it running in the background), **Restart now** to stop those threads and
update right away, or **Cancel**. While waiting for idle, the pill reads **Updating when idle** and its popover lets
you **Restart now** or **Cancel**.

- **macOS:** the `.app` is swapped in place (a failed swap puts the old one back).
- **Windows:** the installer runs silently once SkyeLab has quit, then starts it again. If the installer fails, your
  old SkyeLab opens and the pill says why.
- **Linux AppImage:** the AppImage file is replaced in place. **.deb:** the package is saved to your Downloads folder
  and **Show in folder** opens it there; install it with your package manager. A nightly package's version reads
  `0.1.8~nightly.20261128`, so apt sorts it below `0.1.8` and treats the stable release as an upgrade.

If anything fails, the pill says so, and its details say why in plain words (the tools' own output goes only to the
debug log) and offer **Try again** and **Release page**; your installed SkyeLab is left as it was.

**macOS, "running from a temporary read-only copy":** when the app still carries the quarantine mark from its
download and was never moved in Finder, macOS runs it from a hidden read-only copy (App Translocation), where nothing
can be replaced. SkyeLab notices this before downloading anything and offers **Download** (the release page)
instead. In Finder, move SkyeLab into Applications (if it's already there, drag it out and back in), then reopen
it. SkyeLab never removes the quarantine mark itself. Likewise, a SkyeLab in a folder you can't write to (or run from
the disk image) says so before downloading. A copy that can't update itself (built from source) shows **Download**, which opens the release page.
