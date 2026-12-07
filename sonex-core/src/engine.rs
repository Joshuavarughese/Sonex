use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use tracing::{debug, warn};

use crate::audio;
use crate::error::{Result, SonexError};
use crate::jitter::JitterBuffer;
use crate::packet::{
    flags, AudioCodec, AudioPacket, OpusFrameDecoder, OpusFrameEncoder, PacketHeader, PacketKind,
    PcmF32Codec, PcmI16Codec, PACKET_VERSION,
};
use crate::transport::UdpTransport;

/// Audio wire codec selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CodecKind {
    PcmI16 = 1,
    PcmF32 = 2,
    Opus = 3,
}

/// Streaming mode for a Sonex session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamDirection {
    SendOnly = 1,
    ReceiveOnly = 2,
    Duplex = 3,
}

/// Configuration for `SonexEngine`.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub direction: StreamDirection,
    pub bind_addr: String,
    pub peer_addr: Option<SocketAddr>,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    /// Optional numeric device index (Desktop) or Android AudioDeviceInfo ID.
    pub input_device_id: Option<i32>,
    /// Optional numeric device index (Desktop) or Android AudioDeviceInfo ID.
    pub output_device_id: Option<i32>,
    pub sample_rate: u32,
    pub channels: u8,
    pub frame_duration_ms: u16,
    pub jitter_target_frames: usize,
    pub jitter_max_frames: usize,
    pub codec: CodecKind,
    /// Optional Voice Activity Detection (silence suppression).
    pub vad_enabled: bool,
    /// Peak amplitude threshold (`0.0..=1.0`, default `0.008` ~ -42 dBFS).
    pub vad_threshold: f32,
    /// Hangover duration in ms after speech stops before pausing TX.
    pub vad_hangover_ms: u32,
    /// Automatically latch `peer_addr` to the source `SocketAddr` of incoming
    /// valid Sonex packets (essential for Mobile 4G/5G Symmetric NAT -> Wi-Fi).
    pub auto_latch_peer: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            direction: StreamDirection::Duplex,
            bind_addr: "0.0.0.0:0".to_string(),
            peer_addr: None,
            input_device: None,
            output_device: None,
            input_device_id: None,
            output_device_id: None,
            sample_rate: 48_000,
            channels: 1,
            frame_duration_ms: 10,
            jitter_target_frames: 2,
            jitter_max_frames: 12,
            codec: CodecKind::PcmI16,
            vad_enabled: false,
            vad_threshold: 0.008,
            vad_hangover_ms: 300,
            auto_latch_peer: true,
        }
    }
}

/// Live runtime statistics snapshot for UI display (Dart/Flutter FFI).
#[derive(Debug, Clone, Copy)]
pub struct EngineStats {
    pub packets_sent: u64,
    pub packets_received: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub dropped_late: u64,
    pub dropped_overflow: u64,
    pub lost_frames: u64,
    /// Smoothed round-trip ping in milliseconds (`-1.0` until first Pong).
    pub ping_ms: f32,
    /// Estimated one-way audio latency in ms (RTT/2 + jitter buffer + frame size).
    pub estimated_latency_ms: f32,
    /// Normalized microphone/input peak level (`0.0..=1.0`).
    pub input_peak: f32,
    /// Normalized speaker/output peak level (`0.0..=1.0`).
    pub output_peak: f32,
    /// Current number of frames queued in the jitter buffer.
    pub jitter_depth_frames: u32,
    pub muted: bool,
}

impl Default for EngineStats {
    fn default() -> Self {
        Self {
            packets_sent: 0,
            packets_received: 0,
            bytes_sent: 0,
            bytes_received: 0,
            dropped_late: 0,
            dropped_overflow: 0,
            lost_frames: 0,
            ping_ms: -1.0,
            estimated_latency_ms: 0.0,
            input_peak: 0.0,
            output_peak: 0.0,
            jitter_depth_frames: 0,
            muted: false,
        }
    }
}

