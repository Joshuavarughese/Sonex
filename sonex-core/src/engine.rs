use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    flags, AudioCodec, AudioPacket, PacketHeader, PacketKind, PcmF32Codec, PcmI16Codec,
    PACKET_VERSION,
};
use crate::transport::UdpTransport;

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
    pub sample_rate: u32,
    pub channels: u8,
    pub frame_duration_ms: u16,
    pub jitter_target_frames: usize,
    pub jitter_max_frames: usize,
    pub use_pcm_f32: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            direction: StreamDirection::Duplex,
            bind_addr: "0.0.0.0:0".to_string(),
            peer_addr: None,
            input_device: None,
            output_device: None,
            sample_rate: 48_000,
            channels: 1,
            frame_duration_ms: 10,
            jitter_target_frames: 2,
            jitter_max_frames: 12,
            use_pcm_f32: false,
        }
    }
}

/// Live runtime statistics snapshot.
#[derive(Debug, Default, Clone, Copy)]
pub struct EngineStats {
    pub packets_sent: u64,
    pub packets_received: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub dropped_late: u64,
    pub dropped_overflow: u64,
    pub lost_frames: u64,
    pub muted: bool,
}

#[derive(Default)]
struct AtomicStats {
    packets_sent: AtomicU64,
    packets_received: AtomicU64,
    bytes_sent: AtomicU64,
    bytes_received: AtomicU64,
    dropped_late: AtomicU64,
    dropped_overflow: AtomicU64,
    lost_frames: AtomicU64,
}

/// Core low-latency P2P UDP audio streaming engine.
pub struct SonexEngine {
    config: EngineConfig,
    transport: UdpTransport,
    peer: Arc<RwLock<Option<SocketAddr>>>,
    running: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    stats: Arc<AtomicStats>,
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

