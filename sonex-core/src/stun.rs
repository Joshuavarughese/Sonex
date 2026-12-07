use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::{Result, SonexError};

/// Default free public STUN servers (Google & Cloudflare).
pub const DEFAULT_STUN_SERVERS: &[&str] = &[
    "stun.l.google.com:19302",
    "stun1.l.google.com:19302",
    "stun.cloudflare.com:3478",
];

/// Detected NAT mapping behavior for a UDP socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NatKind {
    /// Same external port for different STUN destinations (Wi-Fi / Cone NAT).
    Cone,
    /// Different external ports per destination (4G/5G CGNAT / Symmetric NAT).
    /// `stride` is the port difference between two consecutive STUN queries.
    Symmetric { stride: i32 },
    /// Could not compare two STUN servers (e.g., only one reachable).
    Unknown,
}

/// Result of probing NAT behavior using two independent STUN servers.
#[derive(Debug, Clone)]
pub struct NatReport {
    pub primary_addr: SocketAddr,
    pub primary_server: String,
    pub secondary_addr: Option<SocketAddr>,
    pub secondary_server: Option<String>,
    pub nat_kind: NatKind,
}

const STUN_BINDING_REQUEST: u16 = 0x0001;
const STUN_BINDING_RESPONSE: u16 = 0x0101;
const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
const ATTR_MAPPED_ADDRESS: u16 = 0x0001;
const ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;

/// Discover the public (reflexive) `SocketAddr` of an already-bound `UdpSocket`
/// by querying a STUN server (RFC 5389).
///
/// Using the *same* socket that carries audio ensures the NAT port mapping
/// matches what the remote peer needs for UDP hole punching.
pub fn discover_public_addr(
    socket: &UdpSocket,
    stun_server: &str,
    timeout: Duration,
) -> Result<SocketAddr> {
    let is_ipv4_socket = socket.local_addr()?.is_ipv4();
    let targets: Vec<SocketAddr> = stun_server
        .to_socket_addrs()?
        .filter(|addr| addr.is_ipv4() == is_ipv4_socket)
        .collect();
    if targets.is_empty() {
        return Err(SonexError::Stun(format!(
            "no matching IPv{} address for STUN server: {stun_server}",
            if is_ipv4_socket { 4 } else { 6 }
        )));
    }

    let prev_timeout = socket.read_timeout()?;
    socket.set_read_timeout(Some(timeout))?;

    let mut last_err = None;
    for target in targets {
        let tx_id = generate_transaction_id();
        let req = build_binding_request(&tx_id);
        let deadline = std::time::Instant::now() + timeout;
        let attempt = (|| {
            socket.send_to(&req, target)?;
            let mut buf = [0u8; 512];
            loop {
                let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero() {
                    return Err(SonexError::Stun("STUN request timed out".into()));
                }
                let _ = socket.set_read_timeout(Some(remaining));
                let (len, _) = socket.recv_from(&mut buf)?;
                // Ignore stale responses from previous STUN attempts or other peers.
                if len >= 20 && &buf[8..20] != &tx_id {
                    continue;
                }
                return parse_binding_response(&buf[..len], &tx_id);
            }
        })();
        match attempt {
            Ok(addr) => {
                let _ = socket.set_read_timeout(prev_timeout);
                return Ok(addr);
            }
            Err(e) => last_err = Some(e),
        }
    }

    let _ = socket.set_read_timeout(prev_timeout);
    Err(last_err.unwrap_or_else(|| SonexError::Stun("STUN request failed".into())))
}

/// Try a list of STUN servers in order and return the first successful public address.
pub fn discover_public_addr_any(
    socket: &UdpSocket,
    servers: &[&str],
    per_server_timeout: Duration,
) -> Result<(SocketAddr, String)> {
    let mut last_err = None;
    for &server in servers {
        match discover_public_addr(socket, server, per_server_timeout) {
            Ok(addr) => return Ok((addr, server.to_string())),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| SonexError::Stun("no STUN servers provided".into())))
}

/// Probe NAT mapping behavior by querying a primary STUN server (e.g. Google)
/// and a secondary STUN server (e.g. Cloudflare) from the *same* UDP socket.
pub fn probe_nat(
    socket: &UdpSocket,
    primary_server: &str,
    secondary_server: &str,
    timeout: Duration,
) -> Result<NatReport> {
    let primary_addr = discover_public_addr(socket, primary_server, timeout)?;
    match discover_public_addr(socket, secondary_server, timeout) {
        Ok(secondary_addr) => {
            let nat_kind = if primary_addr.port() == secondary_addr.port() {
                NatKind::Cone
            } else {
                NatKind::Symmetric {
                    stride: secondary_addr.port() as i32 - primary_addr.port() as i32,
                }
            };
            Ok(NatReport {
                primary_addr,
                primary_server: primary_server.to_string(),
                secondary_addr: Some(secondary_addr),
                secondary_server: Some(secondary_server.to_string()),
                nat_kind,
            })
        }
        Err(_) => Ok(NatReport {
            primary_addr,
            primary_server: primary_server.to_string(),
            secondary_addr: None,
            secondary_server: None,
            nat_kind: NatKind::Unknown,
        }),
    }
}

