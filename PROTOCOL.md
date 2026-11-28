# Senkron Protocol v1 (`senkron-v1` · v1.9)

Lightweight, low-latency LAN Wi-Fi synchronization protocol for **Senkron** (Windows Desktop & Android Mobile) with Google-style 3-number LAN pairing, persistent device trust, live note cards, shared bidirectional clipboard (text, URL, and PNG/JPEG images/screenshots), high-speed binary WebSocket file transfer (`Dosya Transferi`), and bidirectional live screen mirroring + remote input (`Medya & Ekran`).

---

## 1. Transport & Ports

| Layer | Port | Binding / Target | Socket Options |
|---|---|---|---|
| **UDP Discovery** | `45871` | Bind `0.0.0.0:45871`; broadcast to `255.255.255.255:45871` and active IPv4 subnet broadcast addresses | `SO_REUSEADDR = true`, `SO_BROADCAST = true` |
| **TCP WebSocket** | `45872` | Listen `0.0.0.0:45872`, HTTP upgrade path `/ws` | `TCP_NODELAY = true` (set on both listener/accepted stream and outbound client stream) |

- Protocol identifier remains `"senkron-v1"` (backward-compatible v1.9 extension).
- All timestamps (`ts`, `updated_at`, `created_at`, `expires_at`, `paired_at`) are **Unix epoch milliseconds** (`i64` / 64-bit signed integer).
- All JSON control and sync messages are **UTF-8 JSON text frames** (or encrypted inside `SKEN` `inner_type = 1` when E2EE is active).
- WebSocket **Binary frames** are demultiplexed by magic prefix: `SKEN` (`>= 33B`, Section 11) decrypts first and dispatches by `inner_type`; `SKSC` (`>= 18B`, Section 10.2) is screen video; `SKAU` (`>= 16B`, Section 10.5) is live audio; all other binary frames are file transfer chunks (Section 9, NO base64).
- Unknown JSON fields MUST be ignored by receivers for forward compatibility.
- Valid `platform` values: `"windows"` | `"android"`.
- Valid `color` values: `"default"` | `"sand"` | `"sage"` | `"slate"` | `"amber"` | `"rose"`. Unknown colors fall back to `"default"`.

---

## 2. UDP Discovery (`45871`)

Every **1500 ms**, each active node broadcasts a UTF-8 JSON datagram to `255.255.255.255:45871` and each non-loopback IPv4 interface's broadcast address:

```json
{
  "proto": "senkron-v1",
  "device_id": "550e8400-e29b-41d4-a716-446655440000",
  "device_name": "Desktop-PC",
  "platform": "windows",
  "ws_port": 45872,
  "note_count": 12,
  "ts": 1732630000000
}
```

### Discovery Rules
- `proto`: MUST equal `"senkron-v1"`. Packets with any other value are ignored.
- `device_id`: Persistent UUID v4 identifying the device. Packets whose `device_id` matches the local device are ignored.
- `ws_port`: TCP WebSocket port on which this device accepts `/ws` connections (`45872` on Desktop; `0` if client-only).
- `note_count`: Number of non-deleted notes currently held by the sender.
- Peer liveness: A discovered peer is considered stale/offline if no UDP beacon is received for > 8000 ms (unless actively connected via WebSocket).
- Source IP of the UDP packet is recorded as the peer's reachable LAN IP address for `ws://<peer_ip>:<ws_port>/ws`.

---

## 3. Data Model: `NoteCard`

```json
{
  "id": "uuid-v4",
  "title": "string",
  "body": "string",
  "color": "default",
  "pinned": false,
  "updated_at": 1732630001234,
  "lamport": 1,
  "updated_by": "550e8400-e29b-41d4-a716-446655440000",
  "deleted": false
}
```

| Field | Type | Description |
|---|---|---|
| `id` | string | UUID v4 identifying the note card |
| `title` | string | Note title (plain text, may be empty) |
| `body` | string | Note body (plain text, may be empty) |
| `color` | string | One of `default`, `sand`, `sage`, `slate`, `amber`, `rose` |
| `pinned` | boolean | Whether the note appears in the pinned section |
| `updated_at` | int64 | Wall-clock Unix epoch milliseconds at last mutation |
| `lamport` | int64 (u64 >= 1) | Monotonic Lamport logical clock value at last mutation |
| `updated_by` | string | `device_id` of the device that produced this version |
| `deleted` | boolean | Tombstone flag (`true` = deleted; retained in sync state to prevent resurrection) |

---

## 4. Trust Gating & Pairing Flow (v1.1)

### 4.1 Gating Rule
- A WebSocket session starts in an **untrusted** state (`trusted = false`).
- **While `trusted == false`**, peers MUST NOT process or transmit `sync_request`, `sync_state`, `note_upsert`, `note_delete`, `clipboard_*`, `file_*`, `screen_*`, `link_ping`/`link_pong`, `remote_input`, or WebSocket `Binary` data frames. Only `hello`, `pair_*`, and `ping`/`pong` are permitted.
- Inbound WebSocket servers (`is_inbound == true`) MUST ignore client-sent `pair_status` (`"trusted"`) and `pair_result` (`"approved"`) — only the server's token verification or pairing challenge response may promote an inbound session to `trusted = true`.
- Note synchronization, shared clipboard (`Ortak Pano`), and file transfer (`Dosya Transferi`) open **only after** either:
  1. Valid `(device_id, pair_token)` matches `paired_devices.json` (`pair_status: "trusted"`), OR
  2. The 3-number pairing challenge succeeds (`pair_result: "approved"`).

