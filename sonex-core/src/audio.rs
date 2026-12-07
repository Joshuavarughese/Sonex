use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, StreamConfig, SupportedStreamConfig};

use crate::error::{Result, SonexError};

/// Metadata describing a local audio input or output device.
#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub index: usize,
    pub name: String,
    pub is_default: bool,
    pub is_input: bool,
    pub is_output: bool,
}

/// Enumerate all available audio input devices on the default host.
pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok());

    let devices = host
        .input_devices()
        .map_err(|e| SonexError::AudioDevice(e.to_string()))?;

    let mut out = Vec::new();
    for (index, dev) in devices.enumerate() {
        let name = dev.name().unwrap_or_else(|_| format!("Input #{index}"));
        let is_default = default_name.as_deref() == Some(name.as_str());
        out.push(AudioDeviceInfo {
            index,
            name,
            is_default,
            is_input: true,
            is_output: false,
        });
    }
    Ok(out)
}

/// Enumerate all available audio output devices on the default host.
pub fn list_output_devices() -> Result<Vec<AudioDeviceInfo>> {
    let host = cpal::default_host();
    let default_name = host
        .default_output_device()
        .and_then(|d| d.name().ok());

    let devices = host
        .output_devices()
        .map_err(|e| SonexError::AudioDevice(e.to_string()))?;

    let mut out = Vec::new();
    for (index, dev) in devices.enumerate() {
        let name = dev.name().unwrap_or_else(|_| format!("Output #{index}"));
        let is_default = default_name.as_deref() == Some(name.as_str());
        out.push(AudioDeviceInfo {
            index,
            name,
            is_default,
            is_input: false,
            is_output: true,
        });
    }
    Ok(out)
}

/// Select an input device by exact/substring name, or return the system default.
pub fn select_input_device(name: Option<&str>) -> Result<Device> {
    select_input_device_by_id_or_name(None, name)
}

/// Select an input device by numeric index (if `>= 0`) or name, falling back to default.
pub fn select_input_device_by_id_or_name(
    device_id: Option<i32>,
    name: Option<&str>,
) -> Result<Device> {
    let host = cpal::default_host();
    #[cfg(target_os = "android")]
    {
        let _ = (device_id, name);
        return host
            .default_input_device()
            .ok_or_else(|| SonexError::AudioDevice("no default input device".into()));
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(id) = device_id.filter(|&i| i >= 0) {
            let mut devices = host
                .input_devices()
                .map_err(|e| SonexError::AudioDevice(e.to_string()))?;
            if let Some(dev) = devices.nth(id as usize) {
                return Ok(dev);
            }
            return Err(SonexError::AudioDevice(format!(
                "input device id not found: {id}"
            )));
        }
        match name {
            None | Some("") => host
                .default_input_device()
                .ok_or_else(|| SonexError::AudioDevice("no default input device".into())),
            Some(target) => {
                let mut devices = host
                    .input_devices()
                    .map_err(|e| SonexError::AudioDevice(e.to_string()))?;
                devices
                    .find(|d| {
                        d.name()
                            .map(|n| n == target || n.contains(target))
                            .unwrap_or(false)
                    })
                    .ok_or_else(|| {
                        SonexError::AudioDevice(format!("input device not found: {target}"))
                    })
            }
        }
    }
}

/// Select an output device by exact/substring name, or return the system default.
pub fn select_output_device(name: Option<&str>) -> Result<Device> {
    select_output_device_by_id_or_name(None, name)
}

/// Select an output device by numeric index (if `>= 0`) or name, falling back to default.
pub fn select_output_device_by_id_or_name(
    device_id: Option<i32>,
    name: Option<&str>,
) -> Result<Device> {
    let host = cpal::default_host();
    #[cfg(target_os = "android")]
    {
        let _ = (device_id, name);
        return host
            .default_output_device()
            .ok_or_else(|| SonexError::AudioDevice("no default output device".into()));
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(id) = device_id.filter(|&i| i >= 0) {
            let mut devices = host
                .output_devices()
                .map_err(|e| SonexError::AudioDevice(e.to_string()))?;
            if let Some(dev) = devices.nth(id as usize) {
                return Ok(dev);
            }
            return Err(SonexError::AudioDevice(format!(
                "output device id not found: {id}"
            )));
        }
        match name {
            None | Some("") => host
                .default_output_device()
                .ok_or_else(|| SonexError::AudioDevice("no default output device".into())),
            Some(target) => {
                let mut devices = host
                    .output_devices()
                    .map_err(|e| SonexError::AudioDevice(e.to_string()))?;
                devices
                    .find(|d| {
                        d.name()
                            .map(|n| n == target || n.contains(target))
                            .unwrap_or(false)
                    })
                    .ok_or_else(|| {
                        SonexError::AudioDevice(format!("output device not found: {target}"))
                    })
            }
        }
    }
}