/// Build a 20-byte RFC 5389 STUN Binding Request.
pub fn build_binding_request(tx_id: &[u8; 12]) -> [u8; 20] {
    let mut req = [0u8; 20];
    req[0..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
    req[2..4].copy_from_slice(&0u16.to_be_bytes()); // message length = 0
    req[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    req[8..20].copy_from_slice(tx_id);
    req
}

/// Parse a STUN Binding Response and extract the mapped SocketAddr.
pub fn parse_binding_response(buf: &[u8], expected_tx_id: &[u8; 12]) -> Result<SocketAddr> {
    if buf.len() < 20 {
        return Err(SonexError::Stun("STUN response shorter than 20 bytes".into()));
    }
    let msg_type = u16::from_be_bytes([buf[0], buf[1]]);
    if msg_type != STUN_BINDING_RESPONSE {
        return Err(SonexError::Stun(format!(
            "unexpected STUN message type: 0x{msg_type:04x}"
        )));
    }
    let msg_len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
    let cookie = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
    if cookie != STUN_MAGIC_COOKIE {
        return Err(SonexError::Stun("invalid STUN magic cookie".into()));
    }
    if &buf[8..20] != expected_tx_id {
        return Err(SonexError::Stun("STUN transaction ID mismatch".into()));
    }
    if buf.len() < 20 + msg_len {
        return Err(SonexError::Stun("truncated STUN attributes".into()));
    }

    let mut offset = 20;
    let end = 20 + msg_len;
    let mut fallback_mapped = None;

    while offset + 4 <= end {
        let attr_type = u16::from_be_bytes([buf[offset], buf[offset + 1]]);
        let attr_len = u16::from_be_bytes([buf[offset + 2], buf[offset + 3]]) as usize;
        let val_start = offset + 4;
        let val_end = val_start + attr_len;
        if val_end > end {
            break;
        }
        let val = &buf[val_start..val_end];

        if attr_type == ATTR_XOR_MAPPED_ADDRESS {
            return decode_xor_mapped_address(val, expected_tx_id);
        } else if attr_type == ATTR_MAPPED_ADDRESS && fallback_mapped.is_none() {
            fallback_mapped = decode_mapped_address(val).ok();
        }

        // STUN attributes are padded to 4-byte boundaries.
        let padded_len = (attr_len + 3) & !3;
        offset = val_start + padded_len;
    }

    fallback_mapped.ok_or_else(|| {
        SonexError::Stun("STUN response contained no MAPPED-ADDRESS".into())
    })
}

fn decode_xor_mapped_address(val: &[u8], tx_id: &[u8; 12]) -> Result<SocketAddr> {
    if val.len() < 8 {
        return Err(SonexError::Stun("XOR-MAPPED-ADDRESS too short".into()));
    }
    let family = val[1];
    let xor_port = u16::from_be_bytes([val[2], val[3]]);
    let port = xor_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);

    match family {
        0x01 => {
            let cookie_bytes = STUN_MAGIC_COOKIE.to_be_bytes();
            let ip = Ipv4Addr::new(
                val[4] ^ cookie_bytes[0],
                val[5] ^ cookie_bytes[1],
                val[6] ^ cookie_bytes[2],
                val[7] ^ cookie_bytes[3],
            );
            Ok(SocketAddr::new(IpAddr::V4(ip), port))
        }
        0x02 => {
            if val.len() < 20 {
                return Err(SonexError::Stun("IPv6 XOR-MAPPED-ADDRESS too short".into()));
            }
            let mut key = [0u8; 16];
            key[0..4].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
            key[4..16].copy_from_slice(tx_id);
            let mut ip_bytes = [0u8; 16];
            for i in 0..16 {
                ip_bytes[i] = val[4 + i] ^ key[i];
            }
            Ok(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip_bytes)), port))
        }
        other => Err(SonexError::Stun(format!("unknown address family: {other}"))),
    }
}

fn decode_mapped_address(val: &[u8]) -> Result<SocketAddr> {
    if val.len() < 8 {
        return Err(SonexError::Stun("MAPPED-ADDRESS too short".into()));
    }
    let family = val[1];
    let port = u16::from_be_bytes([val[2], val[3]]);
    match family {
        0x01 => {
            let ip = Ipv4Addr::new(val[4], val[5], val[6], val[7]);
            Ok(SocketAddr::new(IpAddr::V4(ip), port))
        }
        0x02 => {
            if val.len() < 20 {
                return Err(SonexError::Stun("IPv6 MAPPED-ADDRESS too short".into()));
            }
            let mut ip_bytes = [0u8; 16];
            ip_bytes.copy_from_slice(&val[4..20]);
            Ok(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip_bytes)), port))
        }
        other => Err(SonexError::Stun(format!("unknown address family: {other}"))),
    }
}

fn generate_transaction_id() -> [u8; 12] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let mixed = nanos ^ (pid << 64) ^ 0x9E37_79B9_7F4A_7C15;
    let bytes = mixed.to_le_bytes();
    let mut out = [0u8; 12];
    out.copy_from_slice(&bytes[0..12]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xor_mapped_ipv4_response() {
        let tx_id = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let expected_ip = Ipv4Addr::new(203, 0, 113, 42);
        let expected_port: u16 = 54321;

        let xor_port = expected_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
        let cookie_bytes = STUN_MAGIC_COOKIE.to_be_bytes();
        let ip_octets = expected_ip.octets();

        let mut resp = Vec::new();
        resp.extend_from_slice(&STUN_BINDING_RESPONSE.to_be_bytes());
        resp.extend_from_slice(&12u16.to_be_bytes()); // attr header (4) + value (8)
        resp.extend_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        resp.extend_from_slice(&tx_id);
        // XOR-MAPPED-ADDRESS attribute
        resp.extend_from_slice(&ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
        resp.extend_from_slice(&8u16.to_be_bytes());
        resp.push(0); // reserved
        resp.push(0x01); // IPv4
        resp.extend_from_slice(&xor_port.to_be_bytes());
        for i in 0..4 {
            resp.push(ip_octets[i] ^ cookie_bytes[i]);
        }

        let parsed = parse_binding_response(&resp, &tx_id).unwrap();
        assert_eq!(parsed, SocketAddr::new(IpAddr::V4(expected_ip), expected_port));
    }
}
