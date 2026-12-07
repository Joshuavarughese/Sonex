# Sonex Architecture

## Crate Overview

- **`sonex-core`**: Pure Rust engine with zero UI dependencies.
  - `audio.rs`: `cpal` device enumeration, `StatefulResampler` (continuous-phase linear interpolation & channel remixing), peak metering, and `play_test_tone`.
  - `packet.rs`: Binary header codec, `PcmI16Codec`, `PcmF32Codec`, and `OpusFrameEncoder` / `OpusFrameDecoder` (`opus1`).
  - `jitter.rs`: Bounded `BTreeMap`-backed `JitterBuffer` with wrap-around sequence comparison and `DISCONTINUITY` resync.
  - `stun.rs` & `transport.rs`: RFC 5389 STUN client, NAT-stride probing, and dual-stack IPv4/IPv6 `UdpTransport`.
  - `engine.rs`: `SonexEngine` orchestrating `SendOnly`, `ReceiveOnly`, and `Duplex` sessions.
- **`sonex-ffi`**: C-ABI (`cdylib`, `staticlib`, `rlib`) bindings for Dart `dart:ffi` plus Android `Java_com_jvlabs_sonex_MainActivity_initNativeAudio` (`ndk_context` initialization).
- **`sonex-cli`**: Command-line test & verification tool.
- **`sonex_app`**: Flutter application (`com.jvlabs.sonex`) with shared `AppState` (`InheritedNotifier`), Material 3 Light/Dark themes, and a 4-step guided flow.

## Threading & Real-Time Audio Pipeline

1. **Audio Callbacks (`cpal`):** Run on OS real-time audio threads. They perform no mutex locking and communicate with worker threads exclusively through lock-free `ringbuf::HeapRb<f32>` SPSC ringbuffers.
2. **TX Thread (`sonex-udp-tx`):** Pops fixed-size frames (`sample_rate * frame_duration_ms / 1000`), applies Skip-on-Mute and optional VAD + Hangover, encodes via PCM or Opus, and sends UDP datagrams. Also sends `Ping` every 500 ms.
3. **RX Thread (`sonex-udp-rx`):** Receives UDP datagrams from IPv4/IPv6 sockets, handles `Punch`/`Ping`/`Pong`, pushes audio packets into `JitterBuffer`, decodes popped frames, resamples to hardware rate/channels, and pushes to the speaker ringbuffer.
4. **Control RX (`sonex-udp-ctrl-rx`):** Spawned in `SendOnly` mode so `Ping`/`Pong` RTT and `Punch` acks still work without an output audio stream.

## Key C-ABI FFI Functions (`sonex-ffi`)

- `sonex_create_with_ids` / `sonex_destroy`
- `sonex_set_device_ids` / `sonex_set_peer` / `sonex_set_codec` / `sonex_set_vad`
- `sonex_get_local_addr` / `sonex_get_peer_addr` / `sonex_probe_nat` / `sonex_punch_smart`
- `sonex_start` / `sonex_stop` / `sonex_set_muted` / `sonex_set_input_gain` / `sonex_set_output_gain`
- `sonex_get_stats` (returns `SonexStatsC` with ping, estimated latency, input/output peaks, jitter depth, and packet/byte counters)
- `sonex_list_devices_json` / `sonex_test_output_tone`
