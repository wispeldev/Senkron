# Changelog

All notable changes to **Senkron** will be documented in this file.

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
