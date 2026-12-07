use opus1::{Application, Channels, OpusDecoder, OpusEncoder, SampleRate};

use crate::error::{Result, SonexError};

/// Magic bytes ("SX") identifying a Sonex UDP packet.
pub const PACKET_MAGIC: [u8; 2] = [0x53, 0x58];
/// Current wire protocol version.
pub const PACKET_VERSION: u8 = 1;
/// Fixed binary header size in bytes.
pub const HEADER_SIZE: usize = 24;
/// Maximum payload bytes per UDP packet (kept safely below typical 1500-byte MTU).
pub const MAX_PAYLOAD_BYTES: usize = 1400;

/// Wire packet type / audio codec identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketKind {
    /// Raw 16-bit signed little-endian PCM samples.
    AudioPcmI16 = 1,
    /// Raw 32-bit float little-endian PCM samples.
    AudioPcmF32 = 2,
    /// Reserved for Opus-encoded frames.
    AudioOpus = 3,
    /// NAT keep-alive packet.
    KeepAlive = 0x10,
    /// UDP hole-punch probe packet.
    Punch = 0x11,
    /// RTT latency probe (carries sender timestamp_ms).
    Ping = 0x12,
    /// Echoed RTT probe response (mirrors Ping timestamp_ms).
    Pong = 0x13,
}

impl PacketKind {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            1 => Ok(Self::AudioPcmI16),
            2 => Ok(Self::AudioPcmF32),
            3 => Ok(Self::AudioOpus),
            0x10 => Ok(Self::KeepAlive),
            0x11 => Ok(Self::Punch),
            0x12 => Ok(Self::Ping),
            0x13 => Ok(Self::Pong),
            other => Err(SonexError::InvalidPacket(format!("unknown packet kind: {other}"))),
        }
    }
}

/// Bitflags carried in the packet header.
pub mod flags {
    pub const NONE: u8 = 0;
    pub const MUTED: u8 = 1 << 0;
    pub const DISCONTINUITY: u8 = 1 << 1;
}

/// Fixed 24-byte header for full control over every audio packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub version: u8,
    pub kind: PacketKind,
    pub flags: u8,
    pub channels: u8,
    pub sample_rate: u32,
    pub sequence: u32,
    pub timestamp_ms: u64,
    pub payload_len: u16,
}

impl PacketHeader {
    /// Encode header into a 24-byte array (network / big-endian order).
    pub fn encode(&self, out: &mut [u8; HEADER_SIZE]) {
        out[0..2].copy_from_slice(&PACKET_MAGIC);
        out[2] = self.version;
        out[3] = self.kind as u8;
        out[4] = self.flags;
        out[5] = self.channels;
        out[6..10].copy_from_slice(&self.sample_rate.to_be_bytes());
        out[10..14].copy_from_slice(&self.sequence.to_be_bytes());
        out[14..22].copy_from_slice(&self.timestamp_ms.to_be_bytes());
        out[22..24].copy_from_slice(&self.payload_len.to_be_bytes());
    }

    /// Decode header from a byte slice.
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < HEADER_SIZE {
            return Err(SonexError::InvalidPacket(format!(
                "packet too short: {} < {HEADER_SIZE}",
                buf.len()
            )));
        }
        if buf[0..2] != PACKET_MAGIC {
            return Err(SonexError::InvalidPacket("bad magic bytes".into()));
        }
        let version = buf[2];
        if version != PACKET_VERSION {
            return Err(SonexError::InvalidPacket(format!(
                "unsupported protocol version: {version}"
            )));
        }
        let kind = PacketKind::from_u8(buf[3])?;
        let flags = buf[4];
        let channels = buf[5];
        let sample_rate = u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]);
        let sequence = u32::from_be_bytes([buf[10], buf[11], buf[12], buf[13]]);
        let timestamp_ms = u64::from_be_bytes([
            buf[14], buf[15], buf[16], buf[17], buf[18], buf[19], buf[20], buf[21],
        ]);
        let payload_len = u16::from_be_bytes([buf[22], buf[23]]);

        Ok(Self {
            version,
            kind,
            flags,
            channels,
            sample_rate,
            sequence,
            timestamp_ms,
            payload_len,
        })
    }
}

/// Complete decoded Sonex packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPacket {
    pub header: PacketHeader,
    pub payload: Vec<u8>,
}

