use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use crate::error::Result;
use crate::packet::{AudioPacket, PacketKind};
use crate::stun;

/// Non-blocking / timeout-configurable UDP P2P transport with STUN & hole-punch support.
#[derive(Clone, Debug)]
pub struct UdpTransport {
    socket: Arc<UdpSocket>,
}

impl UdpTransport {
    /// Bind a new UDP socket to `bind_addr` (e.g. `"0.0.0.0:0"` or `"0.0.0.0:50000"`).
    pub fn bind(bind_addr: &str) -> Result<Self> {
        let socket = UdpSocket::bind(bind_addr)?;
        Ok(Self {
            socket: Arc::new(socket),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.socket.local_addr()?)
    }

    pub fn socket(&self) -> &UdpSocket {
        &self.socket
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<()> {
        Ok(self.socket.set_read_timeout(timeout)?)
    }

    /// Discover the external NAT-mapped address using the provided STUN servers
    /// (defaults to Google + Cloudflare STUN servers if empty).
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

    /// Send UDP hole-punch probe packets to `peer` so both peers' NATs open a
    /// bidirectional pinhole.
    pub fn punch(&self, peer: SocketAddr, attempts: u32, interval: Duration) -> Result<()> {
        let mut wire = Vec::with_capacity(32);
        for seq in 0..attempts {
            let pkt = AudioPacket::control(PacketKind::Punch, seq, 0);
            pkt.encode_into(&mut wire)?;
            let _ = self.socket.send_to(&wire, peer);
            if seq + 1 < attempts && !interval.is_zero() {
                std::thread::sleep(interval);
            }
        }
        Ok(())
    }

    /// Encode and send a single `AudioPacket` to `peer`.
    pub fn send_packet(
        &self,
        packet: &AudioPacket,
        peer: SocketAddr,
        scratch: &mut Vec<u8>,
    ) -> Result<usize> {
        packet.encode_into(scratch)?;
        let sent = self.socket.send_to(scratch, peer)?;
        Ok(sent)
    }

    /// Receive and decode a single `AudioPacket` from the socket.
    pub fn recv_packet(&self, buf: &mut [u8]) -> Result<(AudioPacket, SocketAddr)> {
        let (len, from) = self.socket.recv_from(buf)?;
        let pkt = AudioPacket::decode(&buf[..len])?;
        Ok((pkt, from))
    }
}
