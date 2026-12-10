<p align="right">
  <b>English</b> · <a href="README.tr.md">Türkçe</a>
</p>

# Senkron

<p>
  <img src="https://img.shields.io/badge/version-1.1.6-C85A32?style=flat-square" alt="Version 1.1.6" />
  <img src="https://img.shields.io/badge/Desktop-Rust-DEA584?style=flat-square&logo=rust&logoColor=18181B" alt="Desktop: Rust" />
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-18181B?style=flat-square" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Android-8.0%2B-1E7A55?style=flat-square" alt="Android 8.0+" />
  <img src="https://img.shields.io/badge/E2EE-AES--256--GCM-2B4C7E?style=flat-square" alt="AES-256-GCM E2EE" />
  <img src="https://img.shields.io/badge/license-AGPLv3%20%7C%20Commercial-71717A?style=flat-square" alt="AGPLv3 / Commercial License" />
</p>

A **cloud-free**, end-to-end encrypted (**AES-256-GCM**) workspace connecting your Windows PC and Android phone for **instant shared clipboard, automatic screenshot sync, notes, file transfer, screen mirroring, 2nd display mode, and two-way remote control**. Includes a default **Warm Obsidian Dark Theme** with 1-click Light/Dark toggling and built-in **English / Turkish** live language switching on both platforms.

<p align="center">
  <img src="docs/screenshots/en/hero_overview.png" alt="Senkron Overview" width="100%" />
</p>

## Key Features

- **Works Even Without Wi-Fi (P2P / Mobile Data / USB / Bluetooth):**
  Once paired over Wi-Fi, your phone and PC stay linked even when you leave Wi-Fi and switch to **mobile data (4G/5G)** or another network. Senkron automatically reconnects via encrypted **P2P (Remote Access)** so screen streaming, remote control, files, notes, and clipboard keep working seamlessly. The fastest transport is always chosen automatically: **`USB > Wi-Fi > P2P > Bluetooth`**.
- **Instant Two-Way Shared Clipboard & Auto Screenshot Sync:**
  - Copy text/links or **take a screenshot on your phone**, and it lands in your PC clipboard at the exact same moment (ready for `Ctrl + V`).
  - Copy text or **take a screenshot on your PC (`Win + Shift + S` / `PrtScn`)**, and it instantly appears in your phone's clipboard.
- **Two-Way Remote Control (Phone ↔ PC):**
  - **Control PC from Phone:** Tap directly on the live PC stream for **Left Click**, **Right Click** (or long press), **Double Click**, **Drag**, scroll, and type via the built-in **PC Keyboard**.
  - **Control Phone from PC:** Use your mouse and keyboard while watching your phone screen, plus one-click **Back, Home, Recents, Volume Up/Down, and Lock Screen**.
- **Screen Mirroring & Real 2nd Display Mode:** Stream your PC at 60 FPS H.264 with adaptive bitrate, or turn your phone/tablet into a real extended Windows monitor using the virtual display driver (`MttVDD`).
- **Live Notes & Fast File Transfer:** Real-time synced color-coded note cards and high-speed SHA-256 verified file transfers.

### How Senkron Compares

| Feature | **Senkron** | Phone Link | KDE Connect | Spacedesk |
| :--- | :---: | :---: | :---: | :---: |
| **Open Source & Cloud-Free** | Yes (AGPLv3) | No | Yes | No |
| **End-to-End Encrypted (AES-256-GCM)** | Yes | Cloud-mediated | LAN TLS | No |
| **Works Off-Wi-Fi (P2P / Mobile Data)** | Yes | Cloud | No | No |
| **USB + Wi-Fi + P2P + Bluetooth** | Yes | Wi-Fi / Cloud | Wi-Fi / BT | Wi-Fi / USB |
| **Auto Screenshot -> Clipboard Sync** | Yes (Two-Way) | Partial | Manual | No |
| **60 FPS Screen Mirroring & 2nd Display** | Yes | Phone Only | No | Yes |
| **Two-Way Remote Control (PC ↔ Phone)** | Yes | Phone Only | PC Only | Touch Only |

---

## Download

Prebuilt binaries (`senkron-desktop.exe` for Windows and `Senkron.apk` for Android) can be downloaded from the **GitHub Releases** page of this repository, or built directly from source below.

---

## How to Use

### 1. First-Time Pairing (Over Wi-Fi)
Launch **Senkron** on both Windows and Android while on the same Wi-Fi network. Devices discover each other automatically. A **2-digit confirmation number** appears on your PC — tap the matching number on your phone to complete **AES-256-GCM** pairing.