### 4.2 `hello` (Updated v1.8)
Both peers immediately send `hello` upon WebSocket or `SKP2` P2P open:
```json
{
  "type": "hello",
  "device_id": "550e8400-e29b-41d4-a716-446655440000",
  "device_name": "Pixel 8",
  "platform": "android",
  "proto": "senkron-v1",
  "pair_token": null,
  "wifi_band": "5ghz",
  "link_speed_mbps": 866,
  "wifi_standard": "wifi6",
  "rtt_ms": 6,
  "e2ee": "aes-256-gcm-v1",
  "e2ee_nonce": "a1b2c3d4e5f60718293a4b5c6d7e8f90",
  "transport": "lan"
}
```
- `pair_token`: Optional string (`null` or omitted when unpaired; 64-char hex string when previously paired with this Desktop host).
- `wifi_band`: Optional/nullable `"2.4ghz"` | `"5ghz"` | `"6ghz"` | `"unknown"`.
- `link_speed_mbps`: Optional/nullable unsigned integer (`u32`, reported Wi-Fi PHY/link speed in Mbps).
- `wifi_standard`: Optional/nullable string (e.g. `"wifi4"`, `"wifi5"`, `"wifi6"`, `"wifi6e"`, `"wifi7"`, `"ethernet"`, `"unknown"`).
- `rtt_ms`: Optional/nullable unsigned integer (`u32`, initial or recent measured RTT in ms).
- `e2ee`: Optional string `"aes-256-gcm-v1"` advertising `SKEN` AEAD support (Section 11).
- `e2ee_nonce`: Optional 32-char lowercase hex string encoding 16 cryptographically random bytes for per-session key derivation.
- `transport`: Optional `"lan"` | `"p2p"` identifying the underlying transport path (`lan` = WebSocket on local Wi-Fi/Ethernet, `p2p` = serverless UDP `SKP2`).
- If `proto != "senkron-v1"` or `device_id == self.device_id`, close the connection.
- If another active WebSocket connection already exists for the same `device_id`, replace/close the older session cleanly.

### 4.3 Trusted Fast Path (`pair_status`)
When Desktop receives `hello` with a `(device_id, pair_token)` pair matching its persistent `paired_devices.json`:
1. Desktop marks the session `trusted = true` and updates `last_seen_at` / `last_ip` for that device.
2. Desktop immediately sends:
```json
{
  "type": "pair_status",
  "status": "trusted",
  "device_id": "<desktop-device-id>",
  "device_name": "<desktop-device-name>"
}
```
3. Desktop immediately sends `sync_request` and accepts `sync_request` / `note_upsert` / `note_delete` from the peer without prompting.
4. When Android receives `pair_status` with `"status": "trusted"`, it immediately sends `sync_request` and enters normal live sync.

### 4.4 Untrusted Pairing Challenge (`pair_challenge`, `pair_response`, `pair_result`)

When Desktop receives `hello` without a valid matching `pair_token`:
1. Desktop creates a pairing challenge:
   - `challenge_id`: UUID v4
   - `options`: **3 distinct random 2-digit numbers** in `10..=99` (e.g. `[27, 64, 83]`)
   - `correct_number`: 1 number randomly chosen from `options` (**NEVER sent over WebSocket!**)
   - `ttl_ms`: `180000` (3 minutes)
   - `expires_at`: `now_epoch_ms() + 180000`
2. Desktop displays `correct_number`, incoming `device_name`/`platform`, live `03:00` countdown, and an `"İptal Et"` button in its UI modal.
3. Desktop sends `pair_challenge` to the connecting peer:
```json
{
  "type": "pair_challenge",
  "challenge_id": "uuid-v4",
  "device_id": "<desktop-device-id>",
  "device_name": "<desktop-device-name>",
  "platform": "windows",
  "options": [27, 64, 83],
  "expires_at": 1732630180000,
  "ttl_ms": 180000
}
```
4. Peer shows the 3 `options` buttons, live `03:00` countdown, and `"İptal Et"` button, and sends `pair_response`:
   - User selects a number:
     ```json
     {
       "type": "pair_response",
       "challenge_id": "uuid-v4",
       "action": "select",
       "number": 64
     }
     ```
   - User cancels:
     ```json
     {
       "type": "pair_response",
       "challenge_id": "uuid-v4",
       "action": "cancel"
     }
     ```
5. Desktop evaluates the response (and enforces the 180-second server-side expiry timer):
   - **Approved** (`action == "select"`, `number == correct_number`, `now_ms <= expires_at`):
     - Generate a cryptographically random 32-byte (64 lowercase hex chars) `pair_token`.
     - Atomically persist `{ device_id, device_name, platform, pair_token, last_ip, paired_at }` in `paired_devices.json`.
     - Mark session `trusted = true`.
     - Send:
       ```json
       {
         "type": "pair_result",
         "challenge_id": "uuid-v4",
         "status": "approved",
         "pair_token": "<64-hex>",
         "device_id": "<desktop-device-id>",
         "device_name": "<desktop-device-name>"
       }
       ```
     - Immediately send `sync_request` and enable note synchronization.
   - **Rejected** (`action == "select"` with wrong `number`):
     - Keep session untrusted and send:
       ```json
       {
         "type": "pair_result",
         "challenge_id": "uuid-v4",
         "status": "rejected",
         "reason": "Yanlış sayı seçildi"
       }
       ```
   - **Cancelled** (`action == "cancel"` from peer OR Desktop user clicks `"İptal Et"`):
     - Keep session untrusted and send:
       ```json
       {
         "type": "pair_result",
         "challenge_id": "uuid-v4",
         "status": "cancelled",
         "reason": "Eşleşme iptal edildi"
       }
       ```
   - **Expired** (`now_ms > expires_at` or 180s timer fires before valid approval):
     - Keep session untrusted and send:
       ```json
       {
         "type": "pair_result",
         "challenge_id": "uuid-v4",
         "status": "expired",
         "reason": "3 dakikalık onay süresi doldu"
       }
       ```

### 4.5 Unpairing
- If the user removes a paired device on Desktop (`Eşleşmeyi Kaldır`), Desktop removes it from `paired_devices.json` and closes any active session for that `device_id`. Future connections from that device will require a fresh 3-number pairing challenge.
- If the user removes a paired desktop on Android, Android deletes its stored `pair_token` and disconnects.

