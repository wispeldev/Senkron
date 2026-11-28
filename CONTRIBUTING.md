# Contributing to Senkron

Thank you for your interest in contributing to **Senkron**!

## Development Setup

### Windows Desktop (`desktop/`)
- **Requirements:** Rust (stable, MSVC toolchain) on Windows 10/11 x64.
- Run checks before opening a PR:
  ```powershell
  cd desktop
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```

### Android (`android/`)
- **Requirements:** JDK 17 and Android SDK (API 35).
- Run checks before opening a PR:
  ```bash
  cd android
  ./gradlew compileDebugKotlin lintDebug
  ```

## Guidelines
- Keep **PROTOCOL.md** in sync whenever adding or modifying wire messages across `desktop/src/protocol.rs` and `android/.../Protocol.kt`.
- Localize all new user-visible strings in both **Turkish** and **English** (`i18n::tr(...)` on Desktop, `s(...)` / `sNow(...)` on Android).
- Never commit personal credentials, keystores (`*.jks`, `keystore.properties`), `android/local.properties`, or third-party proprietary binaries.
- For security vulnerabilities, please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.
- **Licensing:** Senkron is dual-licensed under **GNU AGPLv3** and a **Commercial License**. By submitting a pull request, you agree that your contributions may be distributed under both licenses.
