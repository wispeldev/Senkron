# Changelog

All notable changes to **Senkron** will be documented in this file.

## [1.1.0] - 2026-11-28

### Added
- **Full Bilingual UI (`EN / TR`):** Built-in live English and Turkish language switching on both Windows Desktop (`desktop/src/i18n.rs`) and Android (`I18n.kt`) with persistent settings and system locale auto-detection.
- **Multi-Channel Sync (`USB > Wi-Fi > P2P > Bluetooth`):** Automatic transport ranking, upgrade, and off-Wi-Fi encrypted P2P reconnection once paired.
- **End-to-End Encryption (`SKEN` / AES-256-GCM):** Encrypted JSON control messages, binary file chunks, screen frames (`SKSC`), and low-latency audio frames (`SKAU`) with 3-number interactive pairing.
- **Instant Two-Way Shared Clipboard & Auto Screenshot Sync:** Automatic background clipboard and screenshot relay in both directions (Phone <-> PC).
- **Screen Mirroring, Real 2nd Display Mode & Two-Way Remote Control:** 60 FPS H.264 adaptive streaming, virtual monitor (`MttVDD`) script installer, low-latency PC audio streaming, touch/keyboard PC control, and PC-to-phone remote navigation.
- **Live Notes & File Transfer:** Lamport-clock LWW synced note cards and 256 KiB chunked SHA-256 verified file transfers.
- **Open-Source Infrastructure:** GitHub Actions CI (Windows Rust + Android Lint/Build), `README.md` (EN) & `README.tr.md` (TR) with annotated screenshots, `SECURITY.md`, `CONTRIBUTING.md`, `llms.txt`, and GNU AGPLv3 + Commercial dual licensing.