---

## 5. Sync WebSocket Frames (`/ws`, Trusted Sessions Only)

Once a session is `trusted == true`:

### 5.1 `sync_request`
```json
{
  "type": "sync_request",
  "known": {
    "note-uuid-1": { "lamport": 1, "updated_at": 1732630001234 },
    "note-uuid-2": { "lamport": 4, "updated_at": 1732630005678 }
  }
}
```
- `known` maps every note `id` in the sender's local store (including `deleted: true` tombstones) to its current `{ "lamport": <i64>, "updated_at": <i64> }`.
- When receiving `sync_request`, inspect every local note `L`:
  - If `L.id` is absent from `known`, include `L` in `sync_state`.
  - If `L.id` is present as `K`, include `L` in `sync_state` if `(L.lamport, L.updated_at) > (K.lamport, K.updated_at)`.
- Reply with `sync_state`.

### 5.2 `sync_state`
```json
{
  "type": "sync_state",
  "notes": [
    {
      "id": "uuid-v4",
      "title": "Alışveriş Listesi",
      "body": "Kahve, süt, ekmek",
      "color": "sand",
      "pinned": false,
      "updated_at": 1732630001234,
      "lamport": 1,
      "updated_by": "device-uuid",
      "deleted": false
    }
  ]
}
```
- Receiver runs deterministic LWW merge for each item in `notes`, updates `clock = max(clock, note.lamport)`, persists if changed, updates UI immediately, and relays winning items to other **trusted** connected peers (excluding sender).

### 5.3 `note_upsert`
```json
{
  "type": "note_upsert",
  "note": {
    "id": "uuid-v4",
    "title": "Toplantı Notları",
    "body": "Saat 14:00 tasarım sunumu",
    "color": "sage",
    "pinned": true,
    "updated_at": 1732630002500,
    "lamport": 2,
    "updated_by": "device-uuid",
    "deleted": false
  }
}
```

### 5.4 `note_delete`
```json
{
  "type": "note_delete",
  "id": "uuid-v4",
  "lamport": 3,
  "updated_at": 1732630003900,
  "updated_by": "device-uuid"
}
```

### 5.5 `ping` and `pong`
```json
{ "type": "ping", "ts": 1732630001234 }
```
```json
{ "type": "pong", "ts": 1732630001234 }
```
- Allowed in both trusted and untrusted states.
- Receiver of `ping` MUST immediately send `pong` echoing the exact `ts`.
- Sender computes `rtt_ms = max(0, now_ms - pong.ts)`.

---

## 6. Deterministic LWW Conflict Resolution & Lamport Clock

- **On every local mutation** (create, edit, pin, color change, delete):
  `clock = max(clock, max_stored_lamport) + 1`
- **On receiving any remote note/tombstone**:
  `clock = max(clock, remote.lamport)`
- **Incoming wins iff**:
  `(incoming.lamport, incoming.updated_at, incoming.updated_by) > (local.lamport, local.updated_at, local.updated_by)`

---

## 7. Persistence Guarantees

- `notes.json`, `device.json`, `paired_devices.json`, `clipboard.json`, `transfers.json`, and `settings.json` MUST be written atomically (write temp file in the same directory, flush/`sync_all`, atomic rename/replace).

---

## 8. Ortak Pano — Shared Clipboard (`v1.3`, Trusted Sessions Only)

All `clipboard_*` frames MUST be ignored while `trusted == false`.

### 8.1 Data Model: `ClipboardItem`

```json
{
  "id": "uuid-v4",
  "content": "string",
  "kind": "text",
  "created_at": 1732630001234,
  "source_device_id": "550e8400-e29b-41d4-a716-446655440000",
  "source_device_name": "Pixel 8",
  "pinned": false,
  "mime_type": null,
  "image_width": null,
  "image_height": null,
  "image_base64": null
}
```

Image example (`kind: "image"`):
```json
{
  "id": "uuid-v4",
  "content": "Ekran görüntüsü (1280x720)",
  "kind": "image",
  "created_at": 1732630001234,
  "source_device_id": "550e8400-e29b-41d4-a716-446655440000",
  "source_device_name": "Desktop-PC",
  "pinned": false,
  "mime_type": "image/png",
  "image_width": 1280,
  "image_height": 720,
  "image_base64": "<png-base64>"
}
```

| Field | Type | Description |
|---|---|---|
| `id` | string | UUID v4 identifying the clipboard entry |
| `content` | string | UTF-8 text, URL string, or human-readable image summary (e.g. `"Görsel (1280x720)"`) |
| `kind` | string | `"text"` \| `"url"` \| `"image"` |
| `created_at` | int64 | Unix epoch milliseconds when captured/created |
| `source_device_id` | string | `device_id` of the originating device |
| `source_device_name` | string | Human-readable name of the originating device |
| `pinned` | boolean | Whether the item is pinned (preserved across 30-item pruning) |
| `mime_type` | string? | Optional/nullable MIME type for images (`"image/png"` \| `"image/jpeg"`). Omitted or `null` for `text`/`url`. |
| `image_width` | int? | Optional/nullable image pixel width. Omitted or `null` for `text`/`url`. |
| `image_height` | int? | Optional/nullable image pixel height. Omitted or `null` for `text`/`url`. |
| `image_base64` | string? | Optional/nullable base64-encoded PNG/JPEG payload (`<= 4 MiB` / `4194304` raw image bytes). Omitted or `null` for `text`/`url`. |

### 8.2 Clipboard Frames

- **`clipboard_push`** (broadcast on local capture/send or pin toggle; also relayed to other trusted peers excluding sender):
  ```json
  {
    "type": "clipboard_push",
    "item": {
      "id": "uuid-v4",
      "content": "https://senkron.local",
      "kind": "url",
      "created_at": 1732630001234,
      "source_device_id": "550e8400-e29b-41d4-a716-446655440000",
      "source_device_name": "Desktop-PC",
      "pinned": false
    }
  }
  ```