/// Compute peak normalized amplitude (`0.0..=1.0`) for UI VU meter display.
#[inline]
pub fn compute_peak(samples: &[f32]) -> f32 {
    let mut peak = 0.0_f32;
    for &s in samples {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
    }
    peak.min(1.0)
}

/// Play a short, smooth 440 Hz test chime on the selected output device in a
/// background thread so users can verify speaker routing before streaming.
pub fn play_test_tone(
    device_id: Option<i32>,
    device_name: Option<&str>,
    duration_ms: u32,
) -> Result<()> {
    let device = select_output_device_by_id_or_name(device_id, device_name)?;
    let (cfg, fmt) = pick_output_config(&device, 48_000, 1)?;
    let sample_rate = cfg.sample_rate.0 as f32;
    let channels = cfg.channels as usize;
    let clamped_ms = duration_ms.clamp(150, 3000);
    let total_frames = ((sample_rate * clamped_ms as f32) / 1000.0) as usize;
    let fade_frames = (sample_rate * 0.025) as usize;

    std::thread::spawn(move || {
        let mut frame_idx: usize = 0;
        let stream_res = match fmt {
            SampleFormat::F32 => device.build_output_stream(
                &cfg,
                move |data: &mut [f32], _| {
                    for chunk in data.chunks_mut(channels) {
                        let sample = if frame_idx < total_frames {
                            let t = frame_idx as f32 / sample_rate;
                            let env = tone_envelope(frame_idx, total_frames, fade_frames);
                            (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.25 * env
                        } else {
                            0.0
                        };
                        frame_idx = frame_idx.saturating_add(1);
                        chunk.fill(sample);
                    }
                },
                |_| {},
                None,
            ),
            SampleFormat::I16 => device.build_output_stream(
                &cfg,
                move |data: &mut [i16], _| {
                    for chunk in data.chunks_mut(channels) {
                        let sample = if frame_idx < total_frames {
                            let t = frame_idx as f32 / sample_rate;
                            let env = tone_envelope(frame_idx, total_frames, fade_frames);
                            let f = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.25 * env;
                            (f * i16::MAX as f32) as i16
                        } else {
                            0
                        };
                        frame_idx = frame_idx.saturating_add(1);
                        chunk.fill(sample);
                    }
                },
                |_| {},
                None,
            ),
            _ => return,
        };

        if let Ok(stream) = stream_res {
            if stream.play().is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(clamped_ms as u64 + 80));
            }
        }
    });

    Ok(())
}

#[inline]
fn tone_envelope(frame: usize, total: usize, fade: usize) -> f32 {
    if fade == 0 {
        return 1.0;
    }
    if frame < fade {
        frame as f32 / fade as f32
    } else if frame + fade > total {
        total.saturating_sub(frame) as f32 / fade as f32
    } else {
        1.0
    }
}

/// Pick the best supported stream configuration close to `(preferred_rate, preferred_channels)`.
pub fn pick_input_config(
    device: &Device,
    preferred_rate: u32,
    preferred_channels: u16,
) -> Result<(StreamConfig, SampleFormat)> {
    let default_cfg = device
        .default_input_config()
        .map_err(|e| SonexError::AudioDevice(e.to_string()))?;

    let mut chosen: SupportedStreamConfig = default_cfg;
    if let Ok(ranges) = device.supported_input_configs() {
        for range in ranges {
            if range.sample_format() == SampleFormat::F32
                && range.channels() == preferred_channels
                && range.min_sample_rate().0 <= preferred_rate
                && range.max_sample_rate().0 >= preferred_rate
            {
                chosen = range.with_sample_rate(cpal::SampleRate(preferred_rate));
                break;
            }
        }
    }

    let fmt = chosen.sample_format();
    let cfg = chosen.config();
    Ok((cfg, fmt))
}

/// Pick the best supported output stream configuration close to `(preferred_rate, preferred_channels)`.
pub fn pick_output_config(
    device: &Device,
    preferred_rate: u32,
    preferred_channels: u16,
) -> Result<(StreamConfig, SampleFormat)> {
    let default_cfg = device
        .default_output_config()
        .map_err(|e| SonexError::AudioDevice(e.to_string()))?;

    let mut chosen: SupportedStreamConfig = default_cfg;
    if let Ok(ranges) = device.supported_output_configs() {
        for range in ranges {
            if range.sample_format() == SampleFormat::F32
                && range.channels() == preferred_channels
                && range.min_sample_rate().0 <= preferred_rate
                && range.max_sample_rate().0 >= preferred_rate
            {
                chosen = range.with_sample_rate(cpal::SampleRate(preferred_rate));
                break;
            }
        }
    }

    let fmt = chosen.sample_format();
    let cfg = chosen.config();
    Ok((cfg, fmt))
}

