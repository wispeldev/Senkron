# Security Policy

## Supported Versions

Only the latest release (`1.1.x`) is actively maintained with security fixes.

## Security Architecture

Senkron is designed for private, direct device-to-device synchronization without a central file or clipboard relay server:

- **End-to-End Encryption (E2EE):** All trusted sessions encrypt JSON control messages, binary file chunks, screen frames (`SKSC`), and audio frames (`SKAU`) using AES-256-GCM (`SKEN` framing) with per-session derived keys and replay-window protection.
- **Explicit Pairing:** Devices must complete a short-lived interactive 3-option numeric challenge (`PairChallenge`) before a 256-bit `pair_token` is issued. Untrusted peers cannot self-trust or hijack an active session.
- **Local-First Transports:** USB (ADB reverse / RNDIS / NCM), LAN (Wi-Fi), direct UDP hole-punched P2P (with encrypted Nostr signaling tickets), and Bluetooth RFCOMM/SPP.
- **Android Permissions:** Accessibility Service, Overlay, and Foreground Service permissions are strictly optional and used only for background clipboard capture, remote input control, and screen dimming when enabled by the user.

## Reporting a Vulnerability

If you discover a security vulnerability, please **do not** open a public GitHub issue.

Instead, report it privately via **GitHub Security Advisories** ("Report a vulnerability" in the Security tab of this repository). Please include:

1. Affected component (`desktop`, `android`, or `protocol`) and version.
2. Clear reproduction steps or proof-of-concept.
3. Potential impact.

We will acknowledge receipt within 72 hours and coordinate a fix before public disclosure.
