# Cattos Paper

Cattos Paper is an open-source live wallpaper app for Windows, built to stay small and quiet in the background. It plays a muted looping video behind your desktop icons, with a separate wallpaper for every display. The settings UI is React + TypeScript in a Tauri v2 window; the wallpaper engine is Rust + Win32 + Media Foundation.

![Cattos Paper settings UI in preview mode](docs/screenshot.png)

## What it does

- **One video per display.** Assign an MP4, M4V, MOV, WMV, AVI, MKV or WebM file to each connected monitor and fit it with **Cover** or **Contain**.
- **Dynamic displays.** Monitors are enumerated with `EnumDisplayMonitors`, so hot-plugging, unplugging and rearranging displays is picked up without restarting. Assignments for disconnected displays are remembered for when they return.
- **Fullscreen auto-pause.** Playback pauses on the display covered by a fullscreen foreground app and resumes when it leaves.
- **Tray control.** Closing Settings destroys the WebView2 window and process; only the tray icon and the engine remain. The tray menu has **Open Settings**, **Pause / Resume** and **Quit**; left-clicking the tray icon reopens Settings.
- **Persistent settings.** Assignments and fit modes are saved to JSON under the app config directory (`%APPDATA%\app.cattospaper.desktop\settings.json`).
- **Small footprint.** No bundled browser at runtime beyond the WebView2 settings window, no background updater or telemetry. The sidebar reports the engine's working set against a 100 MB goal.
- **Preview mode.** The UI runs outside Tauri with a mock backend and mock displays, so it can be developed and tested on Linux or macOS.

## Start with Windows

The Windows installer registers Cattos Paper for the current user to launch in
the background when the desktop session starts. You can turn it off anytime
with **Start with Windows** in the Engine card or in **Task Manager → Startup
apps**. No account, server, administrator privileges or internet connection is
required. Windows may delay startup apps until the desktop is ready.

- An automatic launch starts the native engine and tray without creating a WebView2 settings window.
- Saved per-display assignments are restored independently of the settings window. Temporary desktop and graphics failures are retried with a capped cooldown.
- A normal launch or tray click opens Settings. The existing single-instance guard prevents duplicate engines.
- Uncheck the setting to remove the app's startup entry, or check it again to re-register the installed copy. If Windows Startup Apps or Task Manager has disabled Cattos Paper, re-enable it there as well. Uninstall removes the registration.
- The checkbox reflects the app's current registry registration, not Windows' separate Startup Apps approval policy. If you run the app from a different location, re-enable the checkbox to register that copy.
- For troubleshooting, a small local log is written to `%APPDATA%\app.cattospaper.desktop\startup.log` each time the process starts. Nothing is uploaded.

## Preview the UI on Linux or macOS

Requires Node.js 22 or newer.

```sh
npm install
npm run dev
```