/// Stateful linear resampler & channel remixer that preserves fractional phase
/// across consecutive audio callbacks/packets, preventing speed drift and
/// boundary clicks.
#[derive(Debug, Clone)]
pub struct StatefulResampler {
    src_rate: u32,
    src_ch: usize,
    dst_rate: u32,
    dst_ch: usize,
    phase: f64,
    prev_frame: Vec<f32>,
    has_prev: bool,
}

impl StatefulResampler {
    pub fn new(src_rate: u32, src_ch: usize, dst_rate: u32, dst_ch: usize) -> Self {
        Self {
            src_rate: src_rate.max(1),
            src_ch: src_ch.max(1),
            dst_rate: dst_rate.max(1),
            dst_ch: dst_ch.max(1),
            phase: 0.0,
            prev_frame: vec![0.0; src_ch.max(1)],
            has_prev: false,
        }
    }

    /// Process a chunk of interleaved `input` samples and append converted
    /// samples to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        out.clear();
        if input.is_empty() {
            return;
        }
        let src_frames = input.len() / self.src_ch;
        if src_frames == 0 {
            return;
        }

        if self.src_rate == self.dst_rate && self.src_ch == self.dst_ch {
            out.extend_from_slice(input);
            return;
        }

        let step = self.src_rate as f64 / self.dst_rate as f64;
        let est_dst = ((src_frames as f64 / step).ceil() as usize + 2) * self.dst_ch;
        out.reserve(est_dst);

        // Phase is indexed relative to the start of `input` (or -1.0..0.0 if interpolating
        // from `prev_frame`).
        while self.phase < (src_frames - 1) as f64 {
            let idx0_signed = self.phase.floor() as isize;
            let frac = (self.phase - idx0_signed as f64) as f32;

            for dc in 0..self.dst_ch {
                let s0 = self.sample_at(input, idx0_signed, dc);
                let s1 = self.sample_at(input, idx0_signed + 1, dc);
                out.push(s0 + (s1 - s0) * frac);
            }
            self.phase += step;
        }

        // Save the last input frame so the next chunk can interpolate smoothly across
        // the boundary, and shift phase into the next chunk's coordinate space.
        let last_start = (src_frames - 1) * self.src_ch;
        self.prev_frame
            .copy_from_slice(&input[last_start..last_start + self.src_ch]);
        self.has_prev = true;
        self.phase -= src_frames as f64;
    }

    #[inline]
    fn sample_at(&self, input: &[f32], frame_idx: isize, dst_ch: usize) -> f32 {
        let frame_slice: &[f32] = if frame_idx < 0 {
            if self.has_prev {
                &self.prev_frame
            } else {
                &input[0..self.src_ch]
            }
        } else {
            let start = (frame_idx as usize) * self.src_ch;
            &input[start..start + self.src_ch]
        };

        if self.src_ch == self.dst_ch {
            frame_slice[dst_ch]
        } else if self.dst_ch == 1 {
            let mut sum = 0.0_f32;
            for &s in frame_slice {
                sum += s;
            }
            sum / self.src_ch as f32
        } else {
            frame_slice[dst_ch % self.src_ch]
        }
    }
}

/// Convert interleaved audio from `(src_rate, src_ch)` to `(dst_rate, dst_ch)` using
/// linear interpolation. Keeps latency near zero with zero external DSP crates.
pub fn resample_and_remix(
    input: &[f32],
    src_rate: u32,
    src_ch: usize,
    dst_rate: u32,
    dst_ch: usize,
    out: &mut Vec<f32>,
) {
    let mut r = StatefulResampler::new(src_rate, src_ch, dst_rate, dst_ch);
    r.process(input, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stateful_resampler_preserves_exact_rate_ratio_across_chunks() {
        let mut r = StatefulResampler::new(44_100, 1, 48_000, 1);
        let mut out = Vec::new();
        let mut total_out = 0usize;
        // 100 chunks of 441 samples = 1.0 second at 44.1 kHz
        for chunk_idx in 0..100 {
            let chunk: Vec<f32> = (0..441)
                .map(|i| {
                    let t = (chunk_idx * 441 + i) as f32 / 44_100.0;
                    (2.0 * std::f32::consts::PI * 440.0 * t).sin()
                })
                .collect();
            r.process(&chunk, &mut out);
            total_out += out.len();
        }
        // Should be very close to 48000 samples (within 1-2 samples of boundary latency).
        assert!((total_out as isize - 48_000).abs() <= 2, "got {total_out}");
    }
}