impl AudioPacket {
    /// Serialize header + payload into `out`, returning total bytes written.
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<usize> {
        if self.payload.len() > u16::MAX as usize {
            return Err(SonexError::InvalidPacket("payload exceeds u16::MAX".into()));
        }
        let mut hdr = self.header;
        hdr.payload_len = self.payload.len() as u16;
        let mut hdr_bytes = [0u8; HEADER_SIZE];
        hdr.encode(&mut hdr_bytes);

        out.clear();
        out.reserve(HEADER_SIZE + self.payload.len());
        out.extend_from_slice(&hdr_bytes);
        out.extend_from_slice(&self.payload);
        Ok(out.len())
    }

    /// Deserialize a UDP datagram into an `AudioPacket`.
    pub fn decode(datagram: &[u8]) -> Result<Self> {
        let header = PacketHeader::decode(datagram)?;
        let expected_len = HEADER_SIZE + header.payload_len as usize;
        if datagram.len() < expected_len {
            return Err(SonexError::InvalidPacket(format!(
                "truncated payload: got {} bytes, expected {expected_len}",
                datagram.len()
            )));
        }
        let payload = datagram[HEADER_SIZE..expected_len].to_vec();
        Ok(Self { header, payload })
    }

    /// Build a lightweight control packet (KeepAlive or Punch).
    pub fn control(kind: PacketKind, sequence: u32, timestamp_ms: u64) -> Self {
        Self {
            header: PacketHeader {
                version: PACKET_VERSION,
                kind,
                flags: flags::NONE,
                channels: 0,
                sample_rate: 0,
                sequence,
                timestamp_ms,
                payload_len: 0,
            },
            payload: Vec::new(),
        }
    }
}

/// Pluggable audio codec abstraction so PCM can be swapped for Opus later
/// without changing the transport or jitter buffer layers.
pub trait AudioCodec: Send + Sync {
    fn kind(&self) -> PacketKind;
    fn encode_f32(&self, samples: &[f32], out: &mut Vec<u8>) -> Result<()>;
    fn decode_to_f32(&self, payload: &[u8], out: &mut Vec<f32>) -> Result<()>;
}

/// Raw 16-bit signed PCM codec (2 bytes/sample, half the bandwidth of f32).
#[derive(Debug, Default, Clone, Copy)]
pub struct PcmI16Codec;

impl AudioCodec for PcmI16Codec {
    fn kind(&self) -> PacketKind {
        PacketKind::AudioPcmI16
    }

    fn encode_f32(&self, samples: &[f32], out: &mut Vec<u8>) -> Result<()> {
        out.clear();
        out.reserve(samples.len() * 2);
        for &s in samples {
            let clamped = s.clamp(-1.0, 1.0);
            let i = (clamped * i16::MAX as f32) as i16;
            out.extend_from_slice(&i.to_le_bytes());
        }
        Ok(())
    }

    fn decode_to_f32(&self, payload: &[u8], out: &mut Vec<f32>) -> Result<()> {
        if payload.len() % 2 != 0 {
            return Err(SonexError::InvalidPacket(
                "PCM i16 payload length must be even".into(),
            ));
        }
        out.clear();
        out.reserve(payload.len() / 2);
        for chunk in payload.chunks_exact(2) {
            let i = i16::from_le_bytes([chunk[0], chunk[1]]);
            out.push(i as f32 / i16::MAX as f32);
        }
        Ok(())
    }
}

/// Raw 32-bit float PCM codec (zero conversion overhead).
#[derive(Debug, Default, Clone, Copy)]
pub struct PcmF32Codec;

impl AudioCodec for PcmF32Codec {
    fn kind(&self) -> PacketKind {
        PacketKind::AudioPcmF32
    }

    fn encode_f32(&self, samples: &[f32], out: &mut Vec<u8>) -> Result<()> {
        out.clear();
        out.reserve(samples.len() * 4);
        for &s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        Ok(())
    }

