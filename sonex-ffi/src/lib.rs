use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::os::raw::c_char;
use std::time::Duration;

use sonex_core::audio;
use sonex_core::stun::{NatKind, DEFAULT_STUN_SERVERS};
use sonex_core::{CodecKind, EngineConfig, SonexEngine, StreamDirection};

#[cfg(target_os = "android")]
mod android_jni {
    use jni::objects::{JClass, JObject};
    use jni::JNIEnv;
    use std::sync::Once;

    static INIT: Once = Once::new();

    #[no_mangle]
    pub extern "system" fn Java_com_jvlabs_sonex_MainActivity_initNativeAudio(
        env: JNIEnv,
        _class: JClass,
        context: JObject,
    ) {
        INIT.call_once(|| {
            if let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(context)) {
                let vm_ptr = vm.get_java_vm_pointer().cast();
                let ctx_ptr = global.as_raw().cast();
                // Keep global ref alive for the process lifetime so ndk-context remains valid.
                std::mem::forget(global);
                unsafe {
                    ndk_context::initialize_android_context(vm_ptr, ctx_ptr);
                }
            }
        });
    }
}

/// Opaque handle passed across the C ABI (for Dart/Flutter `dart:ffi`).
pub struct SonexHandle {
    engine: SonexEngine,
}

/// C-compatible statistics struct for Dart FFI polling.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct SonexStatsC {
    pub packets_sent: u64,
    pub packets_received: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub dropped_late: u64,
    pub dropped_overflow: u64,
    pub lost_frames: u64,
    pub ping_ms: f32,
    pub estimated_latency_ms: f32,
    pub input_peak: f32,
    pub output_peak: f32,
    pub jitter_depth_frames: u32,
    pub muted: u8,
    pub running: u8,
}

fn parse_c_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().ok()
}

fn write_c_str(s: &str, out_buf: *mut c_char, buf_len: usize) -> i32 {
    if out_buf.is_null() || buf_len == 0 {
        return -1;
    }
    let Ok(cstr) = CString::new(s) else {
        return -2;
    };
    let bytes = cstr.as_bytes_with_nul();
    if bytes.len() > buf_len {
        return -3;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf as *mut u8, bytes.len());
    }
    0
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Create a new `SonexEngine` instance.
///
/// `direction`: 1 = SendOnly, 2 = ReceiveOnly, 3 = Duplex.
/// Returns null on invalid config or bind failure.
#[no_mangle]
pub extern "C" fn sonex_create(
    direction: u8,
    bind_addr: *const c_char,
    input_device: *const c_char,
    output_device: *const c_char,
    sample_rate: u32,
    channels: u8,
    frame_duration_ms: u16,
) -> *mut SonexHandle {
    sonex_create_with_ids(
        direction,
        bind_addr,
        -1,
        -1,
        input_device,
        output_device,
        sample_rate,
        channels,
        frame_duration_ms,
    )
}

/// Create a new `SonexEngine` instance with explicit numeric device IDs
/// (`-1` = use name or system default).
#[no_mangle]
pub extern "C" fn sonex_create_with_ids(
    direction: u8,
    bind_addr: *const c_char,
    input_device_id: i32,
    output_device_id: i32,
    input_device: *const c_char,
    output_device: *const c_char,
    sample_rate: u32,
    channels: u8,
    frame_duration_ms: u16,
) -> *mut SonexHandle {
    let dir = match direction {
        1 => StreamDirection::SendOnly,
        2 => StreamDirection::ReceiveOnly,
        3 => StreamDirection::Duplex,
        _ => return std::ptr::null_mut(),
    };

    let bind = parse_c_str(bind_addr).unwrap_or("0.0.0.0:0").to_string();
    let cfg = EngineConfig {
        direction: dir,
        bind_addr: bind,
        input_device: parse_c_str(input_device).map(str::to_string),
        output_device: parse_c_str(output_device).map(str::to_string),
        input_device_id: if input_device_id >= 0 {
            Some(input_device_id)
        } else {
            None
        },
        output_device_id: if output_device_id >= 0 {
            Some(output_device_id)
        } else {
            None
        },
        sample_rate: if sample_rate == 0 { 48_000 } else { sample_rate },
        channels: if channels == 0 { 1 } else { channels },
        frame_duration_ms: if frame_duration_ms == 0 {
            10
        } else {
            frame_duration_ms
        },
        ..Default::default()
    };

    match SonexEngine::new(cfg) {
        Ok(engine) => Box::into_raw(Box::new(SonexHandle { engine })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Destroy a `SonexHandle` created by `sonex_create`.
#[no_mangle]
pub extern "C" fn sonex_destroy(handle: *mut SonexHandle) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}

/// Set or update numeric input/output device IDs (`-1` = default) before `sonex_start`.
/// On Android, pass `AudioDeviceInfo.getId()` from Kotlin.
#[no_mangle]
pub extern "C" fn sonex_set_device_ids(
    handle: *mut SonexHandle,
    input_id: i32,
    output_id: i32,
) -> i32 {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return -1;
    };
    h.engine
        .set_input_device(if input_id >= 0 { Some(input_id) } else { None }, None);
    h.engine
        .set_output_device(if output_id >= 0 { Some(output_id) } else { None }, None);
    0
}

/// Set or update the remote peer `IP:Port`. Returns 0 on success, negative on error.
#[no_mangle]
pub extern "C" fn sonex_set_peer(handle: *mut SonexHandle, peer_addr: *const c_char) -> i32 {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return -1;
    };
    let Some(addr_str) = parse_c_str(peer_addr) else {
        return -2;
    };
    let Ok(addr) = addr_str.parse::<SocketAddr>() else {
        return -3;
    };
    h.engine.set_peer(addr);
    0
}