        Ok(Self {
            config,
            transport,
            peer,
            running: Arc::new(AtomicBool::new(false)),
            muted: Arc::new(AtomicBool::new(false)),
            stats: Arc::new(AtomicStats::default()),
            input_stream: None,
            output_stream: None,
            workers: Vec::new(),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.transport.local_addr()
    }

    pub fn set_peer(&self, addr: SocketAddr) {
        if let Ok(mut guard) = self.peer.write() {
            *guard = Some(addr);
        }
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

    pub fn punch(&self, peer: SocketAddr, attempts: u32, interval: Duration) -> Result<()> {
        self.transport.punch(peer, attempts, interval)
    }

    pub fn stats(&self) -> EngineStats {
        EngineStats {
            packets_sent: self.stats.packets_sent.load(Ordering::Relaxed),
            packets_received: self.stats.packets_received.load(Ordering::Relaxed),
            bytes_sent: self.stats.bytes_sent.load(Ordering::Relaxed),
            bytes_received: self.stats.bytes_received.load(Ordering::Relaxed),
            dropped_late: self.stats.dropped_late.load(Ordering::Relaxed),
            dropped_overflow: self.stats.dropped_overflow.load(Ordering::Relaxed),
            lost_frames: self.stats.lost_frames.load(Ordering::Relaxed),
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
        let device = audio::select_input_device(self.config.input_device.as_deref())?;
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

        let err_fn = |err| warn!("audio input stream error: {err}");
        let stream = match hw_fmt {
            SampleFormat::F32 => device.build_input_stream(
                &hw_cfg,
                move |data: &[f32], _| {
                    push_resampled_input(
                        data,
                        hw_rate,
                        hw_ch,
                        target_rate,
                        target_ch,
                        muted_flag.load(Ordering::Relaxed),
                        &mut prod,
                    );
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &hw_cfg,
                move |data: &[i16], _| {
                    let mut tmp = Vec::with_capacity(data.len());
                    for &s in data {
                        tmp.push(s as f32 / i16::MAX as f32);
                    }
                    push_resampled_input(
                        &tmp,
                        hw_rate,
                        hw_ch,
                        target_rate,
                        target_ch,
                        muted_flag.load(Ordering::Relaxed),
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
        let use_f32 = self.config.use_pcm_f32;
        let channels = self.config.channels;
        let sample_rate = self.config.sample_rate;

        let handle = thread::Builder::new()
            .name("sonex-udp-tx".into())
            .spawn(move || {
                let codec: Box<dyn AudioCodec> = if use_f32 {
                    Box::new(PcmF32Codec)
                } else {
                    Box::new(PcmI16Codec)
                };
                let mut frame = vec![0.0_f32; samples_per_frame];
                let mut payload = Vec::with_capacity(samples_per_frame * 4);
                let mut wire = Vec::with_capacity(samples_per_frame * 4 + 32);
                let mut seq: u32 = 0;
                let start_time = Instant::now();

                while running.load(Ordering::Relaxed) {
                    if cons.occupied_len() < samples_per_frame {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    let read = cons.pop_slice(&mut frame);
                    if read < samples_per_frame {
                        continue;
                    }

                    let peer_addr = peer_lock.read().ok().and_then(|g| *g);
                    let Some(peer) = peer_addr else {
                        continue;
                    };

                    if codec.encode_f32(&frame, &mut payload).is_err() {
                        continue;
                    }

                    let pkt = AudioPacket {
                        header: PacketHeader {
                            version: PACKET_VERSION,
                            kind: codec.kind(),
                            flags: if muted.load(Ordering::Relaxed) {
                                flags::MUTED
                            } else {
                                flags::NONE
                            },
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
        Ok(())
    }

    fn start_receiver(&mut self, samples_per_frame: usize, ring_capacity: usize) -> Result<()> {
        let device = audio::select_output_device(self.config.output_device.as_deref())?;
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

        let err_fn = |err| warn!("audio output stream error: {err}");
        let stream = match hw_fmt {
            SampleFormat::F32 => device.build_output_stream(
                &hw_cfg,
                move |data: &mut [f32], _| {
                    let popped = cons.pop_slice(data);
                    if popped < data.len() {
                        data[popped..].fill(0.0);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_output_stream(
                &hw_cfg,
                move |data: &mut [i16], _| {
                    let mut tmp = vec![0.0_f32; data.len()];
                    let popped = cons.pop_slice(&mut tmp);
                    for i in 0..popped {
                        data[i] = (tmp[i].clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    }
                    if popped < data.len() {
                        data[popped..].fill(0);
                    }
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
        let stats = Arc::clone(&self.stats);
        let target_depth = self.config.jitter_target_frames;
        let max_depth = self.config.jitter_max_frames;

        let handle = thread::Builder::new()
            .name("sonex-udp-rx".into())
            .spawn(move || {
                let mut recv_buf = vec![0u8; 4096];
                let mut jb = JitterBuffer::new(target_depth, max_depth);
                let mut decoded = Vec::with_capacity(samples_per_frame);
                let mut resampled = Vec::with_capacity(samples_per_frame * 2);
                let i16_codec = PcmI16Codec;
                let f32_codec = PcmF32Codec;

                while running.load(Ordering::Relaxed) {
                    match transport.recv_packet(&mut recv_buf) {
                        Ok((pkt, _from)) => {
                            let bytes = 24 + pkt.payload.len() as u64;
                            stats.packets_received.fetch_add(1, Ordering::Relaxed);
                            stats.bytes_received.fetch_add(bytes, Ordering::Relaxed);

                            match pkt.header.kind {
                                PacketKind::AudioPcmI16 | PacketKind::AudioPcmF32 => {
                                    jb.push(pkt);
                                }
                                PacketKind::KeepAlive | PacketKind::Punch => {
                                    // Control packet acknowledged; no audio to buffer.
                                }
                                PacketKind::AudioOpus => {
                                    // Reserved for Stage 2/Opus codec integration.
                                }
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
                            _ => Ok(()),
                        };
                        if res.is_ok() {
                            audio::resample_and_remix(
                                &decoded,
                                src_rate,
                                src_ch,
                                hw_rate,
                                hw_ch,
                                &mut resampled,
                            );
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
    hw_rate: u32,
    hw_ch: usize,
    target_rate: u32,
    target_ch: usize,
    muted: bool,
    prod: &mut P,
) {
    if muted {
        let dst_frames =
            ((data.len() / hw_ch.max(1)) as u64 * target_rate as u64 / hw_rate.max(1) as u64)
                .max(1) as usize;
        let zeros = vec![0.0_f32; dst_frames * target_ch];
        let _ = prod.push_slice(&zeros);
        return;
    }

    if hw_rate == target_rate && hw_ch == target_ch {
        let _ = prod.push_slice(data);
    } else {
        let mut resampled = Vec::with_capacity(data.len());
        audio::resample_and_remix(data, hw_rate, hw_ch, target_rate, target_ch, &mut resampled);
        let _ = prod.push_slice(&resampled);
    }
}