struct AtomicStats {
    packets_sent: AtomicU64,
    packets_received: AtomicU64,
    bytes_sent: AtomicU64,
    bytes_received: AtomicU64,
    dropped_late: AtomicU64,
    dropped_overflow: AtomicU64,
    lost_frames: AtomicU64,
    ping_ms_bits: AtomicU32,
    input_peak_bits: AtomicU32,
    output_peak_bits: AtomicU32,
    jitter_depth_frames: AtomicU32,
}

impl Default for AtomicStats {
    fn default() -> Self {
        Self {
            packets_sent: AtomicU64::new(0),
            packets_received: AtomicU64::new(0),
            bytes_sent: AtomicU64::new(0),
            bytes_received: AtomicU64::new(0),
            dropped_late: AtomicU64::new(0),
            dropped_overflow: AtomicU64::new(0),
            lost_frames: AtomicU64::new(0),
            ping_ms_bits: AtomicU32::new((-1.0_f32).to_bits()),
            input_peak_bits: AtomicU32::new(0.0_f32.to_bits()),
            output_peak_bits: AtomicU32::new(0.0_f32.to_bits()),
            jitter_depth_frames: AtomicU32::new(0),
        }
    }
}

/// Core low-latency P2P UDP audio streaming engine.
pub struct SonexEngine {
    config: EngineConfig,
    transport: UdpTransport,
    peer: Arc<RwLock<Option<SocketAddr>>>,
    running: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    vad_enabled: Arc<AtomicBool>,
    vad_threshold: Arc<AtomicU32>,
    vad_hangover_ms: Arc<AtomicU32>,
    input_gain: Arc<AtomicU32>,
    output_gain: Arc<AtomicU32>,
    stats: Arc<AtomicStats>,
    start_instant: Instant,
    input_stream: Option<Stream>,
    output_stream: Option<Stream>,
    workers: Vec<JoinHandle<()>>,
}

impl SonexEngine {
    /// Create a new engine and bind its UDP socket immediately so STUN discovery
    /// and hole punching can run before starting audio streams.
    pub fn new(config: EngineConfig) -> Result<Self> {
        if config.channels == 0 || config.channels > 2 {
            return Err(SonexError::InvalidConfig(
                "channels must be 1 (mono) or 2 (stereo)".into(),
            ));
        }
        if config.sample_rate < 8_000 || config.sample_rate > 192_000 {
            return Err(SonexError::InvalidConfig(
                "sample_rate must be between 8000 and 192000".into(),
            ));
        }
        if config.frame_duration_ms == 0 || config.frame_duration_ms > 100 {
            return Err(SonexError::InvalidConfig(
                "frame_duration_ms must be between 1 and 100".into(),
            ));
        }

        let transport = UdpTransport::bind(&config.bind_addr)?;
        let peer = Arc::new(RwLock::new(config.peer_addr));

        let vad_enabled = Arc::new(AtomicBool::new(config.vad_enabled));
        let vad_threshold = Arc::new(AtomicU32::new(config.vad_threshold.clamp(0.0, 1.0).to_bits()));
        let vad_hangover_ms = Arc::new(AtomicU32::new(config.vad_hangover_ms));

        Ok(Self {
            config,
            transport,
            peer,
            running: Arc::new(AtomicBool::new(false)),
            muted: Arc::new(AtomicBool::new(false)),
            vad_enabled,
            vad_threshold,
            vad_hangover_ms,
            input_gain: Arc::new(AtomicU32::new(1.0_f32.to_bits())),
            output_gain: Arc::new(AtomicU32::new(1.0_f32.to_bits())),
            stats: Arc::new(AtomicStats::default()),
            start_instant: Instant::now(),
            input_stream: None,
            output_stream: None,
            workers: Vec::new(),
        })
    }

    pub fn set_codec(&mut self, codec: CodecKind) {
        self.config.codec = codec;
        if codec == CodecKind::Opus && self.config.sample_rate == 44_100 {
            self.config.sample_rate = 48_000;
        }
    }