/// Write the currently bound local `IP:Port` into `out_buf`.
#[no_mangle]
pub extern "C" fn sonex_get_local_addr(
    handle: *mut SonexHandle,
    out_buf: *mut c_char,
    buf_len: usize,
) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    match h.engine.local_addr() {
        Ok(addr) => write_c_str(&addr.to_string(), out_buf, buf_len),
        Err(_) => -4,
    }
}

/// Write the active/latched peer `IP:Port` into `out_buf` (empty string if unset).
#[no_mangle]
pub extern "C" fn sonex_get_peer_addr(
    handle: *mut SonexHandle,
    out_buf: *mut c_char,
    buf_len: usize,
) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    let s = h
        .engine
        .peer_addr()
        .map(|a| a.to_string())
        .unwrap_or_default();
    write_c_str(&s, out_buf, buf_len)
}

/// Query Google/Cloudflare STUN servers and write `"IP:PORT"` into `out_buf`.
#[no_mangle]
pub extern "C" fn sonex_discover_public_addr(
    handle: *mut SonexHandle,
    out_buf: *mut c_char,
    buf_len: usize,
) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    match h
        .engine
        .discover_public_addr(DEFAULT_STUN_SERVERS, Duration::from_secs(2))
    {
        Ok((addr, _server)) => write_c_str(&addr.to_string(), out_buf, buf_len),
        Err(_) => -4,
    }
}

/// Probe NAT type using Google + Cloudflare STUN.
///
/// Writes `"cone|<ip:port>"`, `"symmetric:<stride>|<ip:port>"`, or `"unknown|<ip:port>"`
/// into `out_buf`.
#[no_mangle]
pub extern "C" fn sonex_probe_nat(
    handle: *mut SonexHandle,
    out_buf: *mut c_char,
    buf_len: usize,
) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    match h.engine.probe_nat(Duration::from_secs(2)) {
        Ok(report) => {
            let kind_str = match report.nat_kind {
                NatKind::Cone => "cone".to_string(),
                NatKind::Symmetric { stride } => format!("symmetric:{stride}"),
                NatKind::Unknown => "unknown".to_string(),
            };
            write_c_str(&format!("{kind_str}|{}", report.primary_addr), out_buf, buf_len)
        }
        Err(e) => {
            let _ = write_c_str(&format!("err|{e}"), out_buf, buf_len);
            -4
        }
    }
}

/// Send UDP hole-punch packets to `peer_addr`.
#[no_mangle]
pub extern "C" fn sonex_punch(
    handle: *mut SonexHandle,
    peer_addr: *const c_char,
    attempts: u32,
    interval_ms: u32,
) -> i32 {
    sonex_punch_smart(handle, peer_addr, 0, 0, attempts, interval_ms)
}

/// Send UDP hole-punch packets to `peer_addr`, with optional Symmetric-NAT
/// port-prediction (`stride != 0`, `window` ports around predicted port).
#[no_mangle]
pub extern "C" fn sonex_punch_smart(
    handle: *mut SonexHandle,
    peer_addr: *const c_char,
    stride: i32,
    window: u16,
    attempts: u32,
    interval_ms: u32,
) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    let Some(addr_str) = parse_c_str(peer_addr) else {
        return -2;
    };
    let Ok(addr) = addr_str.parse::<SocketAddr>() else {
        return -3;
    };
    match h.engine.punch_smart(
        addr,
        stride,
        window,
        attempts.max(1),
        Duration::from_millis(interval_ms as u64),
    ) {
        Ok(()) => 0,
        Err(_) => -4,
    }
}

/// Start audio capture/playback and UDP streaming.
#[no_mangle]
pub extern "C" fn sonex_start(handle: *mut SonexHandle) -> i32 {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return -1;
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.engine.start())) {
        Ok(Ok(())) => 0,
        Ok(Err(_)) => -2,
        Err(_) => -3,
    }
}

/// Stop audio capture/playback and UDP streaming.
#[no_mangle]
pub extern "C" fn sonex_stop(handle: *mut SonexHandle) -> i32 {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return -1;
    };
    h.engine.stop();
    0
}

