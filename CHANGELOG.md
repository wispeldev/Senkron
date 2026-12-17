# Changelog

All notable changes to **Senkron** will be documented in this file.

## [1.1.7] - 2026-12-17

### Added
- **Windows Auto-Start (`--minimized` / `--tray`):**
  - Added native Win32 Registry startup management (`desktop/src/autostart.rs`, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) using `std::env::current_exe()` so any user can launch Senkron silently in the system tray at Windows logon without admin/UAC prompts.
  - Added `--minimized` / `--tray` CLI flags in `desktop/src/main.rs` and a **Start with Windows / Windows ile Başlat** toggle card inside **Home → Advanced**.

### Changed
- **Zero-Compromise Desktop RAM Optimization:**
  - Tuned Tokio multi-thread runtimes (`desktop/src/main.rs`, `desktop/src/service.rs`) to 2 worker threads / 512 KB stacks, eliminating unnecessary idle threads while preserving full 60 FPS H.264 and Gigabit USB/Wi-Fi throughput.
  - Downscaled Clipboard UI preview textures to max `480px` (`desktop/src/ui.rs`) while keeping full-resolution original images untouched on disk for Copy/Save.
  - Added automatic eviction of transient UI textures (`clipboard_textures`, `window_thumbs`, idle `remote_screen_tex`) when switching pages or minimizing to tray, plus Windows working-set trimming (`SetProcessWorkingSetSize`) on tray hide (~80 MB → ~7 MB Working Set in tray).

### Fixed
- **Zero-CPU Idle in System Tray (Windows):**
  - Fixed an `eframe 0.29` / `winit 0.30` hidden-window bug where `SW_HIDE` prevented Windows from delivering `WM_PAINT`, causing `eframe` to spin one CPU core at 100% (`ControlFlow::Poll`) while minimized to tray. Hiding the window via `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` off-screen (`-32000, -32000`) and muting non-pairing UI repaints while hidden drops tray CPU usage to **0.0%**, while automatically waking on incoming pairing challenges.
- **Instant PC → Android Clipboard Reliability:**
  - Upgraded Desktop `ClipboardBridge` (`desktop/src/ui.rs`) with `GetClipboardSequenceNumber()` fast-path (`120 ms` poll, 0% idle CPU), 6x retry backoff when another app momentarily locks `OpenClipboard`, cross-kind cache clearing, and `last_remote_seq` echo tracking so re-copying the same text locally always syncs immediately.
  - Updated Android `LanSyncEngine.kt` (`WsFrame.ClipboardHistory`) to apply fresh remote copies (created within the last 2 minutes) directly to the Android system clipboard after brief Wi-Fi sleep/reconnects.

## [1.1.6] - 2026-12-10

### Added
- **Windows System Tray & Close-to-Tray (Desktop):**
  - Added a native Win32 `Shell_NotifyIconW` system tray module (`desktop/src/tray.rs`) with `TaskbarCreated` recovery, left/double-click window restore, and a localized (`TR / EN`) right-click context menu (`Senkron'u Aç` / `Open Senkron`, `Çıkış` / `Quit`).
  - Wired window close (`X`) in `desktop/src/ui.rs` to cancel exit and hide Senkron cleanly to the system tray while keeping sync, clipboard, and network services running in the background.
- **Android Accessibility Service Recovery Banner:**
  - Added a live warning banner in `ClipboardScreen.kt` when Auto Clipboard Sync is enabled but `SenkronClipboardAccessibilityService` is unbound or stopped by HyperOS/battery management, with a 1-tap shortcut to Accessibility settings.
- **Release Security & Path-Scrubbing Hardening:**
  - Embedded Win32 PE `VERSIONINFO` metadata (`ProductName`, `FileDescription`, `CompanyName`, `OriginalFilename`, `LegalCopyright`) in `desktop/build.rs`.
  - Upgraded `.github/workflows/release.yml` with `--remap-path-prefix` builds (zero local/runner paths embedded in `senkron-desktop.exe`), `SHA256SUMS.txt` generation, and GitHub SLSA Build Provenance Attestations (`actions/attest-build-provenance@v2`).

### Fixed
- **2nd Display Black Screen on Android:**
  - Made `SecondDisplayReceiverOverlay` mutually exclusive with `when (currentRoute)` in `SenkronScreen.kt` so an underlying `MediaScreen` never mounts a second competing `TextureView` that steals `H264SurfaceDecoder.activeSurface`.
  - Hardened `PcScreenInteractiveCanvas` (`MediaScreen.kt`) to unconditionally detach/release its `Surface` on dispose and `AndroidView.onRelease`.

## [1.1.5] - 2026-12-05

