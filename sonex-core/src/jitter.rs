use std::collections::BTreeMap;

use crate::packet::{flags, AudioPacket};

/// Bounded, sequence-ordered jitter buffer for low-latency UDP audio playback.
///
/// Holds incoming packets until `target_depth` packets are buffered before
/// releasing the first frame, smoothing out network jitter without a server.
#[derive(Debug)]
pub struct JitterBuffer {
    packets: BTreeMap<u32, AudioPacket>,
    next_seq: Option<u32>,
    target_depth: usize,
    max_depth: usize,
    primed: bool,
    pub dropped_late: u64,
    pub dropped_overflow: u64,
    pub lost_frames: u64,
}

impl JitterBuffer {
    pub fn new(target_depth: usize, max_depth: usize) -> Self {
        Self {
            packets: BTreeMap::new(),
            next_seq: None,
            target_depth: target_depth.max(1),
            max_depth: max_depth.max(target_depth.max(2)),
            primed: false,
            dropped_late: 0,
            dropped_overflow: 0,
            lost_frames: 0,
        }
    }

    /// Insert a newly received audio packet.
    pub fn push(&mut self, packet: AudioPacket) {
        let seq = packet.header.sequence;

        if (packet.header.flags & flags::DISCONTINUITY) != 0 {
            // Sender resumed after a Mute or VAD silence gap; resync sequence
            // cleanly so the gap is not counted as lost frames.
            self.packets.clear();
            self.next_seq = Some(seq);
            self.primed = false;
        } else if let Some(expected) = self.next_seq {
            // Handle wrap-around-safe sequence comparison: if seq is behind expected, drop as late.
            if seq_before(seq, expected) {
                self.dropped_late += 1;
                return;
            }
        }

        self.packets.insert(seq, packet);

        while self.packets.len() > self.max_depth {
            if let Some((&oldest_seq, _)) = self.packets.iter().next() {
                self.packets.remove(&oldest_seq);
                self.dropped_overflow += 1;
                if let Some(expected) = self.next_seq {
                    if !seq_before(oldest_seq, expected) {
                        self.next_seq = Some(oldest_seq.wrapping_add(1));
                    }
                }
            }
        }
    }

    /// Pop the next packet in sequence order if ready.
    ///
    /// Returns `None` while initially priming or if a packet is missing (caller
    /// should conceal loss with silence / fade).
    pub fn pop(&mut self) -> Option<AudioPacket> {
        if !self.primed {
            if self.packets.len() < self.target_depth {
                return None;
            }
            self.primed = true;
            if self.next_seq.is_none() {
                self.next_seq = self.packets.keys().next().copied();
            }
        }

        let expected = self.next_seq?;
        if let Some(pkt) = self.packets.remove(&expected) {
            self.next_seq = Some(expected.wrapping_add(1));
            return Some(pkt);
        }

        // If we have newer packets buffered beyond target_depth, advance past the gap.
        if self.packets.len() >= self.target_depth {
            self.lost_frames += 1;
            self.next_seq = Some(expected.wrapping_add(1));
            return None;
        }

        // Buffer ran dry; re-prime on next burst.
        if self.packets.is_empty() {
            self.primed = false;
        }
        None
    }

    pub fn len(&self) -> usize {
        self.packets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packets.is_empty()
    }

    pub fn reset(&mut self) {
        self.packets.clear();
        self.next_seq = None;
        self.primed = false;
    }
}

/// Returns true if `a` is strictly before `b` in 32-bit wrapping sequence space.
#[inline]
fn seq_before(a: u32, b: u32) -> bool {
    let diff = b.wrapping_sub(a);
    diff > 0 && diff < (1u32 << 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::{flags, PacketHeader, PacketKind, PACKET_VERSION};

    fn make_pkt(seq: u32) -> AudioPacket {
        AudioPacket {
            header: PacketHeader {
                version: PACKET_VERSION,
                kind: PacketKind::AudioPcmI16,
                flags: flags::NONE,
                channels: 1,
                sample_rate: 48_000,
                sequence: seq,
                timestamp_ms: seq as u64 * 10,
                payload_len: 2,
            },
            payload: vec![1, 2],
        }
    }

    #[test]
    fn reorders_out_of_order_packets() {
        let mut jb = JitterBuffer::new(2, 8);
        jb.push(make_pkt(12));
        jb.push(make_pkt(10));
        jb.push(make_pkt(11));

        assert_eq!(jb.pop().unwrap().header.sequence, 10);
        assert_eq!(jb.pop().unwrap().header.sequence, 11);
        assert_eq!(jb.pop().unwrap().header.sequence, 12);
    }

    #[test]
    fn drops_late_packet() {
        let mut jb = JitterBuffer::new(2, 8);
        jb.push(make_pkt(1));
        jb.push(make_pkt(2));
        assert_eq!(jb.pop().unwrap().header.sequence, 1);
        jb.push(make_pkt(0));
        assert_eq!(jb.dropped_late, 1);
    }

    #[test]
    fn resyncs_on_discontinuity_flag() {
        let mut jb = JitterBuffer::new(2, 8);
        jb.push(make_pkt(1));
        jb.push(make_pkt(2));
        assert_eq!(jb.pop().unwrap().header.sequence, 1);

        let mut resumed = make_pkt(500);
        resumed.header.flags = flags::DISCONTINUITY;
        jb.push(resumed);
        jb.push(make_pkt(501));

        assert_eq!(jb.pop().unwrap().header.sequence, 500);
        assert_eq!(jb.lost_frames, 0);
        assert_eq!(jb.dropped_late, 0);
    }
}