/// Mute or unmute outgoing audio.
#[no_mangle]
pub extern "C" fn sonex_set_muted(handle: *mut SonexHandle, muted: bool) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    h.engine.set_muted(muted);
    0
}

/// Set audio codec before `sonex_start`: `1` = PCM i16, `2` = PCM f32, `3` = Opus.
#[no_mangle]
pub extern "C" fn sonex_set_codec(handle: *mut SonexHandle, codec: u8) -> i32 {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return -1;
    };
    let kind = match codec {
        1 => CodecKind::PcmI16,
        2 => CodecKind::PcmF32,
        3 => CodecKind::Opus,
        _ => return -2,
    };
    h.engine.set_codec(kind);
    0
}

/// Configure optional Voice Activity Detection (silence suppression) + hangover.
#[no_mangle]
pub extern "C" fn sonex_set_vad(
    handle: *mut SonexHandle,
    enabled: bool,
    threshold: f32,
    hangover_ms: u32,
) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    h.engine.set_vad(enabled, threshold, hangover_ms);
    0
}

/// Set outgoing microphone/input gain (`0.0..=4.0`, `1.0` = unity).
#[no_mangle]
pub extern "C" fn sonex_set_input_gain(handle: *mut SonexHandle, gain: f32) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    h.engine.set_input_gain(gain);
    0
}

/// Set incoming speaker/output gain (`0.0..=4.0`, `1.0` = unity).
#[no_mangle]
pub extern "C" fn sonex_set_output_gain(handle: *mut SonexHandle, gain: f32) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    h.engine.set_output_gain(gain);
    0
}

/// Read current engine statistics (ping, latency, peaks, packets) into `out_stats`.
#[no_mangle]
pub extern "C" fn sonex_get_stats(handle: *mut SonexHandle, out_stats: *mut SonexStatsC) -> i32 {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return -1;
    };
    if out_stats.is_null() {
        return -2;
    }
    let s = h.engine.stats();
    unsafe {
        *out_stats = SonexStatsC {
            packets_sent: s.packets_sent,
            packets_received: s.packets_received,
            bytes_sent: s.bytes_sent,
            bytes_received: s.bytes_received,
            dropped_late: s.dropped_late,
            dropped_overflow: s.dropped_overflow,
            lost_frames: s.lost_frames,
            ping_ms: s.ping_ms,
            estimated_latency_ms: s.estimated_latency_ms,
            input_peak: s.input_peak,
            output_peak: s.output_peak,
            jitter_depth_frames: s.jitter_depth_frames,
            muted: u8::from(s.muted),
            running: u8::from(h.engine.is_running()),
        };
    }
    0
}

/// Write newline-separated audio device names into `out_buf`.
#[no_mangle]
pub extern "C" fn sonex_list_devices(
    is_input: bool,
    out_buf: *mut c_char,
    buf_len: usize,
) -> i32 {
    let list = if is_input {
        audio::list_input_devices()
    } else {
        audio::list_output_devices()
    };
    match list {
        Ok(devs) => {
            let joined: String = devs
                .into_iter()
                .map(|d| {
                    if d.is_default {
                        format!("{}*", d.name)
                    } else {
                        d.name
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            write_c_str(&joined, out_buf, buf_len)
        }
        Err(_) => -4,
    }
}

/// Play a short 440 Hz test tone on the selected output device (`-1` = default).
#[no_mangle]
pub extern "C" fn sonex_test_output_tone(
    output_id: i32,
    output_name: *const c_char,
    duration_ms: u32,
) -> i32 {
    let id = if output_id >= 0 { Some(output_id) } else { None };
    let name = parse_c_str(output_name);
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        audio::play_test_tone(id, name, duration_ms)
    })) {
        Ok(Ok(())) => 0,
        Ok(Err(_)) => -2,
        Err(_) => -3,
    }
}

/// Write a JSON array of audio devices (`[{"id":0,"name":"...","is_default":true}]`)
/// into `out_buf` for easy parsing in Dart (`jsonDecode`).
#[no_mangle]
pub extern "C" fn sonex_list_devices_json(
    is_input: bool,
    out_buf: *mut c_char,
    buf_len: usize,
) -> i32 {
    let list = if is_input {
        audio::list_input_devices()
    } else {
        audio::list_output_devices()
    };
    match list {
        Ok(devs) => {
            let entries: Vec<String> = devs
                .into_iter()
                .map(|d| {
                    format!(
                        "{{\"id\":{},\"name\":\"{}\",\"is_default\":{}}}",
                        d.index,
                        json_escape(&d.name),
                        d.is_default
                    )
                })
                .collect();
            let json = format!("[{}]", entries.join(","));
            write_c_str(&json, out_buf, buf_len)
        }
        Err(_) => -4,
    }
}