### 2. Stay Connected Off Wi-Fi (Remote P2P)
As long as **Remote Access** is enabled on your PC, your paired phone will automatically reconnect over encrypted P2P even on **4G/5G mobile data** or an external Wi-Fi network — supporting live screen streaming, remote control, clipboard, notes, and file transfers.

### 3. Wired (USB) & Bluetooth Fallbacks
- **USB Cable:** Connect via USB (ADB reverse or USB tethering) for ultra-low latency and up to 20 Mbps video streaming — works even with Wi-Fi off.
- **Bluetooth:** Automatically serves as a local fallback when neither Wi-Fi nor internet is available.

---

## Interface & Button Guide

### Windows Desktop (Main Workspace)

<p align="center">
  <img src="docs/screenshots/en/desktop_home.png" alt="Windows Desktop Main Workspace" width="100%" />
</p>

| # | Button / Area | Function |
| :-: | :--- | :--- |
| **1** | **Connection Status** | Displays live link state (`Searching for Devices...`, `Connected`). |
| **2** | **Connect via IP & Language Switcher (`TR / EN`)** | Connects directly via local IP/port, or toggles English / Turkish instantly. |
| **3** | **Connection Channels** | Live readiness pills for `USB`, `Wi-Fi`, `P2P`, and `Bluetooth`. |
| **4** | **Remote Access / Bluetooth Toggles** | One-click toggles for off-Wi-Fi P2P access and Bluetooth RFCOMM fallback. |
| **5** | **> Advanced** | Opens P2P network suitability test, Windows background service (`SenkronService`), and advanced settings. |
| **6** | **Open Notes** | Opens color-coded, pinned, real-time synced notes. |
| **7** | **Paired Devices** | Lists trusted phones/tablets with one-click connect or unpair. |
| **8** | **Open File Transfer** | Two-way file sending, drag-and-drop, and auto-accept controls. |
| **9** | **Open Clipboard** | Shared text, link, and screenshot clipboard history and auto-sync toggle. |
| **10** | **Open Media & Screen** | **Watch Phone (Remote Control)**, **Share PC Screen**, **2nd Display Mode (MttVDD)**, and audio streaming. |

---

### Android Home

<p align="center">
  <img src="docs/screenshots/en/android_home.png" alt="Android Home Screen" width="340" />
</p>

| # | Button / Area | Function |
| :-: | :--- | :--- |
| **1** | **Connection Pill** | Shows active channel and live latency (`USB Wired · 4 ms`, `Home Wi-Fi`, `Remote P2P`, `Bluetooth`). |
| **2** | **IP** | Opens manual IP connection dialog. |
| **3** | **Language Switcher (`EN / TR`)** | Switches the entire app between English and Turkish live without restarting. |
| **4** | **Open Notes** | Opens real-time synced note cards. |
| **5** | **File Transfer → Open** | Opens file picker, auto-accept toggle, and download folder settings. |
| **6** | **Shared Clipboard → Open** | Opens synced text, link, and screenshot clipboard history. |
| **7** | **Media & Screen → Open** | Opens PC screen viewer, remote control, and phone screen sharing. |

---

### Background Clipboard, Auto Screenshots & Remote P2P Permissions

<p align="center">
  <img src="docs/screenshots/en/android_permissions.png" alt="Android Permissions and P2P" width="340" />
</p>

| # | Button / Area | Function |
| :-: | :--- | :--- |
| **1** | **Live Transport Pill** | Displays the active link (`Home Wi-Fi · 4 ms`, `USB Wired`, `Remote P2P`) in real time. |
| **2** | **Screenshot Detection** | Instantly pushes newly captured phone screenshots straight to your PC clipboard. |
| **3** | **Background Auto Clipboard (Overlay)** | Syncs copied text from other apps to your PC in the background. |
| **4** | **Auto Background Clipboard (Accessibility)** | Captures copy events reliably and enables PC → Phone remote touch/navigation control. |
| **5** | **Bluetooth Device Access** | Connects directly to your paired PC via Bluetooth when Wi-Fi is unavailable. |
| **6** | **Test Connection Suitability** | Checks NAT/P2P readiness for off-Wi-Fi remote access and streaming. |

---

### Media, 2nd Display & Two-Way Remote Control

<p align="center">
  <img src="docs/screenshots/en/android_media.png" alt="Android Media and Remote Control" width="340" />
</p>

