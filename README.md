# fiveblink

> **Status: Abandoned / Archived**
>
> This project is no longer maintained or actively developed. I tried using it, but it wasn't useful — instead it felt irritating — and I found no real use case for it.
>
> The repository and existing releases remain available as-is for reference.

A lightweight, open-source Windows 11 system tray app that displays non-blocking peripheral blink reminders across all apps — browsers, editors, terminals, and borderless games — without interrupting focus or intercepting input.

Built with **Tauri v2** (Rust + WebView2 + vanilla HTML/CSS/TypeScript). No accounts, no cloud, no telemetry.

## Download

Grab the latest Windows 11 (x64) build from [GitHub Releases](https://github.com/a-abuzar/fiveblink/releases/latest):

- **NSIS installer (`.exe`)** — recommended standard install
- **Windows Installer (`.msi`)** — MSI package
- **Portable (`.zip`)** — extract and run `fiveblink.exe` directly without installing
- **`SHA256SUMS.txt`** — SHA-256 checksums for all release artifacts

*(Releases are built automatically via GitHub Actions with MSVC static WebView2 loader linking. Because they are unsigned open-source builds, SmartScreen may show an "Unknown publisher" prompt on first run.)*

## Features

- **Strict Click-Through Transparent Overlay**
  - Covers the primary monitor (with an optional **All monitors** mode that spawns independent overlays per display to avoid mixed-DPI stretching).
  - Frameless, transparent, always-on-top, hidden from taskbar and Alt+Tab.
  - Enforces Win32 extended styles (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) alongside `pointer-events: none` in CSS.
- **Two Noticeable, Smooth Peripheral Cues**
  - **Subtle Border Pulse:** A 2–5px screen-edge border (3px default) with a layered inward glow fading smoothly over `480ms` in a customizable tint (default cool cyan `#7dd3fc`).
  - **Vignette Dim Blink:** A `farthest-corner` radial vignette plus top/bottom eyelid dim bands and a faint outer tint wash (visible on both light web pages and dark IDEs/terminals), fading down over ~200ms and restoring smoothly to 0% while keeping center text crisp.
  - **Both:** Runs both cues together.
  - Adjustable intensity (`5%`–`100%`, default `45%`), `prefers-reduced-motion` support (slower single fade without reducing your chosen intensity), and an optional **20-20-20 mode** (a calm 2.2-second double-pulse every 20 active minutes).
- **System Tray Controls**
  - Visual tray icon states: **active** (open eye, cyan iris), **manually paused** (closed lid), and **auto-paused** (amber indicator).
  - Right-click menu for Active/Paused toggle, preview pulse, Cue Mode, Cadence (`5s`, `10s`, `15s` default, `20s`, `30s`), Pause on Idle, Pause on Fullscreen, 20-20-20 mode, Launch at Windows Startup, Open Settings, and Quit.
  - Left-click the tray icon to open the Settings popover (closing the popover hides it back to the tray).
- **Smart Auto-Pause**
  - **Pause on Idle:** Pauses after 30 seconds of no mouse/keyboard input via Win32 `GetLastInputInfo` (handles 49.7-day tick rollover safely).
  - **Pause on Fullscreen:** Pauses when Windows reports `QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, or `QUNS_PRESENTATION_MODE` via Win32 `SHQueryUserNotificationState`. *(Tip: if you want reminders during borderless fullscreen games, toggle **Pause on fullscreen** off.)*
- **Local JSON Persistence**
  - All preferences are stored atomically in `settings.json` inside your Tauri app config directory (e.g., `%APPDATA%\com.fiveblink.app\settings.json`).

## Architecture

- `src-tauri/src/lib.rs` — App lifecycle, single-instance guard, overlay synchronization, Rust scheduler thread (`Condvar`-backed so paused state uses zero polling CPU), and Tauri IPC commands.
- `src-tauri/src/win32.rs` — Win32 API helpers (`SetWindowLongPtrW`, `SetWindowPos`, `GetLastInputInfo`, `SHQueryUserNotificationState`).
- `src-tauri/src/tray.rs` — System tray icon states, right-click menu, and live checkmark synchronization.
- `src-tauri/src/settings.rs` — Settings schema, sanitization, and atomic JSON load/save.
- `src/cues.ts` — Shared Web Animations API cue engine used by both the live screen overlay and the Settings bezel preview.
- `src/overlay.ts` / `index.html` — Transparent click-through overlay surface.
- `src/settings.ts` / `settings.html` — Compact Settings popover with live miniature monitor preview.
- `scripts/generate-icons.mjs` — Zero-dependency script generating PNG and multi-size ICO assets.

## Prerequisites (Windows 11)

- [Node.js](https://nodejs.org/) 20+ (includes `npm`)
- [Rust](https://rustup.rs/) stable toolchain
  - **Recommended:** `x86_64-pc-windows-msvc` with Visual Studio Build Tools (*Desktop development with C++* workload) for static WebView2 loader linking.
  - **Alternative:** `x86_64-pc-windows-gnu` with MinGW-w64 GCC on `PATH`.
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 11).

## Running in Development Mode

```powershell
npm install
npm run tauri dev
```

To run type-checking and frontend bundling without launching the desktop app:

```powershell
npm run build
```

To type-check the Rust backend directly:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```

To regenerate app and tray icons:

```powershell
npm run generate:icons
```

## Building a Standalone Windows Installer (`.exe` / `.msi`)

```powershell
npm run tauri build
```

Outputs are created under `src-tauri/target/release/bundle/` (or `src-tauri/target/<triple>/release/bundle/` when specifying `--target`):

- **NSIS installer (`.exe`):** `bundle/nsis/fiveblink_0.2.0_x64-setup.exe`
- **Windows Installer (`.msi`):** `bundle/msi/fiveblink_0.2.0_x64_en-US.msi`
- **Portable binary:** `src-tauri/target/release/fiveblink.exe`

*(If built with the GNU toolchain `x86_64-pc-windows-gnu`, ensure `WebView2Loader.dll` stays alongside `fiveblink.exe` for portable distribution; the MSVC toolchain links it statically.)*

## License

[MIT](LICENSE)
