# Sonex

**Low-latency peer-to-peer (P2P) live audio streaming over UDP**, powered by **Rust** (`sonex-core` + `sonex-ffi`) and **Flutter** (`sonex_app`).

Designed for **Windows**, **Android**, and **macOS** with direct device-to-device UDP transport, zero media servers, full control over audio packets, and selectable **PCM** or **Opus** encoding.

---

## Features

- **Direct P2P over UDP (Zero Server Cost):**
  - Dual-stack IPv4 + IPv6 socket transport (`0.0.0.0` + `[::]`).
  - Built-in RFC 5389 STUN discovery (`stun.l.google.com:19302`, `stun1.l.google.com:19302`, `stun.cloudflare.com:3478`).
  - Automatic NAT classification (**Cone NAT** vs **Symmetric NAT** with port-stride prediction) and UDP hole punching (`Punch`).
  - Dynamic peer latching (`recv_from` learning) for Mobile 4G/5G ↔ Wi-Fi connections.
- **Low-Latency Rust Audio Engine:**
  - `cpal` audio I/O (Windows WASAPI, Android Oboe/AAudio, macOS CoreAudio).
  - Lock-free `ringbuf` SPSC queues between audio callbacks and UDP threads.
  - `StatefulResampler` preserving continuous fractional phase across callbacks/packets (no pitch/speed drift).
  - Sequence-ordered `JitterBuffer` with `DISCONTINUITY` resync.
- **Bandwidth & Packet Optimization:**
  - **PCM (Raw i16/f32)** or pure-Rust **Opus (`opus1`)** compression.
  - **Skip-on-Mute** in the main stream (sends only 24-byte `Ping` keep-alives).
  - Optional **Voice Activity Detection (VAD) + Hangover** silence suppression with live sensitivity control.
- **Guided 4-Step Flutter UI:**
  1. **Audio Setup:** Direction (`Send Only`, `Receive Only`, `Bi-Directional`), Input/Output device selection, Speaker Test tone, Codec (`PCM` / `Opus`), and VAD toggle.
  2. **Network & Discovery:** Auto-displays local Wi-Fi/LAN `IP:Port` or probes STUN public `IP:Port` + NAT type.
  3. **Connect Peer:** Peer `IP:Port` entry + Hole Punching.
  4. **Live Session:** Real-time Input/Output VU meters, Gain sliders, Mute, live VAD toggle, Ping (RTT), Estimated Latency, and packet telemetry.

---

## Repository Structure

```text
Sonex/
├── Cargo.toml              # Rust workspace manifest
├── sonex-core/             # Core audio, packet, jitter, STUN, UDP transport & engine
├── sonex-ffi/              # C-ABI dynamic/static library for Dart FFI + Android JNI init
├── sonex-cli/              # CLI harness (devices, stun, self-test, stream)
├── sonex_app/              # Flutter UI (Windows, Android, macOS, Linux)
├── scripts/                # Cross-platform build scripts (build_android_ffi.sh)
└── docs/                   # Protocol & Architecture documentation
```

---

## Quick Start

### 1. Verify Rust Engine (CLI)
```bash
cargo test --workspace
cargo run -p sonex-cli -- self-test
cargo run -p sonex-cli -- devices
cargo run -p sonex-cli -- stun
```

### 2. Run Flutter App on macOS
```bash
cargo build --release -p sonex-ffi
cd sonex_app
flutter run -d macos
```

### 3. Run Flutter App on Windows
```powershell
cargo build --release -p sonex-ffi
cd sonex_app
flutter run -d windows
```
> **Firewall:** Allow UDP traffic for `sonex.exe` / `sonex-cli.exe` on Private and Public networks when prompted by Windows Defender Firewall.

### 4. Run Flutter App on Android
Ensure Android NDK and Rust Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`) are installed. Gradle automatically invokes [scripts/build_android_ffi.sh](scripts/build_android_ffi.sh) during `preBuild`:
```bash
cd sonex_app
flutter run
```

---

## Documentation
- [Wire Protocol & Packet Format](docs/PROTOCOL.md)
- [System Architecture & FFI Reference](docs/ARCHITECTURE.md)
