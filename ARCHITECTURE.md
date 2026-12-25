# Raktakto Drop — Protocol & System Architecture

## 1. Transport & Cryptographic Identity

- **Transport**: QUIC over UDP (`quinn 0.11`, default port `47821`, ALPN `raktakto-drop/1`).
- **Encryption**: Mandatory **TLS 1.3** with **mutual authentication** (`rustls 0.23` + `ring`).
- **Device Identity**:
  - Generated once on first run via `rcgen` (Ed25519 keypair + self-signed X.509 certificate) stored in `<data_dir>/identity_cert.der` and `<data_dir>/identity_key.der` (`0600` on Unix).
  - Certificate fingerprint = `BLAKE3(identity_cert.der)` (64 hex chars; displayed as `XXXX-XXXX-XXXX-XXXX`).
- **Trust & Authorization**:
  - Both sides verify the TLS 1.3 handshake signature cryptographically (`verify_tls13_signature`), binding the QUIC connection to the peer's private key.
  - Application-layer trust is checked against SQLite `trusted_devices` on the verified peer certificate fingerprint extracted from `quinn::Connection::peer_identity()`.
  - Untrusted peers are strictly restricted to `StreamChannel::Control` (`PairRequest` only). Any attempt to open `UniversalSync`, `UniversalPull`, `PrivateControl`, or `PrivateData` streams from an untrusted peer immediately closes the QUIC connection with error code `4` (`unauthorized`).

## 2. Pairing Flows

1. **QR Code Pairing (MITM-resistant)**:
   - Format: `raktakto://pair?ip=<lan_ip>&port=<port>&id=<uuid>&fp=<blake3_64hex>&token=<32hex>&name=<name>`
   - Scanner connects over TLS 1.3 QUIC, compares `extract_peer_fingerprint(conn)` against `fp` from the QR code (rejecting any mismatch), and transmits `PairRequest { pin_or_token: Some(token) }`.
2. **Manual IP + 6-Digit PIN**:
   - Peer enters `<ip>:<port>` and the rotating 6-digit PIN displayed on the host.
   - Wrong PINs are immediately rejected without spamming interactive approval prompts.
3. **Interactive SAS Pairing (LAN discovery)**:
   - When `pin_or_token` is `None`, both devices derive the same symmetric 6-digit Short Authentication String: `BLAKE3("raktakto-pair-sas-v1:" || min(fp_a, fp_b) || ":" || max(fp_a, fp_b)) mod 1_000_000`.
   - Host displays an Approve/Deny modal with the verification code and peer fingerprint.

## 3. Strict Wire-Level Channel Isolation

Every bidirectional QUIC stream begins with a 1-byte `StreamChannel` discriminator:

| Tag    | Channel          | Purpose |
| ------ | ---------------- | ------- |
| `0x01` | `Control`        | `Hello`, `HelloAck`, `PairRequest`, `PairResponse`, `DeviceRenamed`, `Unpair`, `Ping`/`Pong` |
| `0x02` | `UniversalSync`  | `SyncRequest`, `SyncSnapshot`, `ItemAdded`, `ItemHashUpdated`, `ItemDeleted` (tombstones) |
| `0x03` | `UniversalPull`  | On-demand chunked file streaming from originating peer (`UniversalPullRequest` -> `UniversalPullResponse` + chunks) |
| `0x04` | `PrivateControl` | Isolated Private Drop `Offer`, `OfferResponse` (with per-file resume offsets), `Cancel` |
| `0x05` | `PrivateData`    | Isolated Private Drop streaming payload (`PrivateDataHeader` -> verified chunks -> `PrivateDataFooter` -> `PrivateDataAck`) |

**Invariant**: Private Drop frames (`0x04`/`0x05`) never touch the `universal_items` SQLite table or `UniversalSync` channel and are only transmitted over the QUIC connections of explicitly selected recipient `device_id`s.

## 4. Universal Drop Synchronization & Deduplication

- Every Universal Drop item carries a globally unique **UUIDv7** `id`.
- `universal_items` uses `INSERT OR IGNORE` and checks `universal_tombstones` so reconnecting or multi-hop devices never create duplicate entries or resurrect deleted items.
- Large files are **never** duplicated eagerly:
  - Plain text / URLs up to `256 KiB` sync inline in metadata.
  - Images generate a lightweight `<= 320px` (`<= 48 KiB`) JPEG thumbnail inline so previews appear immediately on every phone and PC.
  - Files and recursive folders sync only their manifest (`rel_path`, `size`, `mime_type`) and stream on demand over `StreamChannel::UniversalPull` when a user downloads or previews them.

## 5. Streaming 100GB+ Transfer Engine & Resume

- **Chunk Format**: `[u32 BE len][32-byte BLAKE3 digest][payload bytes]`, terminated by `[0u32]`.
- **Constant Memory**: Fixed `1 MiB` read/write buffer (`TRANSFER_CHUNK_SIZE`) per active stream.
- **QUIC Windows**: `16 MiB` per-stream receive window, `64 MiB` connection send/receive window.
- **Checkpointing & Resume**:
  - Incoming streams write to `.<filename>.<hash12>.raktakto.part`.
  - Every `4 MiB` (and on disconnect/cancellation), the exact verified byte offset is persisted in SQLite `resume_state`.
  - On retry or re-download, the receiver seeks to `verified_offset`, sends `offset` to the sender, and streams only the remaining tail.
  - Upon completion, full-file BLAKE3 is verified and the `.part` file is atomically renamed to a collision-free path inside `download_dir`.

## 6. LAN Discovery

- **Primary**: `mdns-sd` advertising and browsing `_raktakto-drop._udp.local.` with TXT metadata (`id`, `name`, `os`, `fp`, `v`).
- **Fallback**: Low-overhead UDP LAN broadcast beacon on port `47822` (every 3.5s) to `255.255.255.255` and each non-loopback IPv4 subnet broadcast address.
- **Auto-Reconnect**: Background loop reconnects to offline trusted peers every 6 seconds and runs `UniversalSync::SyncRequest` immediately on reconnect.