### Fixed
- **2nd Display & Screen Mirroring Rendering (Android):**
  - Replaced `SurfaceView` with `TextureView` and explicit `fitModifier` (`fillMaxHeight`/`fillMaxWidth` + `aspectRatio`) in `MediaScreen.kt` (`PcScreenInteractiveCanvas`) so portrait-to-landscape transitions in 2nd Display mode never crop or misalign the PC screen on Android 14–15 / Xiaomi HyperOS, and pinch-to-zoom/pan clips cleanly.
  - Set `MediaCodec.VIDEO_SCALING_MODE_SCALE_TO_FIT` in `H264SurfaceDecoder.kt` so hardware decoders never crop 16:9 desktop frames on tall phone screens.
- **Smooth Extended Monitor-Edge Crossing (Windows 11):**
  - Updated `apply_smooth_edge_crossing()` and `restore_smooth_edge_crossing()` in `desktop/src/screen.rs` to disable and restore Windows 11's `SPI_SETWINARRANGING` (`0x0083`) alongside `SPI_SETDOCKMOVING` (`0x0091`), eliminating sticky monitor-edge resistance when dragging windows onto the extended 2nd display.
- **Android Background Clipboard Cue Matching:**
  - Updated `COPY_CUE_REGEX` in `SenkronClipboardAccessibilityService.kt` to use Unicode letter boundaries (`(?<!\p{L})...(?!\p{L})`) instead of `\b` so underscore-joined Android resource IDs (`action_copy`, `copy_link`, `btn_copy`) match reliably without false positives.

## [1.1.4] - 2026-12-03

### Fixed
- **Android Soft Keyboard (IME) Stability:**
  - Enforced strict IME protection in `SenkronClipboardAccessibilityService` and `LanSyncEngine` so the 1x1 background clipboard focus probe (`ClipboardOverlayReader`) never opens while the soft keyboard is visible (`TYPE_INPUT_METHOD`), deferring pending probes until `500 ms` after the keyboard closes.
  - Replaced substring copy-cue checks with word-boundary regex matching (`COPY_CUE_REGEX`) and removed noisy non-copy speculative triggers (`isActionOrMenuNode`, `app_switch`, arbitrary toast/notification probes) to eliminate HyperOS "displaying over other apps" flashes while preserving reliable background clipboard sync.
- **Android Foreground Service & System Bar Polish:**
  - Removed live per-tick `rttMs` updates from `SenkronForegroundService`'s notification text, unified searching/connecting summaries, deduplicated `nm.notify()` calls to genuine text/projection state transitions, and guarded redundant `startService()` calls from `MainActivity.onStart()`.
  - Switched `MainActivity` `enableEdgeToEdge` style updates from `SideEffect` to `LaunchedEffect(isDark)` so system bar styling only re-runs when the active theme changes.

## [1.1.3] - 2026-12-03

### Added
- **Warm Obsidian Dark Theme (New Default):**
  - Added full dark-mode support as the new default theme on both Windows Desktop (Rust/egui) and Android (Kotlin/Jetpack Compose).
  - Added a 1-click Light/Dark theme toggle next to the `TR / EN` language switcher with persistent preferences (`settings.json` on Desktop, `SharedPreferences` on Android).
- **Platform Chrome & System Bar Integration:**
  - Wired Windows native dark titlebar switching via `ViewportCommand::SetTheme` so the window frame matches the active theme.
  - Added Android cold-start dark XML theme (`values-v27/themes.xml`) and dynamic `enableEdgeToEdge` status/navigation bar contrast updates to eliminate white flash on launch.

### Changed
- **Theme-Aware Surface & Contrast Polish:**
  - Updated all 6 note card color tints to adapt cleanly between Light and Dark palettes while keeping video preview stages on a fixed dark surface.
  - Improved active chip contrast with inverted-ink foreground tokens (`chip_active_fg`) and fixed Bluetooth preview CTA button contrast on `slate_ink` surfaces.

## [1.1.2] - 2026-12-02

### Fixed
- **Two-Way Remote Control (Phone <-> PC):**
  - Unified Android `PcScreenInteractiveCanvas` touch handling into a single `awaitEachGesture` pipeline (`MediaScreen.kt`), fixing a Jetpack Compose conflict where stacked `detectTapGestures` and `detectDragGestures` consumed each other's `down` events and blocked taps, drags, scrolling, and cursor movement.
  - Added smooth single-finger PC cursor movement in click modes, removed the 300ms double-tap delay on single clicks, and prevented outer `verticalScroll` from stealing canvas touches.
  - Separated Windows `SendInput` cursor `MOVE` from `LEFTDOWN`/`LEFTUP` (`4 ms` hover settle, `15 ms` click hold) in `desktop/src/screen.rs` so modern apps (Chrome, Electron, Taskbar, UWP) reliably register remote clicks.
  - Added `latest_pos()` release fallback in `desktop/src/ui.rs` so PC-to-phone taps are never dropped if `pointer_interact_pos()` is empty on release.
