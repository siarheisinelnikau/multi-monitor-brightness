# Multi-Monitor Brightness

*Brightness control without leaving the keyboard.*

An unobtrusive Windows utility for controlling external monitor brightness from the keyboard. Built in Rust, with a native desktop interface and a single executable. No installer, WebView, or .NET runtime required.

## Download

Download the versioned **MultiMonitorBrightness** executable from the [latest release](https://github.com/siarheisinelnikau/multi-monitor-brightness/releases/latest). It runs on Windows 10 and 11 x64 without an installer or additional runtime. Save it in a writable folder and run it.

**Upgrading from 0.2.0:** download the latest release manually, quit the old app from the tray, and replace your previous executable. Version 0.2.0 expects the old download name and cannot install releases that use versioned filenames. Normal AppData settings are kept. For portable mode, keep the existing `multi-monitor-brightness.json` beside the executable and launch with `--portable`. If you change the installed filename, update **Settings → Application → Use this executable** when Windows startup is enabled. From 0.2.1 onward, in-app updates support the versioned release names and preserve the installed filename and startup path.

## Screenshots

Actual application screenshots captured in preview mode with simulated monitors. Preview mode does not change physical monitor brightness or saved preferences.

**Launch animation:** three steel monitors settle in and a sun rises behind the middle one. A brightness slider under the name fills while the screens light up from left to right, the steel flares in the accent color, and an iris opens from the sun onto the live controls. It is drawn by the app itself, in both themes, and takes under two seconds. See the [opening frame](docs/screenshots/splash-opening.png) and the [iris opening onto the brightness popup](docs/screenshots/splash-handoff.png).

![Three steel monitors lit under a rising sun, with a full brightness slider under the name](docs/screenshots/splash-reveal.png)

**Brightness popup:** click the tray icon to adjust linked displays or each monitor separately.

![Brightness popup with shared and individual monitor sliders](docs/screenshots/brightness.png)

See the same popup in the [light theme](docs/screenshots/brightness-light.png).

**Profiles** saves and previews a brightness setup for specific displays.

![Brightness Profiles showing saved levels for two monitors](docs/screenshots/profiles.png)

**Settings** includes appearance, splash preferences, the installed version, and update checks. Scroll for Windows startup and keyboard shortcuts.

![Settings window with Appearance, Updates, and Application controls](docs/screenshots/settings.png)

**Light theme and Russian:** the same real Settings screen with immediate language and appearance preferences.

![Russian Settings window with the light theme selected](docs/screenshots/settings-light-russian.png)

**Schedule:** configure evening dimming and morning brightness restoration.

![Schedule window with dimming times, duration, target brightness, and fade preview](docs/screenshots/schedule.png)

## Features

- CPU rendering with Windows GDI presentation; no OpenGL or DirectX rendering backend.
- Reactive rendering: hidden windows skip painting, unchanged scenes keep their cached bitmap.
- A shared slider for all linked displays, plus an individual slider for each screen.
- Global, customizable brightness shortcuts. Relative changes preserve differences between displays.
- Smooth evening dimming with configurable start time, duration, target, and morning restoration.
- Per-monitor brightness memory, restored on launch and reconnection.
- Named profiles save brightness and link choices for individual monitors and apply from the popup.
- A compact brightness popup next to the tray icon: click, adjust, and dismiss.
- A separate preferences window for Settings and Schedule.
- English, Russian, French, German, Spanish, and Italian interfaces, including tray menus and updates.
- Saved light and dark themes, with immediate switching in Settings.
- GitHub update checks and in-app download, verification, replacement, and restart.
- Optional Windows autostart, launching quietly in the tray, and the app version in Settings.
- Background DDC/CI operations, throttled writes, and automatic display topology detection.
- A demo mode with simulated monitors, isolated from real brightness and saved preferences.

## Run

An ordinary launch controls your real monitors. **Preview** appears only when explicitly launched with `--demo`, which uses simulated displays. Exit the preview and run the executable without arguments to use real hardware.

Launch the downloaded executable. Enable **DDC/CI** in your external monitor's on-screen menu if the display reports that brightness control is unavailable. Launching again opens the existing app's popup, or its Settings window with `--settings`.

| Shortcut | Action |
| --- | --- |
| `Ctrl + Alt + Up` | Increase linked displays by 5 percentage points |
| `Ctrl + Alt + Down` | Decrease linked displays by 5 percentage points |
| `Ctrl + Alt + B` | Open the brightness popup |

Change the shortcuts and step size in **Settings → Apply shortcuts**. Windows reports conflicts with other applications in the same panel.

The shared slider sets linked displays to the same percentage; hotkeys and the tray's +/- actions adjust each linked display relative to its current level. Clear **Link** to exclude a monitor from shared controls and the evening schedule. Its individual slider remains available.

Click the tray icon to toggle the brightness popup. Press **Esc** or click outside it to dismiss. Open **Settings** or **Schedule** from the popup or the tray context menu. Preferences open beside the tray on the same monitor, with their native window frame kept inside the work area. Restoring a minimized preferences window returns it to the tray; switching tabs in an already open window preserves its position. Closing preferences keeps the utility running in the tray. Use **Quit** in the preferences footer or tray menu to exit.

```powershell
.\MultiMonitorBrightness-v0.4.4.exe --demo
.\MultiMonitorBrightness-v0.4.4.exe --portable
.\MultiMonitorBrightness-v0.4.4.exe --settings
```

Normally, settings live in `%APPDATA%\MultiMonitorBrightness\settings.json`. `--portable` stores `multi-monitor-brightness.json` beside the executable instead. The executable is self-contained; the JSON file holds your preferences. Demo mode neither reads nor writes these settings and does not register global shortcuts.

## Language and appearance

Open **Settings → Appearance** to choose **English**, **Русский**, **Français**, **Deutsch**, **Español**, or **Italiano**, and switch between **Light** and **Dark**. Changes apply immediately to preferences, the brightness popup, and application controls; the native tray menu updates its language immediately too. Windows controls the color of the native tray context menu and title bar.

Both choices are saved automatically, including in portable mode. Existing settings migrate to English and the established dark theme while preserving brightness, schedules, shortcuts, and update preferences. Changing appearance does not change monitor brightness. Monitor model names, paths, Windows diagnostics, and published release notes retain their original text.

**Show splash screen on launch** is on by default and applies when launching the executable or a shortcut, including when a running tray instance handles the launch. **Show splash screen when opening from tray** is off by default and applies to the tray icon and menu. Both choices are saved independently. A quiet Windows startup stays in the tray. **Reduce motion** and the Windows animation preference take priority over the splash effect.

Click the splash or press any key to skip ahead: the iris opens onto the controls at once.

Drag the brightness popup by its header. The app remembers that position and the separate Preferences window's position and size. Windows that would open outside the desktop are moved into an available work area.

Translations use the explicit English-key catalog in `src/locales.json`. English is the complete fallback. Catalog tests check that every translation is nonempty and preserves message arguments; settings tests cover older files and language/theme persistence.

## Windows startup

Enable **Start with Windows** in **Settings → Application**. This registers the current executable for your Windows account; administrator rights are not needed. Startup is off until you opt in. The app starts quietly in the tray when you sign in. The option also preserves `--portable` when enabled from a portable session.

Keep the executable in a stable folder. If you move it, open Settings and select **Use this executable** to update its startup location. Disable **Start with Windows** before removing the app. The registration lives in the current user's Windows Run key, rather than in the JSON preferences. Windows may delay startup apps or disable them through its own Startup Apps settings.

The version is always visible at the top of Settings and comes directly from Cargo package metadata.

## Updates

Open **Settings → Updates → Check for updates**, or use the tray context menu. The app checks the latest stable release from this repository; a background check runs shortly after each launch by default. Disable **Check for updates on startup** to prevent startup update requests; manual checks remain available. Downloads and installation always require clicking **Download and install**.

The app downloads the single Windows x64 executable and `SHA256SUMS.txt` over HTTPS, verifies the size, SHA-256, and Windows executable format, then finishes pending brightness changes and saves preferences. A helper waits for the current process to exit, replaces the executable with a recoverable backup, and restarts into Settings. The previous executable is removed after the new app initializes. Preferences, portable mode, and the existing autostart path are preserved.

The executable's folder must be writable. If an update cannot be downloaded or verified, the installed executable is left intact and Settings shows the error. No installer or administrator rights are required for a copy stored in your user folder.

## Evening dimming

Enable the schedule in **Schedule**. By default, brightness fades from each screen's remembered manual level toward 25%, starting at 20:00 over 60 minutes. At 08:00, the remembered levels return. If a scheduled display is asleep or disconnected, the app retries when it can communicate with that display again. Screens already below the target never get brighter during dimming.

Changing brightness manually pauses the schedule for the current evening. Use **Resume** to re-enable it immediately. Schedule output does not overwrite the remembered manual brightness. Times use the computer's local clock, including changes to time zone or daylight saving time. The app must be running for schedules and hotkeys to work; Enable **Settings → Start with Windows** to keep it available after signing in.

## Compatibility

- Windows 10/11, x86-64. The application draws on the CPU and presents through Windows GDI. Internet access is needed only for update checks/downloads.
- External displays that expose brightness through DDC/CI. The backend uses `GetMonitorBrightness` / `SetMonitorBrightness`, with a VCP `0x10` fallback.
- Built-in laptop panels, displays with DDC/CI disabled, and some docks, KVMs, or adapters may be unavailable. There is no software overlay or WMI fallback.
- Monitor preferences are keyed by the Windows monitor interface path, with a display-path fallback. Moving a display to a different port or adapter can create a new identity. Mirrored displays may expose ambiguous identities.
- Driver and monitor implementations vary. Physical brightness changes require validation on your hardware.

## Build from source

Install Rust (stable, MSVC toolchain) and Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. Rust 1.95 or newer is required.

This checkout now uses the reusable `rust-auto-updator` workspace as a local path dependency. Place it beside this project:

```text
github/
  luma-keys/
  rust-auto-updator/
    crates/rust-auto-updator/
    crates/rust-auto-updator-egui/
```

The companion workspace must also be present in CI before Cargo runs. It has not been published as a remote dependency yet; checking out only this repository is insufficient. Its README contains configuration and integration examples for other Rust applications.

```powershell
cargo run -- --demo
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
.\scripts\build.ps1
```

The build script reads the package version and creates `dist\MultiMonitorBrightness-vVERSION.exe` and `dist\SHA256SUMS.txt`, with the same versioned filename in the checksum. Only one architecture is offered, so the executable has no architecture suffix. `.cargo/config.toml` statically links the MSVC runtime. The icon, manifest, and default fonts are embedded. Only standard Windows and graphics-driver DLLs are needed at runtime.

The CI workflows run formatting, Clippy, tests, and a release build on Windows, then upload the executable as a build artifact. They require provisioning the companion workspace described above. CI and release builds use the tested Rust 1.96.1 toolchain.

Optional read-only hardware check (requires a live desktop): `cargo test read_hardware_brightness -- --ignored --nocapture`.

## Implementation

`src/monitors.rs` owns all physical monitor handles on a dedicated worker thread and releases them on refresh or shutdown. Writes are coalesced per monitor, and revision numbers keep delayed results from overwriting newer slider positions. Failed changes leave the last successful manual brightness intact. A separate thread registers and receives Win32 global hotkeys; egui handles the window and tray actions.

`src/host.rs` hosts egui with winit, CPU rasterization, and Windows GDI bitmap presentation. The Windows dependency tree contains no eframe, OpenGL, glutin, or wgpu renderer. Tray commands, hotkeys, monitor responses, saving, and schedules run independently of visible painting. The background logic deadline does not build a UI scene: it requests painting only when displayed state changes. Hidden windows do not rasterize; unchanged visible scenes skip rasterization and presentation. Windows expose events restore the retained bitmap. Pointer and repaint bursts coalesce to the current monitor's refresh period (60 Hz fallback when unavailable). The event loop waits for input or scheduled work rather than polling continuously.

The executable embeds native 16, 20, 24, 32, 48, 64, 128 and 256 pixel application icons. The tray sun is separately rasterized at Windows' small-icon metric for a readable silhouette. Run `scripts/inspect-icons.ps1 -Executable <path>` to load packaged icon resources and save PNG proofs without executing the application; this verifies resources rather than OS tray interaction.

Font and image uploads from hidden UI passes remain pending until the next visible paint. The shared CPU renderer retains its textures across the separate brightness and preferences windows. The vendored rasterizer's original license files are in `vendor/egui_software_backend`; binary notices are in `THIRD_PARTY_NOTICES.txt`.

Settings are written to a same-directory temporary file, synced, then replaced. An unreadable settings file is preserved and automatic saving is paused until it is fixed or moved. The evening scheduler derives its output from manual levels rather than progressively modifying its own previous output.

`src/updater.rs` is a product adapter: canonical repository, asset name, host version, restart arguments and compatibility with older portable update plans. The independent `rust-auto-updator` core owns the network worker, state machine, checksum verification and Windows installer. `rust-auto-updator-egui` supplies the update panel; its optional `style` module supplies the shared theme, palette and card container. The application retains preference persistence, pending brightness writes and the decision to exit after a successful update handoff.

## Status

Automated tests cover brightness scaling, schedule boundaries, shortcut validation, persistence, queued monitor operations, instance startup, popup placement, release selection, and update verification. Hardware compatibility is not yet certified.

The [0.3.0 verification notes](docs/verification-v0.3.0.md) record localization/settings tests, real screenshots in both themes, optimized renderer measurements, native tray callback checks, and remaining hardware/manual scope.

Live-window regression checks the brightness popup, separate preferences, reopening and minimizing windows, hidden brightness commands, background dimming/restoration, and Quit. Run `scripts\test-tray.ps1` and `scripts\test-tray.ps1 -Startup` on an interactive Windows desktop. The checks use simulated monitors and the installed menu callback, without injecting mouse/keyboard input or changing physical brightness.

Run `scripts\test-updater.ps1` for a native update regression using an isolated copy in `target`: it waits for a running executable to exit, replaces it, checks the backup, restarts the new copy, and cleans up its own fixture. Both normal process queries and a real Windows access-denied query are covered; replacement still waits for process termination and verifies the installed file hash. CI runs this regression too. Release selection, verification and startup-check unit tests now live in the companion workspace; run `cargo test --manifest-path ../rust-auto-updator/Cargo.toml --workspace --all-features --locked` to include them.

For a release-mode CPU renderer regression on an interactive Windows desktop, run `scripts\test-renderer.ps1`. It uses three seconds of warm-up and five seconds of measurement for Settings, the brightness popup, hidden startup, and a simulated slider drag. Native pointer input is ignored only in this opt-in benchmark, so desktop activity does not contaminate the idle workload. It verifies zero idle UI layout and rasterization, zero hidden paints, changing slider frames, and absence of OpenGL/DirectX modules. Reports separate background logic passes and retained OS-expose presentations. JSON results stay in `dist/render-tests`. This is a controlled input test; it does not establish subjective mouse latency on every machine.

## Short description

Keyboard-first brightness control for external monitors, with customizable hotkeys, a shared slider, smooth evening dimming, and per-monitor settings.

## License

GPLv3. See [LICENSE](LICENSE).

API references: [Windows monitor configuration](https://learn.microsoft.com/en-us/windows/win32/monitor/using-the-low-level-monitor-configuration-functions), [global hotkeys](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey), [egui-winit](https://docs.rs/egui-winit/0.37.0/egui_winit/), and [softbuffer](https://docs.rs/softbuffer/0.4.8/softbuffer/).