- **`clipboard_sync_request`** (sent once session becomes `trusted == true`):
  ```json
  {
    "type": "clipboard_sync_request",
    "known_ids": ["uuid-1", "uuid-2"]
  }
  ```
- **`clipboard_history`** (response to `clipboard_sync_request` containing items whose `id` is not in `known_ids`, or updated pin states):
  ```json
  {
    "type": "clipboard_history",
    "items": [ ]
  }
  ```
- **`clipboard_delete`** (removes an item by `id` from local `clipboard.json` and relays to other trusted peers):
  ```json
  {
    "type": "clipboard_delete",
    "id": "uuid-v4"
  }
  ```

### 8.3 Persistence, Pruning & Loop Prevention
- Persist at most the **last 30 items** atomically in `clipboard.json`.
- For `kind == "image"`, peers SHOULD store decoded image bytes on disk under `clipboard_images/<id>.png` (or `.jpg`) and omit `image_base64` from `clipboard.json` to keep metadata lean, re-hydrating `image_base64` from disk when answering `clipboard_sync_request`.
- When pruning beyond 30 items, **preserve `pinned == true` items** first and evict oldest unpinned items (`created_at` ascending), deleting any orphaned `clipboard_images/<id>.*` files.
- **Loop prevention:** When applying an incoming remote `clipboard_push` (`text`, `url`, or `image`) to the local OS clipboard (if `auto_clipboard_sync` is enabled, default `true`), the local OS clipboard listener MUST record the applied content hash (`last_remote_hash` / content string or RGBA SHA-256) so it does NOT re-broadcast the same content back as a local capture.

---

## 9. Yüksek Hızlı Dosya Transferi — Binary WebSocket Streaming (`v1.2`, Trusted Sessions Only)

All `file_*` control frames and WebSocket `Binary` frames MUST be ignored while `trusted == false`. **NO base64 encoding** is used for file payloads.

### 9.1 JSON Control Frames (UTF-8 Text Frames)

- **`file_offer`** (sender -> receiver):
  ```json
  {
    "type": "file_offer",
    "transfer_id": "uuid-v4",
    "file_name": "Sunum.pdf",
    "file_size": 123456,
    "mime_type": "application/pdf",
    "sha256": "<64-hex>",
    "sender_device_id": "550e8400-e29b-41d4-a716-446655440000",
    "sender_device_name": "Desktop-PC",
    "created_at": 1732630001234
  }
  ```
- **`file_accept`** (receiver -> sender):
  ```json
  { "type": "file_accept", "transfer_id": "uuid-v4" }
  ```
- **`file_reject`** (receiver -> sender):
  ```json
  { "type": "file_reject", "transfer_id": "uuid-v4", "reason": "Kullanıcı reddetti" }
  ```
- **`file_complete`** (sender -> receiver, sent after all binary chunks totaling `file_size` bytes have been transmitted):
  ```json
  { "type": "file_complete", "transfer_id": "uuid-v4" }
  ```
- **`file_ack`** (receiver -> sender):
  ```json
  {
    "type": "file_ack",
    "transfer_id": "uuid-v4",
    "status": "verified",
    "saved_path": "C:\\Users\\<Kullanıcı>\\Downloads\\Senkron\\Sunum.pdf",
    "reason": null
  }
  ```
  - `status`: `"verified"` | `"checksum_mismatch"` | `"error"`. (`saved_path` and `reason` are optional/nullable.)
- **`file_cancel`** (either peer -> other peer):
  ```json
  { "type": "file_cancel", "transfer_id": "uuid-v4" }
  ```

### 9.2 Binary Data Frames (WebSocket `Binary` Frame)

Each file chunk is transmitted as a single WebSocket `Binary` frame with a fixed **24-byte big-endian header** followed immediately by raw payload bytes:

```text
+-----------------------------------+------------------------+------------------------------+
| transfer_id UUID (16 bytes, BE)   | offset u64 (8 bytes, BE) | raw payload (<= 262144 bytes)|
+-----------------------------------+------------------------+------------------------------+
0                                   16                       24                             24+N
```

- `transfer_id`: 16-byte big-endian UUID bytes (`uuid::Uuid::as_bytes()`).
- `offset`: 8-byte unsigned 64-bit big-endian byte offset (`u64::to_be_bytes()`).
- `raw payload`: Up to **256 KiB (`262144` bytes)** of raw file data (zero-length files send 0 binary frames followed immediately by `file_complete`).

### 9.3 Receiver Verification & Storage Flow

1. On `file_offer`, receiver sanitizes `file_name` (strips directory traversal / path separators). Because the session is already `trusted == true` (verified via 3-number pairing), **receiver auto-accepts by default (`auto_accept_files = true`)** and sends `file_accept` immediately without prompting for approval (users can still disable auto-accept in settings to require manual `"Kabul Et"` / `"Reddet"`).
2. When accepted, receiver opens `<downloads_senkron>/<transfer_id>.part` and initializes a streaming `SHA-256` hasher.
3. For each incoming `Binary` frame matching an accepted `transfer_id`:
   - Validate header length (`>= 24` bytes) and `offset == bytes_received` (sequential stream).
   - Write payload bytes to the `.part` file and update the streaming `SHA-256` hasher.
