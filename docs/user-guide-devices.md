# User guide: devices

## Device hub

Open it with <kbd>⌥⇧⌘D</kbd> (<kbd>Ctrl+Alt+D</kbd> on Linux and Windows), or **Devices** in the status bar, pressed while the tab shows. The key or button again, or <kbd>Esc</kbd> in the tab, hides it. It
lists your iOS Simulators (macOS with Xcode) and Android emulators and devices (needs the Android SDK: SkyeLab looks in
`ANDROID_HOME`, `ANDROID_SDK_ROOT`, Android Studio's default folder, then `PATH`). **Boot** starts a device. Running devices are listed first. A booted one has **Screenshot**,
**Open URL…**, **Install app…** and, last and in a quieter red outline, **Shut down**. Shut-down devices fold into a
**Shut down (N)** group of one-line rows, each with **Boot**: closed while a device runs, open when none does, and
with a filter field once it holds more than eight. **Refresh** reloads the list.

Agents can use a booted simulator or emulator too (the `device_` tools; never a physical phone). An agent opens one for its thread, then takes screenshots
and, on Android, taps, types and presses Home or Back. One thread holds a device at a time; another thread is refused.
The device's row reads **Used by <thread>** and shows the screen after each thing the agent does. **Take back** stops
the agent at once: no agent can use that device again until you click **Let agents use**. Closing or archiving the
thread frees its devices. Agents can't boot a device: boot it here first. iOS Simulators take no taps or typing
from agents (`simctl` has no input commands), only screenshots.
