# Reproducible Build & Audit Guide (AstroBox Community Source)

This document provides exact, reproducible build instructions and security/architecture notes for AstroBox Community Source reviewers auditing **`livefocus_bridge`**.

---

## 1. Verified Device & Firmware

| Field | Value |
| --- | --- |
| Module ID | `livefocus_bridge` |
| Version / `version_code` | `0.1.1` / `2` |
| Module Kind / ABI | `target` / Canopus ABI `2` (`removable`) |
| Verified Device | Xiaomi Smart Band 10 Pro (Mainland China, `xmb10p`) |
| Verified Firmware | `3.101.043` (`xiaomi-band-10-pro-3.101.043`) |
| Companion Android App | `com.livefocus.bridge` (`v0.1.1`, Android 12–16 / ColorOS tested) |

> Only `xiaomi-band-10-pro-3.101.043` is declared in [`livefocus_bridge/Canopus.toml`](livefocus_bridge/Canopus.toml) and verified on real hardware.

---

## 2. Exact Toolchain & SDK Revisions

| Component | Version / Revision |
| --- | --- |
| Canopus SDK Repo | `https://github.com/AstralSightStudios/Canopus.git` |
| Canopus SDK Commit (`rev`) | `cc4eb43b01703b385cd4be1e2dfe7f34fb1d57f2` |
| `canopus-cli` | `0.2.1` built from `cli/canopus` at the same commit above (supports `CANOPUS_STRINGS_RS` i18n generation) |
| Rust Toolchain | `rustc 1.100.0` (or any Rust ≥ 1.82 with `thumbv8m.main-none-eabi` target) |
| Linker / LLVM | `llvm` / `lld` (standard `canopus doctor` requirements) |

### Install Prerequisites

```bash
# 1. Add Cortex-M33 Rust target
rustup target add thumbv8m.main-none-eabi

# 2. Clone Canopus SDK at the pinned revision and install matching canopus-cli
git clone https://github.com/AstralSightStudios/Canopus.git /tmp/Canopus
git -C /tmp/Canopus checkout cc4eb43b01703b385cd4be1e2dfe7f34fb1d57f2
cargo install --path /tmp/Canopus/cli/canopus --locked --force

# 3. Point CANOPUS_ROOT to the SDK checkout and verify environment
export CANOPUS_ROOT=/tmp/Canopus
canopus doctor
```

---

## 3. Reproducible Build & Verification Commands

Run inside `livefocus_bridge/`:

```bash
cd livefocus_bridge

# Optional: run host unit tests (protocol parser + dual-subscriber disambiguation + mock hook)
cargo test

# Build, verify ELF, and package .canopus
canopus package --build --output dist/livefocus_bridge-0.1.1.canopus

# Verify package manifest, CMI2 receipt, and SHA-256 hashes
canopus package verify dist/livefocus_bridge-0.1.1.canopus
```

> **Note during Cargo dependency resolution**: When Cargo fetches `AstralSightStudios/Canopus.git` at `cc4eb43b`, it may print two non-fatal scan warnings about `templates/rust/Cargo.toml` containing `name = "{{id}}"`. Cargo ignores those template files and compiles `canopus-abi` and `canopus-runtime` cleanly with exit code `0`.

Expected verification output:
- `summary: PASS (15 sections, ~7528 resident bytes, 0 undefined, ...)`
- `package OK: livefocus_bridge v0.1.1 (1 artifact(s))`

---

## 4. Security & Privacy Audit Notes

### Band Module (`livefocus_bridge/`)
- **No Flash patching / No hardcoded Flash calls**: The module never patches firmware Flash and contains zero hardcoded Flash function pointers.
- **Single RAM pointer hook (`CANOPUS_HOOK_POINTER`)**:
  - Walks the firmware MiWear Protobuf subscriber linked list at SRAM `0x20140ae0`.
  - Disambiguates the notification handler (`parsing_protobuf`, `0x0c5245b1`) from the phone call handler (`call_notify_cb`, `0x0c5330c9`) by matching the sole callback registered on notification-only topic IDs `(type=7, id=6/15/9)`.
  - Swaps only that subscriber's RAM callback pointer via Canopus `Hook::install(..., HookType::Pointer)` and restores it cleanly on `deactivate()` / `canopus_mod_stop()`.
- **Strict filtering**: Non-`LF1|` notifications pass straight through to the original `parsing_protobuf` unmodified. Only notifications whose title starts with `LF1|` are parsed and converted into stack-allocated native Focus V1 (`has_focus = 1`) or `REMOVE_NOTIFY` packets.
- **No network / No filesystem writes** beyond a single Canopus KV boolean (`enabled`).

### Android Companion App (`android-app/`)
- **Zero network permissions**: `AndroidManifest.xml` does **not** declare `android.permission.INTERNET`.
- All notification reading (`NotificationListenerService`) and transient silent notification posting (`POST_NOTIFICATIONS`) happen 100% locally on the phone so Mi Fitness can forward `LF1|` packets over its existing BLE connection.
- Build command (requires Android SDK 36 & JDK 17/21):
  ```bash
  cd android-app
  ./gradlew assembleRelease # or gradle assembleRelease --no-daemon
  ```