4. On `file_complete`:
   - Flush and sync `.part` file, finalize `SHA-256` digest as 64 lowercase hex chars.
   - If `bytes_received == file_size` and `computed_sha256 == offered_sha256` (case-insensitive):
     - Atomically move/rename `.part` to final destination inside `%USERPROFILE%\Downloads\Senkron\` (Windows) or `Downloads/Senkron` (Android), deduplicating filename if needed (`name (1).ext`).
     - Reply `file_ack` with `"status": "verified"` and `"saved_path"`.
   - Otherwise:
     - Delete `.part` file.
     - Reply `file_ack` with `"status": "checksum_mismatch"` (or `"error"`).
5. On `file_cancel` or `file_reject` or connection drop mid-transfer, delete any partial `.part` file cleanly.
6. Persist transfer history atomically in `transfers.json`.

---

## 10. Medya & Ekran — Bidirectional Live Screen Mirroring, Second Display & Remote Input (`v1.7`, Trusted Sessions Only)

All `screen_*`, `remote_input` JSON frames and `SKSC` Binary frames MUST be ignored while `trusted == false`.

### 10.1 Binary Frame Demultiplexing (`SKEN`, `SKSC`, `SKAU`, File Transfer)

Because encrypted envelopes, screen video, audio, and file chunks share binary transport frames, every receiver MUST inspect the 4-byte magic prefix in order:

- If `bytes.len() >= 33 && &bytes[0..4] == b"SKEN"` (`[0x53, 0x4B, 0x45, 0x4E]`): decrypt AES-256-GCM envelope (Section 11) and dispatch the plaintext by `inner_type` (`1` = JSON, `2` = File Chunk, `3` = `SKSC`, `4` = `SKAU`).
- Else if `bytes.len() >= 18 && &bytes[0..4] == b"SKSC"` (`[0x53, 0x4B, 0x53, 0x43]`): parse as a **Screen Frame** (Section 10.2).
- Else if `bytes.len() >= 16 && &bytes[0..4] == b"SKAU"` (`[0x53, 0x4B, 0x41, 0x55]`): parse as an **Audio Frame** (Section 10.5).
- Otherwise: parse as a **File Chunk Frame** (24-byte `transfer_id` UUID + `offset` + payload, Section 9.2).

### 10.2 Binary Screen Frame Format (`SKSC`, 18-Byte Header + Codec Payload)

```text
+---------------+----------+-----------+-------------+--------------+---------------------+------------------+
| Magic "SKSC"  | Codec u8 | Source u8 | Width u16BE | Height u16BE | Timestamp u64BE     | Encoded Payload  |
+---------------+----------+-----------+-------------+--------------+---------------------+------------------+
0               4          5           6             8              10                    18                 18+N
```

| Offset | Size | Field | Values / Notes |
|---|---|---|---|
| `0..4` | 4 B | `magic` | Fixed ASCII `b"SKSC"` (`0x53 0x4B 0x53 0x43`) |
| `4` | 1 B | `codec` | `1` = JPEG (`image/jpeg`), `2` = H.264 Annex-B (`video/avc`) |
| `5` | 1 B | `source` | `1` = `windows` (Desktop), `2` = `android` (Phone) |
| `6..8` | 2 B | `width` | Unsigned 16-bit big-endian frame width in pixels (even `width & !1` required for H.264) |
| `8..10` | 2 B | `height` | Unsigned 16-bit big-endian frame height in pixels (even `height & !1` required for H.264) |
| `10..18` | 8 B | `timestamp_ms` | Unsigned 64-bit big-endian Unix epoch milliseconds |
| `18..` | N B | `payload` | Raw JPEG bytes (`codec = 1`) or H.264 Annex-B byte-stream AU (`codec = 2`, non-empty; every IDR keyframe MUST prepend SPS+PPS NAL units) |

- **Backpressure rule (zero latency buildup):** Senders MUST drop new capture frames instead of queueing when the outbound WebSocket queue/channel is backed up (e.g. OkHttp `queueSize() > 262_144` bytes on Android for H.264 / `180_000` bytes for JPEG, or bounded capacity-1 channel full on Desktop). If an H.264 frame (IDR or P-frame) is dropped under backpressure or decoder queue overflow, the sender/viewer MUST immediately request a fresh sync/keyframe on the next tick to prevent reference corruption.

### 10.3 JSON Control Frames (UTF-8 Text Frames)

- **`screen_start`** (viewer/controller -> screen source, or source announcing start):
  ```json
  {
    "type": "screen_start",
    "direction": "pc_to_phone",
    "fps": 60,
    "max_width": 1600,
    "quality": 76,
    "codec": "h264",
    "bitrate_kbps": 7000,
    "preset": "auto",
    "source_mode": "monitor",
    "monitor_name": "\\\\.\\DISPLAY2",
    "keep_screen_on": true,
    "force_landscape": true
  }
  ```
  - `direction`: `"pc_to_phone"` (Windows streams desktop to Android) | `"phone_to_pc"` (Android streams phone screen to Windows) | `"second_display"` (Desktop-initiated second screen stream to Android).
  - `fps`: Optional target frame rate (`1..=60`, default `60` for `"h264"`, `30` for `"jpeg"`).
  - `max_width`: Optional maximum output width in pixels (`320..=1920`, default `1600` for PC, `900` for Phone; rounded to even `& !1` for H.264).
  - `quality`: Optional JPEG fallback quality (`20..=95`, default `76`).
  - `codec`: Optional `"h264"` | `"jpeg"` (default `"h264"`). Senders attempt hardware H.264 first when `"h264"` (or omitted) and seamlessly fall back to `"jpeg"` if hardware/encoder setup fails.
  - `bitrate_kbps`: Optional target H.264 bitrate in kbps (e.g. `2500..=12000`; preset baselines `4500` | `7000` | `10000`, default `7000`).
  - `preset`: Optional `"auto"` | `"fast"` | `"balanced"` | `"sharp"`. When `"auto"` (`Otomatik (Wi-Fi)`), sender adapts H.264 bitrate at `60 fps` dynamically via AIMD using `wifi_band`, `link_speed_mbps`, `rtt_ms`, and outbound queue backpressure:
    - `2.4ghz` (or `link_speed_mbps <= 150`): initial `3500 kbps`, clamped to `2500..=4500 kbps`
    - `5ghz` / `6ghz` (or `link_speed_mbps >= 400`): initial `9000 kbps`, clamped to `4500..=12000 kbps`
    - `unknown`: initial `6000 kbps`, clamped to `2500..=9000 kbps`
    - Step rule: multiplicative `current * 0.80` when `queue_backed_up || rtt_ms > 40`; additive `+500 kbps` when `rtt_ms < 15`; otherwise hold.
  - `source_mode`: Optional/nullable `"monitor"` | `"window"` (used for `"second_display"`).
  - `monitor_name`: Optional/nullable monitor device name or target window title (used for `"second_display"`).
  - `keep_screen_on`: Optional/nullable boolean (when `true` in `"second_display"`, Android keeps `FLAG_KEEP_SCREEN_ON`).
  - `force_landscape`: Optional/nullable boolean (when `true` in `"second_display"`, Android locks `SCREEN_ORIENTATION_SENSOR_LANDSCAPE` while active).
  - **Standard Quality Presets (`screen_start`):**
    - **Otomatik (`auto`, Wi-Fi Adaptif)**: Picks initial bitrate from `wifi_band` & `link_speed_mbps` (`3500` / `6000` / `9000 kbps` @ `60 fps`), then adapts live bitrate via AIMD (`2500–12000 kbps`).
    - **Hızlı (`fast`, `720p`)**: PC `max_width = 1280`, Phone `max_width = 720`, `fps = 60`, `bitrate_kbps = 4500` (JPEG fallback: `quality = 70`, `fps = 30`)
    - **Dengeli (`balanced`, `1080p`, default)**: PC `max_width = 1600`, Phone `max_width = 900`, `fps = 60`, `bitrate_kbps = 7000` (JPEG fallback: `quality = 76`, `fps = 30`)
    - **Net (`sharp`, `Full HD`)**: PC `max_width = 1920`, Phone `max_width = 1080`, `fps = 60`, `bitrate_kbps = 10000` (JPEG fallback: `quality = 82`, `fps = 24`)
- **`link_ping`** / **`link_pong`** (lightweight Wi-Fi & RTT telemetry probe every ~2s during active stream):
  ```json
  {
    "type": "link_ping",
    "ts_ms": 1732630005123
  }
  ```
  ```json
  {
    "type": "link_pong",
    "ts_ms": 1732630005123,
    "wifi_band": "5ghz",
    "link_speed_mbps": 866,
    "wifi_standard": "wifi6"
  }
  ```
  - Receiver echoes `ts_ms` verbatim in `link_pong` alongside its current local Wi-Fi link attributes (`wifi_band`, `link_speed_mbps`, `wifi_standard` optional/nullable).
- **`screen_keyframe`** (viewer -> source):
  ```json
  {
    "type": "screen_keyframe"
  }
  ```
  - Requests the active video encoder (`codec = 2`) to immediately produce an IDR keyframe with prepended SPS + PPS Annex-B headers (sent e.g. when a decoder `Surface` is created/resized or recovers from packet/frame loss).
- **`screen_stop`** (either peer -> other peer):
  ```json
  {
    "type": "screen_stop",
    "reason": "user_stopped"
  }
  ```
- **`screen_status`** (source -> viewer state/telemetry/error notification):
  ```json
  {
    "type": "screen_status",
    "active": true,
    "direction": "second_display",
    "width": 1600,
    "height": 900,
    "fps": 60,
    "codec": "h264",
    "bitrate_kbps": 7000,
    "wifi_band": "5ghz",
    "link_speed_mbps": 866,
    "wifi_standard": "wifi6",
    "rtt_ms": 6,
    "message": "2. Ekran yayını aktif",
    "source_mode": "monitor",
    "monitor_name": "Ekran 2",
    "keep_screen_on": true,
    "force_landscape": true
  }
  ```
  - `width`, `height`, `fps`, `codec` (`"h264"` | `"jpeg"`), `bitrate_kbps`, `wifi_band`, `link_speed_mbps`, `wifi_standard`, `rtt_ms`, `message`, `source_mode`, `monitor_name`, `keep_screen_on`, `force_landscape` are optional/nullable.
  - Note for Android `second_display`: Android does NOT show a separate start tab for second display (it is Desktop-initiated). On receiving `screen_start` or `screen_status` with `direction == "second_display"`, Android automatically switches into Fullscreen Second Display viewer (`SENSOR_LANDSCAPE` when `force_landscape != false` + `FLAG_KEEP_SCREEN_ON` when `keep_screen_on != false`), restoring normal orientation/flags when stopped or exited (`×` sends `screen_stop`).
  - Note for Android `phone_to_pc`: if Desktop sends `screen_start` (`"phone_to_pc"`) before the user has granted `MediaProjection` consent on Android, Android MUST reply with `screen_status` (`"active": false`, explanatory Turkish `message`) and surface a clear prompt on the phone UI rather than silently failing.

### 10.4 Remote Input Frame (`remote_input`)

```json
{
  "type": "remote_input",
  "target": "pc",
  "action": "tap",
  "x": 0.5,
  "y": 0.5,
  "x2": null,
  "y2": null,
  "duration_ms": null,
  "delta_y": null,
  "text": null
}
```

| Field | Type | Description |
|---|---|---|
| `target` | string | `"pc"` \| `"phone"` |
| `action` | string | `"tap"` \| `"long_press"` \| `"swipe"` \| `"mouse_move"` \| `"mouse_down"` \| `"mouse_up"` \| `"right_click"` \| `"double_click"` \| `"scroll"` \| `"key_text"` \| `"nav_back"` \| `"nav_home"` \| `"nav_recents"` \| `"vol_up"` \| `"vol_down"` \| `"screen_lock"` \| `"screen_wake"` \| `"power_menu"` \| `"screen_dim_toggle"` |
| `x`, `y` | float64? | Normalized `[0.0, 1.0]` primary coordinates relative to streamed screen dimensions (DPI-independent; receivers MUST clamp to `0.0..=1.0`) |
| `x2`, `y2` | float64? | Normalized `[0.0, 1.0]` swipe destination coordinates (`action == "swipe"`) |
| `duration_ms` | int64? | Gesture duration in ms (`swipe` clamped e.g. `80..=1000`, `long_press` default `750` ms) |
| `delta_y` | float64? | Scroll delta (`action == "scroll"`, positive = scroll up, negative = scroll down) |
| `text` | string? | UTF-8 text payload (`action == "key_text"`; `\n` maps to Enter/Return, `\b` maps to Backspace) |

### 10.5 Live Audio Streaming (`SKAU` Binary Frame + `audio_control`, v1.8)

All `SKAU` and `audio_control` frames are trusted-session-only (wrapped in `SKEN` when E2EE is active). Audio capture starts **only** when enabled via `audio_control` (`0%` CPU and `0 B/s` network when muted/disabled).

- **Control Message (`audio_control`):**
  ```json
  {
    "type": "audio_control",
    "enabled": true
  }
  ```
- **Binary Audio Frame (`SKAU`, 16-Byte Header + Payload):**
  ```text
  +---------------+----------+-------------+-----------------+---------------------+------------------+
  | Magic "SKAU"  | Codec u8 | Channels u8 | SampleRate u16BE| Timestamp u64BE     | Audio Payload    |
  +---------------+----------+-------------+-----------------+---------------------+------------------+
  0               4          5             6                 8                     16                 16+N
  ```
  - `codec`: `1` = **IMA-ADPCM** (4-bit/sample), `2` = **PCM16LE** (uncompressed 16-bit signed little-endian interleaved).
  - `channels`: `1` (mono) or `2` (stereo).
  - `sample_rate`: Unsigned 16-bit big-endian Hz (default `48000`).
  - `timestamp_ms`: Unsigned 64-bit big-endian Unix epoch ms.
  - **IMA-ADPCM (`codec == 1`) Byte Layout (20 ms = 960 frames @ 48 kHz):**
    - Per-channel 4-byte IMA block header at the start of `payload`: `[predictor: i16 LE][step_index: u8 (0..=88)][reserved: u8 = 0]`.
      - When `channels == 1`: 4-byte header (`ch0`) emits sample 0 (`predictor`), followed by `ceil((N-1)/2)` bytes where low nibble (`b & 0x0F`) is the earlier sample and high nibble (`(b >> 4) & 0x0F`) is the next sample.
      - When `channels == 2`: 8-byte header (`ch0` 4B then `ch1` 4B) emits frame 0 `(pred_L, pred_R)`, followed by `N-1` bytes (one byte per stereo frame): low nibble (`b & 0x0F`) = `ch0` (Left), high nibble (`(b >> 4) & 0x0F`) = `ch1` (Right). (A 20 ms 48 kHz stereo packet is `16 + 8 + 959 = 983 B`, fitting inside one 1200 B WAN UDP packet without fragmentation.)
    - Uses standard IMA step-size table (89 entries `7..32767`) and `index_table` `[-1, -1, -1, -1, 2, 4, 6, 8, ...]`.

---

## 11. End-to-End Encryption (`SKEN`, AES-256-GCM, v1.8)

Both LAN WebSocket (`/ws`) and WAN UDP P2P (`SKP2`) encrypt all post-trust traffic using **AES-256-GCM**:

1. **Negotiation:** Both peers send `"e2ee": "aes-256-gcm-v1"` and a fresh 16-byte random `"e2ee_nonce"` (32 lowercase hex chars) in `hello`. `hello`, `pair_*`, and `ping`/`pong` remain plaintext before trust completes. Once `trusted == true` (via `pair_token` or `pair_result: "approved"`) AND both peers supplied valid `e2ee_nonce`, all sensitive frames MUST use `SKEN` (if an older peer omits `e2ee_nonce`, plaintext fallback applies only on LAN). On WAN `SKP2`, E2EE is **mandatory**.
2. **Session Key & Role Salt:**
   - Sort nonces ASCII lexicographically: `(n_min, n_max) = (min(n_local, n_remote), max(n_local, n_remote))`.
   - `session_key = SHA-256("senkron-e2ee-v1:" || pair_token || ":" || n_min || ":" || n_max)` (32 bytes).
   - `role_salt` (4 bytes): `[0x00, 0x00, 0x00, 0x01]` if `n_local < n_remote`, else `[0x00, 0x00, 0x00, 0x02]` (guarantees disjoint 96-bit IV spaces across peers).
3. **`SKEN` Frame Layout (`17B Header + Ciphertext + 16B GCM Tag`):**
   ```text
   +---------------+--------------+-------------------+-------------------------------+
   | Magic "SKEN"  | inner_type u8| Nonce 12B         | AES-256-GCM(pt, AAD=hdr[0..17])|
   +---------------+--------------+-------------------+-------------------------------+
   0               4              5                   17                              17+M+16
   ```
   - `inner_type`: `1` = UTF-8 JSON frame, `2` = File Chunk (`24B+N`), `3` = `SKSC`, `4` = `SKAU`.
   - `Nonce` (12B): `role_salt (4B) || counter (u64 BE, strictly monotonic starting at 1)`.
   - `AAD`: Exact 17-byte header `frame[0..17]`.
   - **Replay Protection:** Receiver rejects duplicate/stale counters outside a 64-packet sliding window (`max_seen_counter`) so out-of-order UDP `MEDIA_FRAG` packets work while replays fail.

---

## 12. Serverless WAN P2P — STUN + Nostr (`kind: 25872`) + UDP (`SKP2`, v1.8)

Enables direct encrypted connections across 4G/5G/NATs without a relay server:

### 12.1 STUN & Network Suitability Test
- Bound UDP socket sends RFC 5389 Binding Requests (`XOR-MAPPED-ADDRESS` `0x0020`) to `stun.cloudflare.com:3478`, `stun.l.google.com:19302`, and `stun1.l.google.com:19302`.
- Suitability classification (1-click check):
  - `direct_ready` (Green): Same public IP and consistent mapped port across 2+ STUN servers (Cone NAT).
  - `restricted` (Amber): Mapped port varies across STUN servers (Symmetric NAT — succeeds if peer is Cone).
  - `blocked` (Red): No STUN replies within timeout / no internet.

### 12.2 Encrypted Nostr Signaling (`kind: 25872`)
- Ephemeral per-session secp256k1 keypair signed via **BIP-340 Schnorr** (`SHA-256` event ID over `[0, pubkey, created_at, 25872, [["t", room_tag]], content]`).
- Public WSS relays: `wss://nos.lol`, `wss://relay.primal.net`, `wss://nostr.mom`, `wss://relay.damus.io`.
- Room tag: `room_tag = hex(SHA-256("senkron-room-v1:" || pair_token))[0..32]`.
- Encrypted `content`: `base64(nonce12 || AES-256-GCM(key=SHA-256("senkron-sig-v1:" || pair_token), aad=[], ticket_json))`.
  - `ticket_json`: `{"v":1,"from":"<device_id>","role":"offer"|"answer","pub_ip":"...","pub_port":12345,"lan_ips":["192.168.1.10"],"ts_ms":1732630000000,"session_nonce":"<32-hex>"}`.
  - Tickets older or newer than `120_000 ms` from local clock MUST be ignored.

