use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::os::raw::c_char;
use std::time::Duration;

use sonex_core::audio;
use sonex_core::stun::DEFAULT_STUN_SERVERS;
use sonex_core::{EngineConfig, SonexEngine, StreamDirection};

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

/// Send UDP hole-punch packets to `peer_addr`.
#[no_mangle]
pub extern "C" fn sonex_punch(
    handle: *mut SonexHandle,
    peer_addr: *const c_char,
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
    match h
        .engine
        .punch(addr, attempts.max(1), Duration::from_millis(interval_ms as u64))
    {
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
    match h.engine.start() {
        Ok(()) => 0,
        Err(_) => -2,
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

/// Read current engine statistics into `out_stats`.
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
