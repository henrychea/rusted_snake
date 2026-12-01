# Changes

## 1.1.0 — December 2026

### New

- Razer Synapse-style per-device cards on the Devices page: device artwork from OpenRazer
  (`getDeviceImage`), serial, firmware, battery and capability chips, and the customization
  tabs the device supports.
- Per-device workspace tabs. Opening a device shows a header with a back link, a live device
  summary, and Buttons, Performance and Lighting tabs scoped to that device. The tab set
  follows the device capabilities, and a direct link to a page keeps its tab.
- OpenRGB card on the Devices page: lists OpenRGB devices, shows which are supported, and
  opens the OpenRGB lighting source for a device.
- Custom devices on the Devices page, listed apart from the OpenRazer devices. The first one
  is the Razer Leviathan V2 X speaker: **Fix volume** writes the WirePlumber soft-mixer rule,
  holds the sink low across the restart, sets the hardware PCM 1 control to 100% through the
  ALSA mixer, then leaves the sink at 100%. A live status shows whether the speaker is
  detected and whether the soft-mixer rule is in place.
- `packaging/appimage/build-appimage.sh` builds a self-contained AppImage with the binary,
  `libasound.so.2` and a minimal `alsa.conf`; the README lists what stays on the host.

### Changed

- Lighting and performance pages follow the selected device and reset their controls when
  the device changes.
- Shared widgets and card layout updated so the device rail, chips, sliders and status rows
  match the new per-device layout.

## 1.0.0 — November 2026

A complete rewrite in Rust with [GPUI](https://gpui.rs). The Java/JavaFX application and
its Maven modules are gone; the new application is a native binary with a new,
Razer Synapse-inspired dark interface.

### New

- Rust workspace: `rusted-snake-core`, `rusted-snake-backend`, `rusted-snake-ui`, and the
  `rusted-snake` binary.
- GPUI interface with a device rail, live OpenRazer status, cards, chips, sliders and a
  neon-green theme (`#44d62c`) on layered charcoal surfaces.
- Devices page with model, firmware, serial, battery, DPI, polling rate and live device
  discovery.
- Buttons page with onboard profile slots, Naga side plate selection, a mouse diagram with
  clickable markers, and a button editor drawer.
- Onboard profile reading, writing and verification ported to Rust over raw HID, including
  read-only probing for unknown Razer mice.
- Automatic backup of every onboard profile before the first write, plus backup/restore
  from Settings. Backups remain compatible with Snake's JSON format.
- Performance page with onboard DPI stages and live DPI/polling-rate controls.
- Lighting page with overall and per-zone brightness, hardware effects, effect colours,
  speed/direction controls and a custom HSV colour picker. Logos, scroll wheels, side
  strips and backlights use OpenRazer's prefixed zone methods (`setLogoStatic`,
  `setScrollSpectrum`, ...), so the same page works across devices.
- Software spectrum, breath and audio-reactive effects for static-only devices. Audio
  capture uses PipeWire/PulseAudio through `parec`; the default source follows what is
  playing.
- Macro sets and macros that press a key, type text or run a command, with Once,
  While-held and Toggle repeat modes. The macro engine grabs Razer input devices with
  evdev and injects through a uinput virtual keyboard, then releases everything on exit.
- Settings page with experimental onboarding writes, startup-with-the-computer, permission
  instructions, OpenRazer diagnostics and the about panel.
- StatusNotifierItem tray icon with Show, page shortcuts and Quit.
- **Close to tray** setting (Settings → Window). When enabled, closing removes the window
  from the taskbar and window switcher while the app and its effects/macros stay alive in
  the tray. Show opens a new window at the last page. When disabled, closing quits.
  The GPUI Linux event loop is vendored with a small patch so it can stay alive with no
  windows; this removes the 1x1 background window that previously appeared in switchers.
- Tabbed lighting sources: OpenRazer and an OpenRGB tab driven by the `openrgb` command,
  with OpenRGB modes, zones, colours, brightness and speed for devices OpenRazer misses.
- `bin/rusted-snake` launcher that builds on first run, fast-forwards from git when clean,
  and starts the release binary.
- `install.sh` for user or system installs: release binary, desktop entry, hicolor icons,
  optional udev rules, cache refresh and uninstall. The desktop entry uses the
  `com.henrychea.RustedSnake` application ID.
- Ship udev rules for raw HID and uinput access, a desktop entry, and app icons.
- `--page` argument for opening a specific page.
- Static landing page in `site/` with self-hosted Geist and JetBrains Mono, real app
  screenshots and the install guide. No build step or external runtime.
- GitHub Pages workflow that publishes the landing page from `site/` on every push to
  `main`.

### Removed

- Java, JavaFX, Maven, the old theme modules, the old images and the old launcher.
- The in-app updater. The launcher handles updates; live effects and macros run while the
  window is open. The tray icon returns for devices with a StatusNotifier host.
- Per-app macro lists, macro recording and the classic layout designer from older Snake
  versions.

Older history (up to 2021) is in the git log and at
https://github.com/bithatch/snake. The intermediate Linux fork is at
https://github.com/ScoobyDouche/snake.
