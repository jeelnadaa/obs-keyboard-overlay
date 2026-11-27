# Chibi Agent Overlay

Download the desktop or OBS ZIP from the [latest Windows release](https://github.com/jeelnadaa/obs-keyboard-overlay/releases/latest). Extract the whole package, including the updater and version file.

To update the desktop app, choose **Check for updates** in the tray menu. For OBS, open the source properties and choose **Check for plugin updates**. The updater checks the installed version, asks before downloading the matching ZIP, verifies its SHA-256 against GitHub, and asks you to close the host before installing. Open the host again after installation. Windows may request administrator permission for a Program Files installation. Existing installations from before the updater was added need one manual ZIP upgrade.

Each new first-parent commit pushed to `main` gets a stable release after its Windows tests and build pass. The release version is `0.1.N`, where N is the mainline commit count. Release tags point to the exact source revision. A manual workflow run retries the selected main revision.

A native Windows x64 keyboard and mouse overlay with a standalone desktop host and an OBS Studio 33 source. Both use the same layered character art, keyboard layout, input state and renderer.

## Run

Extract the entire desktop zip and start **reyna-overlay.exe**. Right-click its notification-area icon for layouts, lighting, opacity, size, fullscreen visibility and startup. Choose **Move overlay…** or press **Ctrl+Shift+F9**. Drag the desk to position it, then click **Lock position** above the desk. Locking saves the location and restores click-through. While unlocked, drag the bottom-right grip to resize the entire overlay proportionally. The desktop renders at the new window size, including on high-DPI displays.

**Gaming essentials** is the default for new profiles. It shows the left side of a staggered ANSI keyboard from Tab through R, Caps through F, Shift through C, and the left modifiers through Space. Pale lilac WASD caps mark movement and plum caps mark ability bindings. Use **Keyboard layout** in the tray menu or OBS Source Properties to choose Gaming essentials, Full 100%, TKL or 65%. In OBS, drag the source in the scene preview and click its padlock in Sources to lock its position.

For OBS, close Studio and extract the plugin zip into its install directory, merging the `obs-plugins` and `data` folders. Restart Studio, choose **Sources → + → Chibi Agent Overlay**, then configure Source Properties. In Source Properties, **Show overlay on** selects **Stream only** (default), **My monitor only**, or **My monitor and stream**. The stream destination is the OBS scene, including its preview, recordings and live output. The monitor destination draws a topmost window over borderless gameplay while the source is visible. Click its tray icon to unlock or lock it. OBS hosts both destinations in-process. The monitor window requests Windows capture exclusion to avoid a second copy in supported screen captures. Capture hardware and capture methods that bypass Windows exclusion can still see what is on the monitor. Desktop mode uses a compositor-managed layered window. True exclusive fullscreen can bypass the Windows compositor.

## Choose a character

In the desktop tray menu, open **Character** and select **Reyna**, **Jett**, **Chamber**, or **Omen**. In OBS, select the character in **Source Properties → Character**. An explicit OBS choice applies to that source and its monitor overlay. All four characters use the same bindings and size controls.

## Rebind a keycap

On desktop, unlock the overlay with **Ctrl+Shift+F9**. In OBS, right-click the source and choose **Interact**. Click a keycap, then press the physical key you want it to display and follow. Click outside the keycaps to cancel. If the new key already appears on another cap, the two assignments swap. Bindings are saved per layout in the shared config. The assignment affects the overlay only.

## Configure

The hosts read `%APPDATA%\ReynaOverlay\config.json` and pick up valid edits automatically. A `config.json` beside the EXE or DLL takes precedence for a portable installation. OBS scene-specific properties override corresponding shared values. See `config.default.json` for all options. Set `peak_reset_seconds` to zero to retain the session peak. Ability bindings use key labels from `assets/ansi.json`.

The render loop samples input at the selected frame rate. During inactivity it coalesces the slow breathing and lighting animation to approximately 12 updates per second.

A theme folder contains the PNG layers in `assets/themes/reyna-chibi`. Duplicate that directory, replace its artwork with transparent layers sharing the same anchors, and use the folder name in the theme setting. The right-hand variants include the mouse, including a simultaneous-click pose.

## Build

Use 64-bit Windows, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK.

~~~powershell
cargo test --locked -p reyna-core
.\scripts\package-release.ps1
~~~

The unpacked builds and two distributable zips are under `dist`. To install a locally built DLL into OBS, run `.\scripts\install-obs-plugin.ps1` with write access to the chosen OBS directory. The build imports libobs by its C ABI and requires obs.dll only inside the OBS host.

Input uses Windows background Raw Input for keyboard and mouse. Counts and animation state stay in memory. The plugin shares one listener across source instances. If another component owns a Raw Input device class in OBS, the listener uses passive Windows event observation for that class. In that fallback, mouse travel uses desktop pointer movement and can be limited when a game locks the pointer. Performance and exclusive fullscreen behavior depend on the host, display and OBS settings.

