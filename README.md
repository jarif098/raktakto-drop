![Raktakto Drop](assets/banner.png)

# Raktakto Drop

A lightweight, ultra-fast, local-network-first, cross-platform file and content-sharing application built in **Rust** for **Windows, Linux, macOS, Android, and iOS**.

## Downloads

Grab the latest pre-built installers from [GitHub Releases](https://github.com/jarif098/raktakto-drop/releases/latest):

| Platform | Package | Notes |
| --- | --- | --- |
| **Windows (x64)** | `Raktakto-Drop-Setup.exe` | Native Tauri v2 installer (no Electron) |
| **Android (arm64-v8a / x86_64)** | `RaktaktoDrop-release.apk` | Native Kotlin + Compose app with embedded Rust core, saves to `/storage/emulated/0/Raktakto Drop` |

## Architecture

All platforms share the exact same Rust core protocol, cryptography, discovery, synchronization, and streaming transfer engine:

```
raktakto-drop/
├── crates/
│   ├── raktakto-core/   # Tokio + Quinn QUIC + rustls mTLS + mDNS/UDP discovery + BLAKE3 + SQLite
│   ├── raktakto-ffi/    # C-ABI (iOS/macOS Swift) + JNI (Android Kotlin) bindings over raktakto-core
│   └── raktakto-cli/    # Headless daemon, interactive shell, and live LAN verification tool
├── apps/
│   ├── desktop/         # Cross-platform Desktop App (Windows, Linux, macOS) via Tauri v2 (no Electron)
│   ├── android/         # Native Kotlin + Jetpack Compose Android client + Share Sheet + libraktakto_ffi.so
│   └── ios/             # Native SwiftUI iOS client + Share Extension + XCFramework build script
└── scripts/             # Build scripts for Windows, Linux, and macOS
```

## Core Capabilities

- **Universal Drop ("Drop anything. It's everywhere.")**:
  - **Zero-pairing auto-sync**: devices on the same Wi-Fi/LAN automatically connect over encrypted QUIC and sync the Universal Drop feed with unique UUIDv7 IDs and tombstone deletion propagation.
  - Zero eager replication of giant files: text snippets and small image thumbnails sync instantaneously; files and folders stream on demand over QUIC when previewed or downloaded.
  - Supports arbitrary file types (no extension restrictions), recursive folders, multiple files, drag-and-drop, clipboard paste (text & images), file picker, and Android/iOS Share Sheets.
- **Private Drop (Strictly Pairing-Gated & Isolated)**:
  - Dedicated wire-level QUIC stream channels (`0x04` PrivateControl / `0x05` PrivateData) and isolated SQLite history — private transfers **never** appear in the Universal Drop feed and strictly require device pairing.
  - Multi-recipient device selection, incoming transfer approval policies (`Always Ask`, `Auto-Accept Trusted`, `Reject All`), live sender & receiver progress, cancel, and retry.
- **100GB+ Streaming Transfer Engine**:
  - Constant-memory 1 MiB chunk streaming (`TRANSFER_CHUNK_SIZE`) with per-chunk and full-file **BLAKE3** integrity verification.
  - Chunk-aligned `.raktakto.part` SQLite checkpoints for clean byte-offset resume after Wi-Fi interruptions or app restarts.
  - High-throughput Quinn QUIC transport windows (`16 MiB` stream / `64 MiB` connection).
- **Zero-Cloud Security & Pairing**:
  - Persistent per-device Ed25519 X.509 certificate with TLS 1.3 mutual authentication (`rustls` + `ring`).
  - Automatic mDNS (`_raktakto-drop._udp.local.`) + UDP LAN broadcast fallback.
  - QR code pairing with TLS certificate fingerprint verification (prevents MITM), 6-digit rotating PIN, interactive SAS approval, manual IP:Port connection, and instant trust revocation.
  - Zero accounts, zero cloud servers, zero telemetry.

## Building & Running

### Windows Desktop & CLI
```powershell
.\scripts\build-windows.ps1
# Run GUI:
.\target\release\raktakto-drop-desktop.exe
# Run CLI / headless node:
.\target\release\raktakto-cli.exe run
# Run live multi-node LAN verification & benchmark:
.\target\release\raktakto-cli.exe lan-verify
```

### Android (Native APK with Embedded Rust Core)
```powershell
.\apps\android\build-rust-android.ps1
cd apps\android
gradle assembleDebug assembleRelease
```

### Linux Desktop & CLI
```bash
./scripts/build-linux.sh
```

### macOS Desktop & iOS XCFramework
```bash
./scripts/build-macos.sh
./apps/ios/build-ios-xcframework.sh
cd apps/ios && xcodegen generate
```