### 12.3 `SKP2` Direct UDP Framing (`MTU <= 1200 B`)
- `[0..4] = b"SKP2"`, `[4] = msg_type`:
  - `0x01 PUNCH` / `0x02 PUNCH_ACK`: `[5..21]` = 16-byte `session_nonce` (sent every 150 ms for up to 10s to peer public `(pub_ip, pub_port)` and candidate ports).
  - `0x03 RELIABLE`: `[5..9] seq u32 BE`, `[9..13] ack u32 BE`, `[13..15] frag_idx u16 BE`, `[15..17] frag_cnt u16 BE`, `[17] flags u8`, `[18..]` chunk payload. Reassembled message is `SKEN`-wrapped (`inner_type = 1` JSON or `2` FileChunk).
  - `0x04 ACK`: `[5..9] ack_seq u32 BE`, `[9..17] echo_ts_ms u64 BE` (also measures P2P `rtt_ms`).
  - `0x05 MEDIA_FRAG`: `[5..9] frame_id u32 BE`, `[9..11] frag_idx u16 BE`, `[11..13] frag_cnt u16 BE`, `[13] kind u8 (1=SKSC, 2=SKAU)`, `[14..]` chunk payload. Reassembled frame is `SKEN`-wrapped (`inner_type = 3` or `4`). Missing fragments drop the frame immediately and trigger `screen_keyframe` for video.
  - `0x06 KEEPALIVE`: `[5..13] ts_ms u64 BE` (5s interval; 15s idle timeout).
