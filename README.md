<div align="center">
  <img src="sonex_app/assets/sonex_logo.png" alt="Sonex Logo" width="120" height="120" />
  <h1>Sonex</h1>
  <p><strong>Ultra-low-latency peer-to-peer live audio streaming over UDP</strong></p>
  <p>
    <img src="https://img.shields.io/badge/Rust-1.80%2B-orange?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Flutter-3.27%2B-02569B?logo=flutter&logoColor=white" alt="Flutter" />
    <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20Android%20%7C%20macOS%20%7C%20Linux-0EA5E9" alt="Platforms" />
    <img src="https://img.shields.io/badge/License-MIT-10B981" alt="License: MIT" />
  </p>
</div>

---

**Sonex** streams live audio directly between devices over **UDP P2P** with zero media servers. A real-time **Rust** audio & networking core (`sonex-core` + `sonex-ffi`) powers a clean, 4-step **Flutter** UI (`sonex_app`) across **Windows**, **Android**, **macOS**, and **Linux**.

## Key Capabilities

| Area | Details |
| --- | --- |
| **Zero-Server P2P** | Direct UDP sockets with dual-stack IPv4 + IPv6 (`0.0.0.0` + `[::]`) |
| **NAT Traversal** | RFC 5389 STUN (Google & Cloudflare), Cone vs. Symmetric NAT stride detection, UDP hole punching, and dynamic `recv_from` peer latching |
| **Audio Engine** | `cpal` (WASAPI / Oboe / CoreAudio / ALSA), lock-free `ringbuf` SPSC queues, continuous-phase `StatefulResampler`, and sequence-ordered `JitterBuffer` |
| **Codecs** | **PCM (Raw i16/f32)** or pure-Rust **Opus (`opus1`, RFC 6716)** |
| **Bandwidth Optimization** | **Skip-on-Mute** in the main stream + optional **VAD (Voice Activity Detection) & Hangover** with `DISCONTINUITY` resync |
| **Guided 4-Step UI** | Mode & Devices (with Speaker Test) → Network / LAN IP / STUN → Peer Connect → Live Session (VU meters, Gain, Ping, Latency, Telemetry) |

---

## Architecture

```mermaid
flowchart LR
    Mic["Mic / Input (cpal)"] --> Resample["StatefulResampler"]
    Resample --> RingTx["Lock-free RingBuffer"]
    RingTx --> VadMute["Skip-on-Mute & Optional VAD"]
    VadMute --> CodecEnc["Opus (opus1) or PCM i16"]
    CodecEnc --> UdpTx["UDP P2P Socket (IPv4 / IPv6)"]
    UdpTx -. "Direct UDP + STUN/Punch" .-> UdpRx["Remote UDP Socket"]
    UdpRx --> Jitter["JitterBuffer (DISCONTINUITY Resync)"]
    Jitter --> CodecDec["Opus / PCM Decoder"]
    CodecDec --> RingRx["Lock-free RingBuffer"]
    RingRx --> Spk["Speaker / Output (cpal)"]
```

### Repository Layout

```text
Sonex/
├── Cargo.toml                  # Rust workspace manifest
├── sonex-core/                 # Core audio, packet, jitter, STUN, UDP transport & engine
├── sonex-ffi/                  # C-ABI library for Dart FFI + Android JNI initialization
├── sonex-cli/                  # CLI test & diagnostic harness (devices, stun, self-test, stream)
├── sonex_app/                  # Flutter application (Windows, Android, macOS, Linux)
├── scripts/                    # Android NDK cross-build script (build_android_ffi.sh)
└── docs/                       # Wire protocol & architecture documentation
```

---

## Quick Start (Development)

### Prerequisites
- **Rust** (`rustup`, 1.80+)
- **Flutter** (3.27+)
- **Platform toolchains:**
  - *Windows:* Visual Studio C++ Build Tools (MSVC)
  - *Android:* Android NDK + Rust targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`)
  - *macOS:* Xcode Command Line Tools
  - *Linux:* `libasound2-dev`, `pkg-config`, `libgtk-3-dev`

### 1. Run CLI & Tests
```bash
cargo test --workspace
cargo run -p sonex-cli -- self-test
cargo run -p sonex-cli -- devices
cargo run -p sonex-cli -- stun
```

### 2. Run the Flutter App
```bash
# Build native FFI library first (macOS / Windows / Linux)
cargo build --release -p sonex-ffi

cd sonex_app
flutter pub get
flutter run          # Android (Gradle auto-runs scripts/build_android_ffi.sh)
# or: flutter run -d windows | macos | linux
```

---

## Building for Release

### Android (APK / App Bundle)
Gradle automatically compiles `libsonex_ffi.so` for `arm64-v8a`, `armeabi-v7a`, and `x86_64` via `scripts/build_android_ffi.sh`:
```bash
cd sonex_app
flutter build apk --release --split-per-abi
# or for Play Store:
flutter build appbundle --release
```
Output: `sonex_app/build/app/outputs/flutter-apk/` (or `bundle/release/app-release.aab`).

### Windows
```powershell
cargo build --release -p sonex-ffi
cd sonex_app
flutter build windows --release
```
Output: `sonex_app\build\windows\x64\runner\Release\` (includes `sonex.exe` and `sonex_ffi.dll`).

### macOS
```bash
cargo build --release -p sonex-ffi
cd sonex_app
flutter build macos --release
```
Output: `sonex_app/build/macos/Build/Products/Release/sonex.app`.

### Linux
```bash
cargo build --release -p sonex-ffi
cd sonex_app
flutter build linux --release
```
Output: `sonex_app/build/linux/x64/release/bundle/` (includes `sonex` and `lib/libsonex_ffi.so`).

---

## Documentation
- [Wire Protocol & Packet Format](docs/PROTOCOL.md)
- [System Architecture & FFI Reference](docs/ARCHITECTURE.md)
- [Contributing Guide](CONTRIBUTING.md)

## License
Distributed under the [MIT License](LICENSE).