Open the URL Vite prints (normally <http://127.0.0.1:1420>). Preview mode uses mock displays, lets you add and remove mock monitors, and previews files you pick from disk in the browser. No native wallpaper rendering happens outside Windows.

Useful checks:

```sh
npm run typecheck
npm test
npm run build
```

## Build the Windows installer

Prerequisites:

- Windows 10/11 (x64)
- Node.js 22 or newer
- Rust stable with the MSVC toolchain
- Visual Studio Build Tools with the "Desktop development with C++" workload
- WebView2 Runtime (included with Windows 11 and current Windows 10; install it from Microsoft if missing)

From a terminal in the repository:

```sh
npm install
npm run tauri build -- --bundles nsis
```

The NSIS installer is written to `src-tauri/target/release/bundle/nsis/`. For a development run with hot reload:

```sh
npm run tauri dev
```

### Automated builds

`.github/workflows/windows.yml` runs on `windows-latest` for pushes, pull requests and manual dispatches. It installs dependencies, runs the type check and tests, builds the NSIS installer, uploads it as a build artifact, and attaches it to a GitHub Release when a `v*` tag is pushed.

## How it works

| Area | Location | Notes |
| --- | --- | --- |
| Settings UI | `src/` | React 19, TypeScript, Vite. Works against the mock or Tauri backend. |
| Tauri host | `src-tauri/src/lib.rs`, `commands.rs`, `tray.rs`, `settings.rs` | Window lifetime, tray menu, commands, JSON persistence. |
| Engine loop | `src-tauri/src/engine/mod.rs` | One dedicated thread polls shared state, applies renderers, samples memory and publishes snapshots. |
| Windows engine | `src-tauri/src/engine/windows.rs` | Win32 desktop attachment, Media Foundation MediaEngine playback, D3D11 hardware acceleration, fullscreen detection. |
| Non-Windows stub | `src-tauri/src/engine/stub.rs` | Lets the Rust crate compile on other platforms for development; it does not render wallpapers. |

### Engine design

- **Desktop layer.** On startup the engine asks Explorer for the wallpaper `WorkerW` via `Progman`'s `0x052C` message and finds `SHELLDLL_DefView`. On the classic desktop it parents renderer windows to the `WorkerW` behind the icons; on the raised desktop (Windows 11, where `Progman` has `WS_EX_NOREDIRECTIONBITMAP`) it creates a layered child of `Progman` z-ordered directly below `SHELLDLL_DefView`. Explorer restarts or a changed host cause renderers to be rebuilt. On exit, renderers are paused, shut down and their windows destroyed so wallpapers do not stick.
- **Playback.** Each monitor gets a clipped container window and a child video window. A shared D3D11 device feeds a DXGI device manager, and an `IMFMediaEngine` renders into the child HWND with `MF_MEDIA_ENGINE_FORCEMUTE`. Video is muted and looped. Native video size determines layout: `contain` letterboxes inside the monitor, while `cover` scales up and crops at the container edges.
- **State flow.** The engine thread checks for state changes every 120 ms and publishes a single serializable `Snapshot` to the UI over a Tauri event only when the visible state changes. Commands update shared state immediately and persist assignments; the engine reconciles live renderers on its next tick.
- **Auto-pause.** Every tick the engine checks the foreground window: if it is visible, not minimized, not the desktop or taskbar, and its rectangle covers its monitor, playback is held. User-requested pause is separate and survives fullscreen transitions.
- **Teardown.** `RunEvent::ExitRequested` with no exit code is prevented so closing Settings does not quit the app. Quitting from the tray shuts the engine down on its thread before `app.exit(0)`. Closing Settings calls `window.destroy()`, not just `hide()`, so the WebView2 process goes away.

## Memory notes

The settings WebView2 is only alive while Settings is open. The resident Rust engine keeps one polling thread, a small amount of Win32 state and one MediaEngine decoder per active display; hardware decode keeps CPU and GPU copy costs low. Actual working set depends on video codecs, resolution, frame rate and how many displays are playing, so the 100 MB goal shown in the UI is a target rather than a hard cap. Measured values appear in the sidebar's "Engine memory" card.

## Windows startup smoke test

Test the installer on real Windows hardware after CI succeeds:

1. Install the candidate build, assign a local H.264 MP4, enable **Start with Windows**, and quit from the tray.
2. Restart Windows; after the desktop loads, the wallpaper should play and the tray icon should appear without Settings opening.
3. Launch Cattos Paper from Start: Settings should open and only one engine process should exist.
4. Repeat after a shutdown and cold boot, then with multiple displays; restart Explorer and check that playback recovers.
5. Disable **Start with Windows**, quit, and sign out/in: the application should not launch by itself.
6. Test without a network connection. If startup fails, inspect the local startup log before quitting or relaunching the app.

## Testing and status

- `npm test` runs Vitest tests covering UI flows, the mock backend, layout and formatting helpers.
- `cargo test --manifest-path src-tauri/Cargo.toml` runs the Rust unit tests on Windows (and in CI); `cargo check --tests --target x86_64-pc-windows-msvc` type-checks the Windows host and engine from any platform.
- The Windows engine's real desktop attachment, Media Foundation playback and installer runtime are not covered by automated runtime tests here; verify them on real Windows hardware before treating a build as stable. CI builds the installer on `windows-latest`.

## Known limitations

- Windows only for actual wallpapers. Linux and macOS are supported for settings UI preview only.
- Playback depends on Media Foundation codecs installed on the machine. H.264/AAC MP4 is the most reliable choice; HEVC and some containers may require Microsoft Store codec extensions.
- Audio is intentionally always muted. Encrypted or DRM-protected videos are not supported.
- Only local video files can be assigned; there are no web wallpapers, playlists or per-display playlists yet.
- The desktop-layer attachment follows Explorer's `Progman`/`WorkerW` conventions, which could change in future Windows updates.
- Closing Settings keeps the tray app running intentionally. Use **Quit** in the tray menu to stop the engine.

## License

MIT. See [LICENSE](LICENSE).
