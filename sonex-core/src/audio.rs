use cpal::traits::{DeviceTrait, HostTrait};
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
                .ok_or_else(|| SonexError::AudioDevice(format!("input device not found: {target}")))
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
    out.clear();
    if input.is_empty() || src_ch == 0 || dst_ch == 0 || src_rate == 0 || dst_rate == 0 {
        return;
    }

    let src_frames = input.len() / src_ch;
    if src_frames == 0 {
        return;
    }

    if src_rate == dst_rate && src_ch == dst_ch {
        out.extend_from_slice(input);
        return;
    }

    let dst_frames = ((src_frames as u64 * dst_rate as u64) / src_rate as u64).max(1) as usize;
    out.reserve(dst_frames * dst_ch);

    let ratio = src_frames as f64 / dst_frames as f64;
    for df in 0..dst_frames {
        let pos = df as f64 * ratio;
        let idx0 = (pos.floor() as usize).min(src_frames - 1);
        let idx1 = (idx0 + 1).min(src_frames - 1);
        let frac = (pos - idx0 as f64) as f32;

        for dc in 0..dst_ch {
            let s = if src_ch == dst_ch {
                let a = input[idx0 * src_ch + dc];
                let b = input[idx1 * src_ch + dc];
                a + (b - a) * frac
            } else if dst_ch == 1 {
                // Downmix to mono by averaging channels.
                let mut sum0 = 0.0_f32;
                let mut sum1 = 0.0_f32;
                for sc in 0..src_ch {
                    sum0 += input[idx0 * src_ch + sc];
                    sum1 += input[idx1 * src_ch + sc];
                }
                let a = sum0 / src_ch as f32;
                let b = sum1 / src_ch as f32;
                a + (b - a) * frac
            } else {
                // Upmix / map channel modulo src_ch.
                let sc = dc % src_ch;
                let a = input[idx0 * src_ch + sc];
                let b = input[idx1 * src_ch + sc];
                a + (b - a) * frac
            };
            out.push(s);
        }
    }
}
