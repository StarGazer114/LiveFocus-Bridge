# LiveFocus Bridge Protocol (LF1)

## Overview

LiveFocus Bridge converts Android 16 native Live Updates (`Notification.ProgressStyle` / promoted ongoing notifications) and ColorOS Fluid Cloud live notifications into **native Xiaomi Focus Notifications (Focus V1)** on **Xiaomi Band 10 Pro (`3.101.043`)**, while **100% coexisting with Mi Fitness (小米运动健康)**.

### Coexistence Transport Mechanism

- **Phone Side (`com.livefocus.bridge`)**:
  - Listens to system notifications via `NotificationListenerService`.
  - Detects Android 16 Live Updates, ColorOS Fluid Cloud notifications, or user-selected live-progress apps.
  - Encodes the live update state into a compact `LF1` payload and posts a **silent, non-ongoing transient bridge notification** under package `com.livefocus.bridge`.
  - Mi Fitness forwards that bridge notification to the band over its existing encrypted BLE/SPP MiWear session (zero extra Bluetooth connections, zero pairing conflict).
  - After a short configurable delay (default `2500 ms`), the phone app cancels the transient bridge notification so the phone's notification shade stays clean. Because the band creates the Focus notification under a separate `(src_pkg, live_uid)` identity, cancelling the transient bridge notification does **not** remove the band's Focus notification.

- **Band Side (Canopus module `livefocus_bridge`, target `xiaomi-band-10-pro-3.101.043`)**:
  - Locates the runtime MiWear Protobuf subscriber entry for `(WearPacket.type = 7 [NOTIFICATION], id = 0 [ADD_NOTIFY])` in RAM list `0x20140ae0` and installs a `CANOPUS_HOOK_POINTER` hook on its callback slot (`parsing_protobuf`).
  - All normal notifications pass straight through untouched.
  - When an incoming `NotifyData` carries `title` starting with `"LF1|"` (whether sent as a single `which_payload = 1` or inside a `which_payload = 3` batch list), the module intercepts and consumes the raw bridge notification, decodes the `LF1` command, and synthesizes a native `WearPacket`:
    - **Create / Update (`U`)**: Synthesizes `type = 7, id = 0, which_payload = 1` (`NotifyData` with `has_focus = 1`, `focus_v1.style = 3` or `4`, `updatable = 1`, monotonic `sequence`) and invokes `orig_parsing_protobuf`. The band firmware natively renders the **watchface systray focus capsule**, **notification center Focus card**, **progress bar**, and **live in-place updates**.
    - **Remove (`D`)**: Synthesizes `type = 7, id = 1, which_payload = 2` (`REMOVE_NOTIFY` with `(uid, src_pkg, key = NULL)`) and invokes `orig_parsing_protobuf`. The band firmware natively removes the Focus notification and pops the watchface focus capsule.

---

## Wire Format (`LF1`)

Carried inside the standard Android notification fields forwarded by Mi Fitness:

### 1. Header (`notification.title`, ASCII, ≤ 120 bytes)

#### Create / Update
```text
LF1|U|<uid_hex>|<seq>|<style>|<prog>|<color_hex>|<src_pkg>
```

| Field | Format | Description |
| :--- | :--- | :--- |
| Magic | `LF1` | Fixed protocol magic prefix |
| Op | `U` | Create or update a Focus V1 notification |
| `uid_hex` | 1–8 hex chars (`u32`) | Deterministic 32-bit ID derived from Android `StatusBarNotification.key` |
| `seq` | decimal `u32` (≥ 1) | Monotonically increasing update sequence (firmware rejects older sequences) |
| `style` | `3` or `4` | Focus V1 style: `3` = Ride/Navigation (car track + capsule), `4` = Delivery/General (smooth bar + capsule) |
| `prog` | `-1` or `0..100` | `-1` disables progress bar; `0..100` sets native Focus V1 progress |
| `color_hex` | `0` or 6 hex chars (`RRGGBB`) | `0` = default orange gradient; `1677ff` / `0d84ff` = blue gradient |
| `src_pkg` | ASCII package name (≤ 63 bytes) | Original source app package name (used for band icon lookup `/data/app/notifications/icon/<pkg>.bin`, fallback `com.livefocus.bridge`) |

#### Remove / Dismiss
```text
LF1|D|<uid_hex>|<src_pkg>
```

### 2. Body (`notification.text`, UTF-8, ≤ 380 bytes)

For Op `U`, up to 3 lines separated by `\n` (`0x0A`):

```text
<focus_title>\n<focus_content>\n<focus_desc>
```

- **Line 1 (`focus_title`)**: Short status text (displayed on the **watchface top focus capsule** and top of the Focus card, e.g. `预计5分钟送达` or `距您300米`).
- **Line 2 (`focus_content`)**: Main body text (displayed in the Focus card & detail page, e.g. `美团外卖 · 麦当劳`).
- **Line 3 (`focus_desc`)**: Secondary description line (optional; band module guarantees a non-NULL `""` C string to satisfy firmware renderer invariants).

For Op `D`, body may contain a short human-readable marker (e.g. `dismiss`) ignored by the band module.

---

## Verified Firmware Invariants (`xiaomi-band-10-pro-3.101.043`)

- `vela_ap.bin` SHA-256: `519307675665e4866d722a8119a98589c397b614ac3294cb87bfc86de45756ec`
- RAM PB subscriber list head: `0x20140ae0`
- `NotifyData` size: `0x140` (320 bytes); `WearPacket` stack size: `0x150` (336 bytes)
- `NotifyData.date` (`+0x14`) MUST contain `'T'` (`YYYYMMDDTHHMMSS`), otherwise firmware `0x0c521fa4` calls `strchr(date, 'T') + 1` and dereferences NULL.
- `FocusV1.title->chars`, `FocusV1.content->chars`, and `FocusV1.desc->chars` MUST all be non-NULL C strings (at minimum `""`), because `draw_focusv1_message_page` (`0x0c52c90e`) unconditionally dereferences `desc->chars[0]`.
- Watchface systray focus capsule (`update_focus_resident` at `0x0c522698`) only activates for Focus V1 `style == 3` or `style == 4`.
