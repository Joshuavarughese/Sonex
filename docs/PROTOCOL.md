# Sonex Wire Protocol

Sonex uses a compact **24-byte big-endian binary header** followed by a variable-length payload, kept below `1400` bytes (`MAX_PAYLOAD_BYTES`) to avoid IP fragmentation over UDP.

## Packet Header Layout (24 Bytes)

| Offset | Size | Field | Description |
| --- | --- | --- | --- |
| `0..2` | 2 B | `magic` | ASCII `"SX"` (`0x53, 0x58`) |
| `2` | 1 B | `version` | Protocol version (`1`) |
| `3` | 1 B | `kind` | `PacketKind` identifier |
| `4` | 1 B | `flags` | Bitflags (`MUTED`, `DISCONTINUITY`) |
| `5` | 1 B | `channels` | `1` (Mono) or `2` (Stereo) |
| `6..10` | 4 B | `sample_rate` | Sample rate in Hz (`u32` BE, e.g. `48000`) |
| `10..14` | 4 B | `sequence` | Monotonic wrapping packet sequence (`u32` BE) |
| `14..22` | 8 B | `timestamp_ms` | Sender monotonic timestamp in ms (`u64` BE) |
| `22..24` | 2 B | `payload_len` | Payload length in bytes (`u16` BE) |

## `PacketKind` Values

| Value | Name | Purpose |
| --- | --- | --- |
| `0x01` | `AudioPcmI16` | Raw 16-bit signed little-endian PCM samples |
| `0x02` | `AudioPcmF32` | Raw 32-bit float little-endian PCM samples |
| `0x03` | `AudioOpus` | Opus-encoded frame (`opus1`, RFC 6716) |
| `0x10` | `KeepAlive` | NAT keep-alive packet |
| `0x11` | `Punch` | UDP hole-punch probe / ack |
| `0x12` | `Ping` | RTT probe carrying sender `timestamp_ms` |
| `0x13` | `Pong` | Echoed RTT response mirroring `Ping` `timestamp_ms` |

## Flags & Discontinuity Handling

- `0x01` (`MUTED`): Marks frame as muted.
- `0x02` (`DISCONTINUITY`): Set on the first audio packet after a **Mute** or **VAD silence** gap. When `JitterBuffer` receives a packet with `DISCONTINUITY`, it resets `next_seq` to the packet's sequence so the silence gap is not counted as `lost_frames` or `dropped_late`.

## NAT Discovery & Hole Punching

1. `UdpTransport::probe_nat` queries `stun.l.google.com:19302` and `stun.cloudflare.com:3478` from the bound audio socket.
2. Comparing the two mapped ports classifies the NAT:
   - **Same port:** `NatKind::Cone`
   - **Different ports:** `NatKind::Symmetric { stride: port2 - port1 }`
3. If IPv4 STUN is unreachable (e.g., IPv6-only mobile carrier), `probe_nat` falls back to IPv6 STUN on the companion `[::]:0` socket.
4. `punch_smart` sends `Punch` probes to the peer's reported port (plus `±window` predicted ports when `stride != 0`).
5. On the receiver, `auto_latch_peer` updates the active `peer_addr` to the actual incoming `SocketAddr` of valid Sonex packets.