- **LAN Priority:** When a trusted LAN WebSocket connection is active for a `device_id`, LAN takes priority over WAN `SKP2`. If LAN drops or the phone is off-LAN, `SKP2` + `SKEN` transparently carries all features.

---

## 13. Wired USB & Bluetooth Classic RFCOMM Transports (v1.9)

### 13.1 Transport Priority & Seamless Failover (`make-before-break`)
- Strict session priority rank: **`usb` (`4`) > `lan` (`3`) > `p2p` (`2`) > `bt` (`1`)**.
- Lower-rank connections MUST NOT evict an active, trusted higher-rank session for the same `device_id`. Equal-rank upgrades apply a `1.5s` cooldown; active file transfers drain or stay protected until upgrade completes, and media streams hold a **`3.0s` failover grace** before stopping on unplug/path switch (requesting a fresh IDR keyframe on reconnect).

### 13.2 Wired USB (`transport = "usb"`)
- Two zero-driver / zero-bundle paths over standard WebSocket (`/ws`, `45872`) + mandatory `SKEN` E2EE:
  1. **USB Tethering (RNDIS / CDC-NCM):** Peer connects via the USB network subnet; `UdpBeacon` MAY advertise `"transport_hint": "usb"`.
  2. **ADB Reverse Bridge:** When USB debugging is enabled, Desktop binds `host:track-devices` on `127.0.0.1:5037` and installs `reverse:forward:tcp:45872;tcp:45872` so Android probes `ws://127.0.0.1:45872/ws`.