    pub fn set_vad(&self, enabled: bool, threshold: f32, hangover_ms: u32) {
        self.vad_enabled.store(enabled, Ordering::Relaxed);
        self.vad_threshold
            .store(threshold.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.vad_hangover_ms.store(hangover_ms, Ordering::Relaxed);
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.transport.local_addr()
    }

    pub fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer.read().ok().and_then(|g| *g)
    }

    pub fn set_peer(&self, addr: SocketAddr) {
        if let Ok(mut guard) = self.peer.write() {
            *guard = Some(addr);
        }
    }

    pub fn set_input_gain(&self, gain: f32) {
        self.input_gain
            .store(gain.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_output_gain(&self, gain: f32) {
        self.output_gain
            .store(gain.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_input_device(&mut self, id: Option<i32>, name: Option<String>) {
        self.config.input_device_id = id;
        self.config.input_device = name;
    }

    pub fn set_output_device(&mut self, id: Option<i32>, name: Option<String>) {
        self.config.output_device_id = id;
        self.config.output_device = name;
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn discover_public_addr(
        &self,
        servers: &[&str],
        per_server_timeout: Duration,
    ) -> Result<(SocketAddr, String)> {
        self.transport
            .discover_public_addr(servers, per_server_timeout)
    }

    pub fn discover_ipv6_addr(
        &self,
        servers: &[&str],
        per_server_timeout: Duration,
    ) -> Result<(SocketAddr, String)> {
        self.transport
            .discover_ipv6_addr(servers, per_server_timeout)
    }

    pub fn probe_nat(&self, timeout: Duration) -> Result<crate::stun::NatReport> {
        self.transport.probe_nat(timeout)
    }

    pub fn punch(&self, peer: SocketAddr, attempts: u32, interval: Duration) -> Result<()> {
        self.transport.punch(peer, attempts, interval)
    }

    pub fn punch_smart(
        &self,
        peer: SocketAddr,
        stride: i32,
        window: u16,
        attempts: u32,
        interval: Duration,
    ) -> Result<()> {
        self.transport
            .punch_smart(peer, stride, window, attempts, interval)
    }

    pub fn stats(&self) -> EngineStats {
        let ping_ms = f32::from_bits(self.stats.ping_ms_bits.load(Ordering::Relaxed));
        let jitter_depth_frames = self.stats.jitter_depth_frames.load(Ordering::Relaxed);
        let frame_ms = self.config.frame_duration_ms as f32;
        let network_one_way = if ping_ms >= 0.0 { ping_ms * 0.5 } else { 0.0 };
        let estimated_latency_ms =
            network_one_way + (jitter_depth_frames as f32 * frame_ms) + frame_ms;

        EngineStats {
            packets_sent: self.stats.packets_sent.load(Ordering::Relaxed),
            packets_received: self.stats.packets_received.load(Ordering::Relaxed),
            bytes_sent: self.stats.bytes_sent.load(Ordering::Relaxed),
            bytes_received: self.stats.bytes_received.load(Ordering::Relaxed),
            dropped_late: self.stats.dropped_late.load(Ordering::Relaxed),
            dropped_overflow: self.stats.dropped_overflow.load(Ordering::Relaxed),
            lost_frames: self.stats.lost_frames.load(Ordering::Relaxed),
            ping_ms,
            estimated_latency_ms,
            input_peak: f32::from_bits(self.stats.input_peak_bits.load(Ordering::Relaxed)),
            output_peak: f32::from_bits(self.stats.output_peak_bits.load(Ordering::Relaxed)),
            jitter_depth_frames,
            muted: self.is_muted(),
        }
    }

    /// Start audio capture/playback and UDP send/receive worker threads.
    pub fn start(&mut self) -> Result<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(SonexError::AlreadyRunning);
        }

        // Use a short read timeout so the receive thread can observe `running == false`.
        self.transport
            .set_read_timeout(Some(Duration::from_millis(50)))?;

        let samples_per_frame = (self.config.sample_rate as usize
            * self.config.frame_duration_ms as usize
            / 1000)
            * self.config.channels as usize;
        let ring_capacity = samples_per_frame * 32;

        if matches!(
            self.config.direction,
            StreamDirection::SendOnly | StreamDirection::Duplex
        ) {
            if let Err(e) = self.start_sender(samples_per_frame, ring_capacity) {
                self.stop();
                return Err(e);
            }
        }

        if matches!(
            self.config.direction,
            StreamDirection::ReceiveOnly | StreamDirection::Duplex
        ) {
            if let Err(e) = self.start_receiver(samples_per_frame, ring_capacity) {
                self.stop();
                return Err(e);
            }
        }

        Ok(())
    }

    fn start_sender(&mut self, samples_per_frame: usize, ring_capacity: usize) -> Result<()> {
        let device = audio::select_input_device_by_id_or_name(
            self.config.input_device_id,
            self.config.input_device.as_deref(),
        )?;
        let (hw_cfg, hw_fmt) = audio::pick_input_config(
            &device,
            self.config.sample_rate,
            self.config.channels as u16,
        )?;
        let hw_rate = hw_cfg.sample_rate.0;
        let hw_ch = hw_cfg.channels as usize;
        let target_rate = self.config.sample_rate;
        let target_ch = self.config.channels as usize;

        let rb = HeapRb::<f32>::new(ring_capacity);
        let (mut prod, mut cons) = rb.split();
        let muted_flag = Arc::clone(&self.muted);
        let in_gain = Arc::clone(&self.input_gain);
        let stats_cb = Arc::clone(&self.stats);
        let mut resampler_f32 = audio::StatefulResampler::new(hw_rate, hw_ch, target_rate, target_ch);
        let mut resampler_i16 = audio::StatefulResampler::new(hw_rate, hw_ch, target_rate, target_ch);
        let mut scratch_f32 = Vec::with_capacity(samples_per_frame * 2);
        let mut scratch_i16 = Vec::with_capacity(samples_per_frame * 2);

        let err_fn = |err| warn!("audio input stream error: {err}");
        let stream = match hw_fmt {
            SampleFormat::F32 => device.build_input_stream(
                &hw_cfg,
                move |data: &[f32], _| {
                    let gain = f32::from_bits(in_gain.load(Ordering::Relaxed));
                    let muted = muted_flag.load(Ordering::Relaxed);
                    let peak = if muted {
                        0.0
                    } else {
                        (audio::compute_peak(data) * gain).min(1.0)
                    };
                    stats_cb
                        .input_peak_bits
                        .store(peak.to_bits(), Ordering::Relaxed);
                    push_resampled_input(
                        data,
                        &mut resampler_f32,
                        &mut scratch_f32,
                        muted,
                        gain,
                        &mut prod,
                    );
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &hw_cfg,
                move |data: &[i16], _| {
                    let gain = f32::from_bits(in_gain.load(Ordering::Relaxed));
                    let muted = muted_flag.load(Ordering::Relaxed);
                    let mut tmp = Vec::with_capacity(data.len());
                    for &s in data {
                        tmp.push(s as f32 / i16::MAX as f32);
                    }
                    let peak = if muted {
                        0.0
                    } else {
                        (audio::compute_peak(&tmp) * gain).min(1.0)
                    };
                    stats_cb
                        .input_peak_bits
                        .store(peak.to_bits(), Ordering::Relaxed);
                    push_resampled_input(
                        &tmp,
                        &mut resampler_i16,
                        &mut scratch_i16,
                        muted,
                        gain,
                        &mut prod,
                    );
                },
                err_fn,
                None,
            ),
            other => {
                return Err(SonexError::AudioDevice(format!(
                    "unsupported input sample format: {other:?}"
                )))
            }
        }
        .map_err(|e| SonexError::AudioDevice(e.to_string()))?;

        stream
            .play()
            .map_err(|e| SonexError::AudioDevice(e.to_string()))?;
        self.input_stream = Some(stream);

        let running = Arc::clone(&self.running);
        let transport = self.transport.clone();
        let peer_lock = Arc::clone(&self.peer);
        let stats = Arc::clone(&self.stats);
        let muted = Arc::clone(&self.muted);
        let vad_enabled = Arc::clone(&self.vad_enabled);
        let vad_threshold = Arc::clone(&self.vad_threshold);
        let vad_hangover_ms = Arc::clone(&self.vad_hangover_ms);
        let codec_kind = self.config.codec;
        let channels = self.config.channels;
        let sample_rate = self.config.sample_rate;
        let start_time = self.start_instant;

        let mut opus_enc = if codec_kind == CodecKind::Opus {
            Some(OpusFrameEncoder::new(sample_rate, channels)?)
        } else {
            None
        };

        let handle = thread::Builder::new()
            .name("sonex-udp-tx".into())
            .spawn(move || {
                let pcm_codec: Box<dyn AudioCodec> = if codec_kind == CodecKind::PcmF32 {
                    Box::new(PcmF32Codec)
                } else {
                    Box::new(PcmI16Codec)
                };
                let packet_kind = match codec_kind {
                    CodecKind::PcmI16 => PacketKind::AudioPcmI16,
                    CodecKind::PcmF32 => PacketKind::AudioPcmF32,
                    CodecKind::Opus => PacketKind::AudioOpus,
                };
                let mut frame = vec![0.0_f32; samples_per_frame];
                let mut payload = Vec::with_capacity(samples_per_frame * 4);
                let mut wire = Vec::with_capacity(samples_per_frame * 4 + 32);
                let mut seq: u32 = 0;
                let mut ping_seq: u32 = 0;
                let mut last_ping = Instant::now() - Duration::from_secs(1);
                let mut last_voice = Instant::now() - Duration::from_secs(10);
                let mut discontinuity_pending = false;

                while running.load(Ordering::Relaxed) {
                    if let Some(peer) = peer_lock.read().ok().and_then(|g| *g) {
                        if last_ping.elapsed() >= Duration::from_millis(500) {
                            let ping_pkt = AudioPacket::control(
                                PacketKind::Ping,
                                ping_seq,
                                start_time.elapsed().as_millis() as u64,
                            );
                            let _ = transport.send_packet(&ping_pkt, peer, &mut wire);
                            ping_seq = ping_seq.wrapping_add(1);
                            last_ping = Instant::now();
                        }
                    }

                    if cons.occupied_len() < samples_per_frame {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    let read = cons.pop_slice(&mut frame);
                    if read < samples_per_frame {
                        continue;
                    }

                    // Skip on Mute (always active in main stream to save bandwidth).
                    if muted.load(Ordering::Relaxed) {
                        discontinuity_pending = true;
                        continue;
                    }

                    // Optional VAD + Hangover silence suppression.
                    if vad_enabled.load(Ordering::Relaxed) {
                        let threshold = f32::from_bits(vad_threshold.load(Ordering::Relaxed));
                        let hangover = vad_hangover_ms.load(Ordering::Relaxed) as u128;
                        let peak = audio::compute_peak(&frame);
                        if peak >= threshold {
                            last_voice = Instant::now();
                        } else if last_voice.elapsed().as_millis() > hangover {
                            discontinuity_pending = true;
                            continue;
                        }
                    }

                    let peer_addr = peer_lock.read().ok().and_then(|g| *g);
                    let Some(peer) = peer_addr else {
                        continue;
                    };

                    let enc_ok = if let Some(ref mut enc) = opus_enc {
                        enc.encode_f32(&frame, &mut payload).is_ok()
                    } else {
                        pcm_codec.encode_f32(&frame, &mut payload).is_ok()
                    };
                    if !enc_ok {
                        continue;
                    }

                    let pkt_flags = if discontinuity_pending {
                        discontinuity_pending = false;
                        flags::DISCONTINUITY
                    } else {
                        flags::NONE
                    };

                    let pkt = AudioPacket {
                        header: PacketHeader {
                            version: PACKET_VERSION,
                            kind: packet_kind,
                            flags: pkt_flags,
                            channels,
                            sample_rate,
                            sequence: seq,
                            timestamp_ms: start_time.elapsed().as_millis() as u64,
                            payload_len: payload.len() as u16,
                        },
                        payload: payload.clone(),
                    };

                    match transport.send_packet(&pkt, peer, &mut wire) {
                        Ok(sent) => {
                            stats.packets_sent.fetch_add(1, Ordering::Relaxed);
                            stats.bytes_sent.fetch_add(sent as u64, Ordering::Relaxed);
                            seq = seq.wrapping_add(1);
                        }
                        Err(e) => {
                            debug!("udp send error: {e}");
                        }
                    }
                }
            })
            .map_err(SonexError::Network)?;

        self.workers.push(handle);

        // In SendOnly mode, `start_receiver` does not run; spawn a lightweight
        // control receiver so Ping/Pong RTT and Punch acks still work both ways.
        if self.config.direction == StreamDirection::SendOnly {
            let running_ctrl = Arc::clone(&self.running);
            let transport_ctrl = self.transport.clone();
            let stats_ctrl = Arc::clone(&self.stats);
            let start_ctrl = self.start_instant;
            let ctrl_handle = thread::Builder::new()
                .name("sonex-udp-ctrl-rx".into())
                .spawn(move || {
                    let mut buf = [0u8; 512];
                    let mut wire = Vec::with_capacity(64);
                    while running_ctrl.load(Ordering::Relaxed) {
                        match transport_ctrl.recv_packet(&mut buf) {
                            Ok((pkt, from)) => match pkt.header.kind {
                                PacketKind::Ping => {
                                    let pong = AudioPacket::control(
                                        PacketKind::Pong,
                                        pkt.header.sequence,
                                        pkt.header.timestamp_ms,
                                    );
                                    let _ = transport_ctrl.send_packet(&pong, from, &mut wire);
                                }
                                PacketKind::Pong => {
                                    let now_ms = start_ctrl.elapsed().as_millis() as u64;
                                    let rtt =
                                        now_ms.saturating_sub(pkt.header.timestamp_ms) as f32;
                                    let prev = f32::from_bits(
                                        stats_ctrl.ping_ms_bits.load(Ordering::Relaxed),
                                    );
                                    let smoothed = if prev < 0.0 {
                                        rtt
                                    } else {
                                        prev * 0.7 + rtt * 0.3
                                    };
                                    stats_ctrl
                                        .ping_ms_bits
                                        .store(smoothed.to_bits(), Ordering::Relaxed);
                                }
                                PacketKind::Punch => {
                                    let _ = transport_ctrl.punch(from, 1, Duration::ZERO);
                                }
                                _ => {}
                            },
                            Err(_) => {}
                        }
                    }
                })
                .map_err(SonexError::Network)?;
            self.workers.push(ctrl_handle);
        }

        Ok(())
    }

    fn start_receiver(&mut self, samples_per_frame: usize, ring_capacity: usize) -> Result<()> {
        let device = audio::select_output_device_by_id_or_name(
            self.config.output_device_id,
            self.config.output_device.as_deref(),
        )?;
        let (hw_cfg, hw_fmt) = audio::pick_output_config(
            &device,
            self.config.sample_rate,
            self.config.channels as u16,
        )?;
        let hw_rate = hw_cfg.sample_rate.0;
        let hw_ch = hw_cfg.channels as usize;
        let src_rate = self.config.sample_rate;
        let src_ch = self.config.channels as usize;

        let rb = HeapRb::<f32>::new(ring_capacity);
        let (mut prod, mut cons) = rb.split();
        let out_gain = Arc::clone(&self.output_gain);
        let stats_cb = Arc::clone(&self.stats);

        let err_fn = |err| warn!("audio output stream error: {err}");
        let stream = match hw_fmt {
            SampleFormat::F32 => device.build_output_stream(
                &hw_cfg,
                move |data: &mut [f32], _| {
                    let gain = f32::from_bits(out_gain.load(Ordering::Relaxed));
                    let popped = cons.pop_slice(data);
                    for s in &mut data[..popped] {
                        *s = (*s * gain).clamp(-1.0, 1.0);
                    }
                    if popped < data.len() {
                        data[popped..].fill(0.0);
                    }
                    let peak = audio::compute_peak(&data[..popped]);
                    stats_cb
                        .output_peak_bits
                        .store(peak.to_bits(), Ordering::Relaxed);
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_output_stream(
                &hw_cfg,
                move |data: &mut [i16], _| {
                    let gain = f32::from_bits(out_gain.load(Ordering::Relaxed));
                    let mut tmp = vec![0.0_f32; data.len()];
                    let popped = cons.pop_slice(&mut tmp);
                    for i in 0..popped {
                        let s = (tmp[i] * gain).clamp(-1.0, 1.0);
                        tmp[i] = s;
                        data[i] = (s * i16::MAX as f32) as i16;
                    }
                    if popped < data.len() {
                        data[popped..].fill(0);
                    }
                    let peak = audio::compute_peak(&tmp[..popped]);
                    stats_cb
                        .output_peak_bits
                        .store(peak.to_bits(), Ordering::Relaxed);
                },
                err_fn,
                None,
            ),
            other => {
                return Err(SonexError::AudioDevice(format!(
                    "unsupported output sample format: {other:?}"
                )))
            }
        }
        .map_err(|e| SonexError::AudioDevice(e.to_string()))?;

        stream
            .play()
            .map_err(|e| SonexError::AudioDevice(e.to_string()))?;
        self.output_stream = Some(stream);

        let running = Arc::clone(&self.running);
        let transport = self.transport.clone();
        let peer_lock = Arc::clone(&self.peer);
        let auto_latch = self.config.auto_latch_peer;
        let stats = Arc::clone(&self.stats);
        let target_depth = self.config.jitter_target_frames;
        let max_depth = self.config.jitter_max_frames;
        let start_time = self.start_instant;
        let is_recv_only = self.config.direction == StreamDirection::ReceiveOnly;

        let handle = thread::Builder::new()
            .name("sonex-udp-rx".into())
            .spawn(move || {
                let mut recv_buf = vec![0u8; 4096];
                let mut wire = Vec::with_capacity(64);
                let mut jb = JitterBuffer::new(target_depth, max_depth);
                let mut decoded = Vec::with_capacity(samples_per_frame);
                let mut resampled = Vec::with_capacity(samples_per_frame * 2);
                let i16_codec = PcmI16Codec;
                let f32_codec = PcmF32Codec;
                let mut opus_dec: Option<OpusFrameDecoder> = None;
                let mut cur_src_rate = src_rate;
                let mut cur_src_ch = src_ch;
                let mut resampler =
                    audio::StatefulResampler::new(cur_src_rate, cur_src_ch, hw_rate, hw_ch);
                let mut ping_seq: u32 = 0;
                let mut last_ping = Instant::now() - Duration::from_secs(1);

                while running.load(Ordering::Relaxed) {
                    if is_recv_only && last_ping.elapsed() >= Duration::from_millis(500) {
                        if let Some(peer) = peer_lock.read().ok().and_then(|g| *g) {
                            let ping_pkt = AudioPacket::control(
                                PacketKind::Ping,
                                ping_seq,
                                start_time.elapsed().as_millis() as u64,
                            );
                            let _ = transport.send_packet(&ping_pkt, peer, &mut wire);
                            ping_seq = ping_seq.wrapping_add(1);
                            last_ping = Instant::now();
                        }
                    }

                    match transport.recv_packet(&mut recv_buf) {
                        Ok((pkt, from)) => {
                            let bytes = 24 + pkt.payload.len() as u64;
                            stats.packets_received.fetch_add(1, Ordering::Relaxed);
                            stats.bytes_received.fetch_add(bytes, Ordering::Relaxed);

                            if auto_latch {
                                if let Ok(mut guard) = peer_lock.write() {
                                    if *guard != Some(from) {
                                        *guard = Some(from);
                                    }
                                }
                            }

                            match pkt.header.kind {
                                PacketKind::AudioPcmI16
                                | PacketKind::AudioPcmF32
                                | PacketKind::AudioOpus => {
                                    jb.push(pkt);
                                }
                                PacketKind::Punch => {
                                    // Reply with a single punch ack so the sender's NAT opens too.
                                    let _ = transport.punch(from, 1, Duration::ZERO);
                                }
                                PacketKind::Ping => {
                                    let pong = AudioPacket::control(
                                        PacketKind::Pong,
                                        pkt.header.sequence,
                                        pkt.header.timestamp_ms,
                                    );
                                    let _ = transport.send_packet(&pong, from, &mut wire);
                                }
                                PacketKind::Pong => {
                                    let now_ms = start_time.elapsed().as_millis() as u64;
                                    let rtt = now_ms.saturating_sub(pkt.header.timestamp_ms) as f32;
                                    let prev = f32::from_bits(
                                        stats.ping_ms_bits.load(Ordering::Relaxed),
                                    );
                                    let smoothed = if prev < 0.0 {
                                        rtt
                                    } else {
                                        prev * 0.7 + rtt * 0.3
                                    };
                                    stats
                                        .ping_ms_bits
                                        .store(smoothed.to_bits(), Ordering::Relaxed);
                                }
                                PacketKind::KeepAlive => {}
                            }
                        }
                        Err(SonexError::Network(ref e))
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut => {}
                        Err(e) => {
                            debug!("udp recv error: {e}");
                        }
                    }

                    while let Some(pkt) = jb.pop() {
                        let res = match pkt.header.kind {
                            PacketKind::AudioPcmI16 => {
                                i16_codec.decode_to_f32(&pkt.payload, &mut decoded)
                            }
                            PacketKind::AudioPcmF32 => {
                                f32_codec.decode_to_f32(&pkt.payload, &mut decoded)
                            }
                            PacketKind::AudioOpus => {
                                let r = pkt.header.sample_rate;
                                let c = pkt.header.channels;
                                let need_new = opus_dec
                                    .as_ref()
                                    .map(|d| d.sample_rate() != r || d.channels() != c)
                                    .unwrap_or(true);
                                if need_new {
                                    opus_dec = OpusFrameDecoder::new(r, c).ok();
                                }
                                if let Some(ref mut dec) = opus_dec {
                                    dec.decode_to_f32(&pkt.payload, &mut decoded)
                                } else {
                                    Ok(())
                                }
                            }
                            _ => Ok(()),
                        };
                        if res.is_ok() {
                            let pkt_rate = pkt.header.sample_rate.max(8000);
                            let pkt_ch = (pkt.header.channels as usize).max(1);
                            if pkt_rate != cur_src_rate || pkt_ch != cur_src_ch {
                                cur_src_rate = pkt_rate;
                                cur_src_ch = pkt_ch;
                                resampler = audio::StatefulResampler::new(
                                    cur_src_rate,
                                    cur_src_ch,
                                    hw_rate,
                                    hw_ch,
                                );
                            }
                            resampler.process(&decoded, &mut resampled);
                            let _ = prod.push_slice(&resampled);
                        }
                    }

                    stats
                        .dropped_late
                        .store(jb.dropped_late, Ordering::Relaxed);
                    stats
                        .dropped_overflow
                        .store(jb.dropped_overflow, Ordering::Relaxed);
                    stats.lost_frames.store(jb.lost_frames, Ordering::Relaxed);
                    stats
                        .jitter_depth_frames
                        .store(jb.len() as u32, Ordering::Relaxed);
                }
            })
            .map_err(SonexError::Network)?;

        self.workers.push(handle);
        Ok(())
    }

    /// Stop all audio streams and UDP worker threads cleanly.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.input_stream.take();
        self.output_stream.take();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for SonexEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn push_resampled_input<P: Producer<Item = f32>>(
    data: &[f32],
    resampler: &mut audio::StatefulResampler,
    resampled: &mut Vec<f32>,
    muted: bool,
    gain: f32,
    prod: &mut P,
) {
    resampler.process(data, resampled);
    if muted {
        resampled.fill(0.0);
    } else if (gain - 1.0).abs() > f32::EPSILON {
        for s in resampled.iter_mut() {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
    }
    let _ = prod.push_slice(resampled);
}