| # | Button / Area | Function |
| :-: | :--- | :--- |
| **1** | **PC Screen / Share My Screen** | Switches between viewing/controlling your PC and mirroring your phone screen to PC. |
| **2** | **Link Telemetry** | Shows active transport and latency (`USB Wired · 6 ms` or Wi-Fi band & speed). |
| **3** | **Start PC Screen** | Starts or stops live H.264 adaptive screen streaming (over USB, Wi-Fi, or off-Wi-Fi P2P). |
| **4** | **Fullscreen** | Enters landscape fullscreen mode for 2nd display or remote control use. |
| **5** | **Toggle Audio** | Streams live PC audio (IMA-ADPCM low-latency) to your phone. |
| **6** | **Quality Presets (`Auto / Fast / Balanced / Sharp`)** | Adjusts resolution and target bitrate on the fly. |
| **7** | **Dim PC (5%)** | Drops brightness to 5% with one tap for privacy or battery savings. |
| **8** | **Touch Mode & PC Keyboard** | Maps screen touches to **Left Click**, **Right Click** (or long press), **Double Click**, or **Drag**, with a full **PC Keyboard** panel directly underneath. |

---

### File Transfer

<p align="center">
  <img src="docs/screenshots/en/android_files.png" alt="Android File Transfer" width="340" />
</p>

| # | Button / Area | Function |
| :-: | :--- | :--- |
| **1** | **Select & Send Files** | Pick one or more files to send to your PC. |
| **2** | **Auto Accept** | Saves incoming files from your PC automatically without confirmation prompts. |
| **3** | **Choose Folder** | Customizes the destination directory (default: `Downloads/Senkron`). |
| **4** | **Completed** | Lists sent and received transfer history. |

---

### Notes

<p align="center">
  <img src="docs/screenshots/en/android_notes.png" alt="Android Notes" width="340" />
</p>

| # | Button / Area | Function |
| :-: | :--- | :--- |
| **1** | **Search Notes** | Instant search across note titles and bodies. |
| **2** | **Filters (`All Notes / Pinned`)** | Filter between all notes and pinned notes. |
| **3** | **Note Card & Pin** | Tap to edit, or tap the pin icon to keep important notes at the top. |
| **4** | **+ New Note** | Creates a new note and syncs edits live to your PC. |

---

## Build from Source & Troubleshooting

<details>
<summary><b>Windows Desktop (Rust) — Build Steps</b></summary>

Requirements: **Rust** (stable, MSVC) on Windows 10/11 (x64)

```powershell
cd desktop
cargo test
cargo build --release
```

Output binary: `desktop/target/release/senkron-desktop.exe`

</details>

<details>
<summary><b>Android (Kotlin / Jetpack Compose) — Build Steps</b></summary>

Requirements: **JDK 17** and **Android SDK (API 35)**

```bash
cd android
./gradlew compileDebugKotlin lintDebug
./gradlew assembleDebug
```

To sign a release APK, create `android/keystore.properties` (ignored by `.gitignore`) with `storeFile`, `storePassword`, `keyAlias`, `keyPassword` and run `./gradlew assembleRelease`.

</details>

<details>
<summary><b>Virtual 2nd Display Driver (MttVDD)</b></summary>

To use your phone/tablet as a real extended Windows monitor, follow [drivers/vdd/README.md](drivers/vdd/README.md) or run `drivers/vdd/install_vdd.ps1`. The script fetches the official signed [Virtual Display Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver) release from upstream.

</details>

<details>
<summary><b>Troubleshooting / FAQ</b></summary>

- **Devices don't discover each other on Wi-Fi:** Ensure both devices are on the same local subnet (AP isolation disabled) and allow `UDP 45871` & `TCP 45872` in Windows Defender Firewall, or use the **IP** button to connect directly.
- **Off-Wi-Fi P2P doesn't connect:** Run **Test Connection Suitability** on Android or Desktop (`> Advanced`). Strict symmetric NAT / carrier CGNAT on both ends simultaneously may block direct UDP hole-punching.
- **Background clipboard pauses on Xiaomi / Samsung / Huawei:** Enable **Disable Battery Optimization** and **Accessibility** in the Android **Background & Permissions** card.

</details>

---

## Documentation, Security & Licensing

- **Protocol Specification:** [PROTOCOL.md](PROTOCOL.md)
- **Design System:** [DESIGN.md](DESIGN.md)
- **Security Policy:** [SECURITY.md](SECURITY.md)
- **Open-Source License:** [GNU AGPLv3](LICENSE) — free for personal, educational, and AGPLv3-compatible open-source use.
- **Commercial License:** Want to embed or distribute Senkron inside a closed-source or proprietary commercial product without AGPLv3 obligations? Contact **wispeldev@gmail.com** for a commercial license.