- **USB Video AIMD:** `initial_bitrate_for_link` starts at **`14_000 kbps`** with AIMD bounds **`8_000..=20_000 kbps`** (`+1000 kbps` ramp when `rtt < 15 ms`).

### 13.3 Bluetooth Classic RFCOMM / SPP (`transport = "bt"`)
- **Service UUID:** `7e5e4b01-9c3a-4b7d-8f12-53454e4b524f` (Desktop `AF_BTH` / `BTHPROTO_RFCOMM` with `WSASetServiceW` SDP; Android `BluetoothDevice.createRfcommSocketToServiceRecord` with insecure fallback).
- **Framing:** Every RFCOMM payload is framed as `[4B big-endian length u32][payload]` (`1 <= length <= 6 MiB`).
- **Mandatory E2EE & Dual-Lane TX:** Pre-trust `hello`/`pair_*`/`ping`/`pong` are plain JSON; all post-trust traffic MUST be `SKEN`-encrypted. Control messages (`ping`, `remote_input`, notes, clipboard) use a priority lane ahead of bulk file chunks.
- **Bandwidth Guardrails:**
  - File transfers use **`32_768 B` (`32 KiB`)** chunks (`BT_FILE_CHUNK_BYTES`).
  - Clipboard images prefer JPEG compression (`q=78`) to reduce RFCOMM airtime.
  - `second_display` and live audio (`audio_control: enabled=true`) are rejected on `"bt"` with a clear status message; `pc_to_phone` / `phone_to_pc` screen preview is capped at **`<= 640px`**, **`<= 8 FPS`**, **`300..=800 kbps`**.
