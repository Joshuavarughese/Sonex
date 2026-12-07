use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use crate::error::{Result, SonexError};
use crate::packet::{AudioPacket, PacketKind};
use crate::stun::{self, NatReport};

/// Dual-stack (IPv4 + optional IPv6) UDP P2P transport with STUN, NAT-stride
/// detection, and smart hole-punching.
#[derive(Clone, Debug)]
pub struct UdpTransport {
    socket: Arc<UdpSocket>,
    ipv6_socket: Option<Arc<UdpSocket>>,
}

impl UdpTransport {
    /// Bind a new UDP socket to `bind_addr` (e.g. `"0.0.0.0:0"` or `"0.0.0.0:50000"`).
    ///
    /// When binding an IPv4 socket, a companion IPv6 socket (`"[::]:0"`) is also
    /// bound on a best-effort basis so direct IPv6 P2P (common on 4G/5G mobile
    /// networks) works automatically alongside IPv4.
    pub fn bind(bind_addr: &str) -> Result<Self> {
        let socket = UdpSocket::bind(bind_addr)?;
        let ipv6_socket = if socket.local_addr().map(|a| a.is_ipv4()).unwrap_or(false) {
            UdpSocket::bind("[::]:0").ok().map(Arc::new)
        } else {
            None
        };
        Ok(Self {
            socket: Arc::new(socket),
            ipv6_socket,
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.socket.local_addr()?)
    }

    pub fn ipv6_local_addr(&self) -> Option<SocketAddr> {
        self.ipv6_socket.as_ref().and_then(|s| s.local_addr().ok())
    }

    pub fn socket(&self) -> &UdpSocket {
        &self.socket
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<()> {
        self.socket.set_read_timeout(timeout)?;
        if let Some(ref v6) = self.ipv6_socket {
            // Keep companion IPv6 socket non-blocking when a timeout is set on v4
            // so a single receiver loop can poll both without stalling.
            let _ = v6.set_nonblocking(timeout.is_some());
        }
        Ok(())
    }

    /// Discover the external NAT-mapped address on the primary socket.
    pub fn discover_public_addr(
        &self,
        servers: &[&str],
        per_server_timeout: Duration,
    ) -> Result<(SocketAddr, String)> {
        let list = if servers.is_empty() {
            stun::DEFAULT_STUN_SERVERS
        } else {
            servers
        };
        stun::discover_public_addr_any(&self.socket, list, per_server_timeout)
    }

    /// Discover the external IPv6 address on the companion IPv6 socket (if bound).
    pub fn discover_ipv6_addr(
        &self,
        servers: &[&str],
        per_server_timeout: Duration,
    ) -> Result<(SocketAddr, String)> {
        let v6 = self
            .ipv6_socket
            .as_ref()
            .ok_or_else(|| SonexError::Stun("no IPv6 socket available".into()))?;
        let _ = v6.set_nonblocking(false);
        let list = if servers.is_empty() {
            stun::DEFAULT_STUN_SERVERS
        } else {
            servers
        };
        stun::discover_public_addr_any(v6, list, per_server_timeout)
    }

    /// Probe NAT behavior (Cone vs Symmetric + port stride) using Google STUN
    /// and Cloudflare STUN on the primary socket, falling back to IPv6 STUN if
    /// IPv4 STUN is unreachable.
    pub fn probe_nat(&self, timeout: Duration) -> Result<NatReport> {
        match stun::discover_public_addr_any(&self.socket, stun::DEFAULT_STUN_SERVERS, timeout) {
            Ok((primary_addr, primary_server)) => {
                let secondary_target = stun::DEFAULT_STUN_SERVERS
                    .iter()
                    .rev()
                    .find(|&&s| s != primary_server)
                    .copied()
                    .unwrap_or("stun.cloudflare.com:3478");
                match stun::discover_public_addr(&self.socket, secondary_target, timeout) {
                    Ok(secondary_addr) => {
                        let nat_kind = if primary_addr.port() == secondary_addr.port() {
                            stun::NatKind::Cone
                        } else {
                            stun::NatKind::Symmetric {
                                stride: secondary_addr.port() as i32 - primary_addr.port() as i32,
                            }
                        };
                        Ok(NatReport {
                            primary_addr,
                            primary_server,
                            secondary_addr: Some(secondary_addr),
                            secondary_server: Some(secondary_target.to_string()),
                            nat_kind,
                        })
                    }
                    Err(_) => Ok(NatReport {
                        primary_addr,
                        primary_server,
                        secondary_addr: None,
                        secondary_server: None,
                        nat_kind: stun::NatKind::Unknown,
                    }),
                }
            }
            Err(v4_err) => {
                if let Ok((v6_addr, v6_srv)) =
                    self.discover_ipv6_addr(stun::DEFAULT_STUN_SERVERS, timeout)
                {
                    Ok(NatReport {
                        primary_addr: v6_addr,
                        primary_server: v6_srv,
                        secondary_addr: None,
                        secondary_server: None,
                        nat_kind: stun::NatKind::Cone,
                    })
                } else {
                    Err(v4_err)
                }
            }
        }
    }

    /// Send UDP hole-punch probe packets to `peer`.
    pub fn punch(&self, peer: SocketAddr, attempts: u32, interval: Duration) -> Result<()> {
        self.punch_smart(peer, 0, 0, attempts, interval)
    }

    /// Send UDP hole-punch probes to `peer`, plus predicted ports when
    /// `stride != 0` (for Symmetric NAT port-prediction).
    pub fn punch_smart(
        &self,
        peer: SocketAddr,
        stride: i32,
        window: u16,
        attempts: u32,
        interval: Duration,
    ) -> Result<()> {
        let target_sock = self.socket_for(peer)?;
        let mut targets = vec![peer];

        if stride != 0 {
            let base = peer.port() as i32;
            for step in 1..=2 {
                let predicted = base + stride * step;
                for delta in -(window as i32)..=(window as i32) {
                    let p = predicted + delta;
                    if (1..=65535).contains(&p) {
                        targets.push(SocketAddr::new(peer.ip(), p as u16));
                    }
                }
            }
        }

        let mut wire = Vec::with_capacity(32);
        for seq in 0..attempts {
            let pkt = AudioPacket::control(PacketKind::Punch, seq, 0);
            pkt.encode_into(&mut wire)?;
            for &addr in &targets {
                let _ = target_sock.send_to(&wire, addr);
            }
            if seq + 1 < attempts && !interval.is_zero() {
                std::thread::sleep(interval);
            }
        }
        Ok(())
    }

    /// Encode and send a single `AudioPacket` to `peer`, automatically choosing
    /// the IPv4 or IPv6 socket matching `peer`.
    pub fn send_packet(
        &self,
        packet: &AudioPacket,
        peer: SocketAddr,
        scratch: &mut Vec<u8>,
    ) -> Result<usize> {
        packet.encode_into(scratch)?;
        let sock = self.socket_for(peer)?;
        let sent = sock.send_to(scratch, peer)?;
        Ok(sent)
    }

    /// Receive and decode a single `AudioPacket` from either the companion IPv6
    /// socket (non-blocking check) or the primary socket.
    pub fn recv_packet(&self, buf: &mut [u8]) -> Result<(AudioPacket, SocketAddr)> {
        if let Some(ref v6) = self.ipv6_socket {
            if let Ok((len, from)) = v6.recv_from(buf) {
                if let Ok(pkt) = AudioPacket::decode(&buf[..len]) {
                    return Ok((pkt, from));
                }
            }
        }
        let (len, from) = self.socket.recv_from(buf)?;
        let pkt = AudioPacket::decode(&buf[..len])?;
        Ok((pkt, from))
    }

    fn socket_for(&self, peer: SocketAddr) -> Result<&UdpSocket> {
        let primary_v4 = self.socket.local_addr()?.is_ipv4();
        if peer.is_ipv4() == primary_v4 {
            Ok(&self.socket)
        } else if let Some(ref v6) = self.ipv6_socket {
            Ok(v6)
        } else {
            Err(SonexError::Network(std::io::Error::new(
                std::io::ErrorKind::AddrNotAvailable,
                "no matching IPv4/IPv6 socket for peer address",
            )))
        }
    }
}