- **Screen Mirroring (H.264 HW Streaming):**
  - Fixed a Phone -> PC H.264 decoder deadlock in `desktop/src/network.rs` where Windows Media Foundation MFT buffering (`Ok(None)` on the first IDR) caused all subsequent P-frames to be dropped.
  - Fixed PC -> Phone `H264SurfaceDecoder` dropping the initial `SPS+PPS+IDR` keyframe on brief hardware startup timeouts (`4 ms` -> `25 ms`) and clearing `waitingForConfigOrKeyframe` before `queueInputBuffer` succeeded.
  - Throttled drop-induced PC -> Phone keyframe requests (`600 ms`) to prevent IDR congestion storms.
- **Android Background Clipboard & Keyboard Stability:**
  - Added a zero-toast `ClipDescription.timestamp` gate in `LanSyncEngine` so background probes only call `primaryClip` when new clipboard content was actually copied.
  - Added `typeViewLongClicked`, icon/toolbar/menu triggers, and self-toast filtering so copying from SMS apps and icon-only copy buttons works reliably.
  - Set `SOFT_INPUT_STATE_UNCHANGED` on `ClipboardOverlayReader` and deferred speculative probes while the soft keyboard (IME) is visible (`pendingProbeOnImeClose`) to eliminate keyboard open/close bouncing while typing.
- **CI & Rust 1.100 Compatibility:**
  - Resolved all Rust 1.100 Clippy warnings across `desktop/src/{ui,network,p2p,screen,video_hw}.rs` so GitHub Actions CI passes cleanly with `-D warnings`.

## [1.1.1] - 2026-11-29

### Fixed
- **Android Background Clipboard on Android 12–15 & Xiaomi Dual Apps (`u999`):**
  - Switched `ClipboardOverlayReader` to prefer `TYPE_APPLICATION_OVERLAY` over `TYPE_ACCESSIBILITY_OVERLAY`, removed `FLAG_ALT_FOCUSABLE_IM`, and set `alpha = 0.01f` so Android 12+ `WindowManager` reliably grants brief focus for background clipboard reads.
  - Added recursive child-node cue scanning (`collectSubtreeCues`), `Locale.ROOT` matching, `TYPE_ANNOUNCEMENT` / in-app snackbar detection, async follow-up retry probing, and Display-0 `TYPE_WINDOWS_CHANGED` sheet-close detection so Share → Copy Link works even inside Xiaomi Dual Apps (`user 999`).
- **Android Background Notification & Battery Usage:**
  - `SenkronForegroundService` now automatically stops searching and removes its notification after 2 minutes idle in the background when disconnected (`START_NOT_STICKY`).
  - Added a one-tap **Stop / Durdur** action button directly in the notification and wired live TR/EN localization to all notification strings.

### Changed
- **Licensing:** Switched from MIT to **GNU AGPLv3 + Commercial Dual License** (`LICENSE`, `README.md`, `README.tr.md`, `CONTRIBUTING.md`, `llms.txt`).
- **Release Automation:** Added `.github/workflows/release.yml` to automatically build and publish `senkron-desktop.exe` and `Senkron.apk` on version tags (`v*`).

## [1.1.0] - 2026-11-28

### Added
- **Full Bilingual UI (`EN / TR`):** Built-in live English and Turkish language switching on both Windows Desktop (`desktop/src/i18n.rs`) and Android (`I18n.kt`) with persistent settings and system locale auto-detection.
- **Multi-Channel Sync (`USB > Wi-Fi > P2P > Bluetooth`):** Automatic transport ranking, upgrade, and off-Wi-Fi encrypted P2P reconnection once paired.
- **End-to-End Encryption (`SKEN` / AES-256-GCM):** Encrypted JSON control messages, binary file chunks, screen frames (`SKSC`), and low-latency audio frames (`SKAU`) with 3-number interactive pairing.
- **Instant Two-Way Shared Clipboard & Auto Screenshot Sync:** Automatic background clipboard and screenshot relay in both directions (Phone <-> PC).
- **Screen Mirroring, Real 2nd Display Mode & Two-Way Remote Control:** 60 FPS H.264 adaptive streaming, virtual monitor (`MttVDD`) script installer, low-latency PC audio streaming, touch/keyboard PC control, and PC-to-phone remote navigation.
- **Live Notes & File Transfer:** Lamport-clock LWW synced note cards and 256 KiB chunked SHA-256 verified file transfers.
- **Open-Source Infrastructure:** GitHub Actions CI (Windows Rust + Android Lint/Build), `README.md` (EN) & `README.tr.md` (TR) with annotated screenshots, `SECURITY.md`, `CONTRIBUTING.md`, `llms.txt`, and GNU AGPLv3 + Commercial dual licensing.