    fn decode_to_f32(&self, payload: &[u8], out: &mut Vec<f32>) -> Result<()> {
        if payload.len() % 4 != 0 {
            return Err(SonexError::InvalidPacket(
                "PCM f32 payload length must be a multiple of 4".into(),
            ));
        }
        out.clear();
        out.reserve(payload.len() / 4);
        for chunk in payload.chunks_exact(4) {
            out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        Ok(())
    }
}

fn opus_sample_rate(rate: u32) -> Result<SampleRate> {
    match rate {
        8_000 => Ok(SampleRate::Hz8000),
        12_000 => Ok(SampleRate::Hz12000),
        16_000 => Ok(SampleRate::Hz16000),
        24_000 => Ok(SampleRate::Hz24000),
        48_000 => Ok(SampleRate::Hz48000),
        other => Err(SonexError::InvalidConfig(format!(
            "Opus supports 8/12/16/24/48 kHz (got {other} Hz)"
        ))),
    }
}

fn opus_channels(ch: u8) -> Result<Channels> {
    match ch {
        1 => Ok(Channels::Mono),
        2 => Ok(Channels::Stereo),
        other => Err(SonexError::InvalidConfig(format!(
            "Opus supports 1 or 2 channels (got {other})"
        ))),
    }
}

/// Stateful Opus frame encoder (`opus1`, pure Rust RFC 6716).
pub struct OpusFrameEncoder {
    encoder: OpusEncoder,
    channels: usize,
}

impl OpusFrameEncoder {
    pub fn new(sample_rate: u32, channels: u8) -> Result<Self> {
        let sr = opus_sample_rate(sample_rate)?;
        let ch = opus_channels(channels)?;
        let encoder = OpusEncoder::new(sr, ch, Application::Voip)
            .map_err(|e| SonexError::AudioDevice(format!("Opus encoder init: {e:?}")))?;
        Ok(Self {
            encoder,
            channels: channels as usize,
        })
    }

    pub fn encode_f32(&mut self, samples: &[f32], out: &mut Vec<u8>) -> Result<()> {
        let frame_size = samples.len() / self.channels;
        out.resize(MAX_PAYLOAD_BYTES, 0);
        let len = self
            .encoder
            .encode(samples, frame_size, out)
            .map_err(|e| SonexError::AudioDevice(format!("Opus encode: {e:?}")))?;
        out.truncate(len);
        Ok(())
    }
}

/// Stateful Opus frame decoder (`opus1`, pure Rust RFC 6716).
pub struct OpusFrameDecoder {
    decoder: OpusDecoder,
    sample_rate: u32,
    channels: u8,
}

impl OpusFrameDecoder {
    pub fn new(sample_rate: u32, channels: u8) -> Result<Self> {
        let sr = opus_sample_rate(sample_rate)?;
        let ch = opus_channels(channels)?;
        let decoder = OpusDecoder::new(sr, ch)
            .map_err(|e| SonexError::AudioDevice(format!("Opus decoder init: {e:?}")))?;
        Ok(Self {
            decoder,
            sample_rate,
            channels,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u8 {
        self.channels
    }

    pub fn decode_to_f32(&mut self, payload: &[u8], out: &mut Vec<f32>) -> Result<()> {
        // Maximum Opus frame is 120 ms (5760 samples/ch at 48 kHz).
        let max_samples = (self.sample_rate as usize * 120 / 1000) * self.channels as usize;
        out.resize(max_samples, 0.0);
        let decoded_per_ch = self
            .decoder
            .decode(payload, max_samples / self.channels as usize, out)
            .map_err(|e| SonexError::AudioDevice(format!("Opus decode: {e:?}")))?;
        out.truncate(decoded_per_ch * self.channels as usize);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_packet_and_pcm_i16() {
        let codec = PcmI16Codec;
        let input = vec![0.0_f32, 0.5, -0.5, 1.0, -1.0];
        let mut payload = Vec::new();
        codec.encode_f32(&input, &mut payload).unwrap();

        let pkt = AudioPacket {
            header: PacketHeader {
                version: PACKET_VERSION,
                kind: codec.kind(),
                flags: flags::NONE,
                channels: 1,
                sample_rate: 48_000,
                sequence: 42,
                timestamp_ms: 123_456,
                payload_len: payload.len() as u16,
            },
            payload,
        };

        let mut wire = Vec::new();
        pkt.encode_into(&mut wire).unwrap();
        let decoded_pkt = AudioPacket::decode(&wire).unwrap();
        assert_eq!(decoded_pkt.header, pkt.header);

        let mut output = Vec::new();
        codec.decode_to_f32(&decoded_pkt.payload, &mut output).unwrap();
        assert_eq!(output.len(), input.len());
        for (a, b) in input.iter().zip(output.iter()) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn roundtrip_opus_frame() {
        let mut enc = OpusFrameEncoder::new(48_000, 1).unwrap();
        let mut dec = OpusFrameDecoder::new(48_000, 1).unwrap();
        let input: Vec<f32> = (0..480)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32 / 48_000.0)).sin() * 0.4)
            .collect();
        let mut encoded = Vec::new();
        enc.encode_f32(&input, &mut encoded).unwrap();
        assert!(encoded.len() < 200, "Opus frame should be compact: {}", encoded.len());

        let mut decoded = Vec::new();
        dec.decode_to_f32(&encoded, &mut decoded).unwrap();
        assert_eq!(decoded.len(), 480);
    }
}
