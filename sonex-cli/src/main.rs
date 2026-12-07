use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sonex_core::audio;
use sonex_core::jitter::JitterBuffer;
use sonex_core::packet::{
    flags, AudioCodec, AudioPacket, PacketHeader, PcmI16Codec, PACKET_VERSION,
};
use sonex_core::stun::{NatKind, DEFAULT_STUN_SERVERS};
use sonex_core::transport::UdpTransport;
use sonex_core::{EngineConfig, SonexEngine, StreamDirection};

fn print_usage() {
    eprintln!(
        "Sonex CLI — Low-Latency P2P UDP Audio Engine (Stage 1 Verification)

USAGE:
  sonex-cli devices
  sonex-cli stun [--bind 0.0.0.0:0]
  sonex-cli self-test
  sonex-cli stream --mode <send|recv|duplex> [OPTIONS]

STREAM OPTIONS:
  --bind <ADDR>       Local UDP bind address (default: 0.0.0.0:0)
  --peer <IP:PORT>    Remote peer UDP address
  --input <NAME>      Input audio device name (substring match)
  --output <NAME>     Output audio device name (substring match)
  --rate <HZ>         Sample rate in Hz (default: 48000)
  --channels <1|2>    Channel count (default: 1)
  --frame-ms <MS>     Packet frame duration in ms (default: 10)
  --stun              Discover and print public address via Google/Cloudflare STUN
  --punch             Send UDP hole-punch probes to --peer before streaming"
    );
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return;
    }

    match args[0].as_str() {
        "devices" => cmd_devices(),
        "stun" => cmd_stun(&args[1..]),
        "self-test" => cmd_self_test(),
        "stream" => cmd_stream(&args[1..]),
        _ => print_usage(),
    }
}

fn cmd_devices() {
    println!("=== Input Devices ===");
    match audio::list_input_devices() {
        Ok(devs) => {
            for d in devs {
                let mark = if d.is_default { " [default]" } else { "" };
                println!("  [{}] {}{}", d.index, d.name, mark);
            }
        }
        Err(e) => eprintln!("Error listing input devices: {e}"),
    }

    println!("\n=== Output Devices ===");
    match audio::list_output_devices() {
        Ok(devs) => {
            for d in devs {
                let mark = if d.is_default { " [default]" } else { "" };
                println!("  [{}] {}{}", d.index, d.name, mark);
            }
        }
        Err(e) => eprintln!("Error listing output devices: {e}"),
    }
}

fn cmd_stun(args: &[String]) {
    let mut bind = "0.0.0.0:0".to_string();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--bind" && i + 1 < args.len() {
            bind = args[i + 1].clone();
            i += 2;
        } else {
            i += 1;
        }
    }

    let transport = match UdpTransport::bind(&bind) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Failed to bind {bind}: {e}");
            std::process::exit(1);
        }
    };
    println!("Local IPv4 UDP socket: {}", transport.local_addr().unwrap());
    if let Some(v6) = transport.ipv6_local_addr() {
        println!("Local IPv6 UDP socket: {v6}");
    }
    println!("Probing NAT via Google STUN + Cloudflare STUN...");

    match transport.probe_nat(Duration::from_secs(2)) {
        Ok(report) => {
            println!(
                "IPv4 Primary   : {} (via {})",
                report.primary_addr, report.primary_server
            );
            if let (Some(sec), Some(srv)) = (report.secondary_addr, report.secondary_server) {
                println!("IPv4 Secondary : {sec} (via {srv})");
            }
            match report.nat_kind {
                NatKind::Cone => println!("NAT Type       : Cone NAT (P2P friendly)"),
                NatKind::Symmetric { stride } => println!(
                    "NAT Type       : Symmetric NAT (port stride = {stride:+}, use --punch + auto-latch)"
                ),
                NatKind::Unknown => println!("NAT Type       : Unknown (secondary STUN unreachable)"),
            }
        }
        Err(e) => {
            eprintln!("IPv4 STUN discovery failed: {e}");
        }
    }

    match transport.discover_ipv6_addr(DEFAULT_STUN_SERVERS, Duration::from_secs(2)) {
        Ok((v6_addr, srv)) => {
            println!("IPv6 Public    : {v6_addr} (via {srv})");
        }
        Err(_) => {
            println!("IPv6 Public    : unavailable on this network");
        }
    }
}

fn cmd_self_test() {
    println!("Running UDP + Packet + JitterBuffer loopback self-test...");

    let tx = UdpTransport::bind("127.0.0.1:0").expect("bind tx");
    let rx = UdpTransport::bind("127.0.0.1:0").expect("bind rx");
    rx.set_read_timeout(Some(Duration::from_millis(500)))
        .expect("set timeout");
    let rx_addr = rx.local_addr().expect("rx addr");

    let codec = PcmI16Codec;
    let sample_rate = 48_000u32;
    let frame_samples = 480usize; // 10 ms at 48 kHz mono
    let total_packets = 20u32;

    let mut payload = Vec::new();
    let mut wire = Vec::new();
    let mut sent_ref = Vec::new();

    // Send 20 packets of a 440 Hz sine wave, intentionally swapping packets 5 & 6
    // to verify out-of-order jitter-buffer recovery.
    let mut queued_pkt_5 = None;
    for seq in 0..total_packets {
        let samples: Vec<f32> = (0..frame_samples)
            .map(|n| {
                let t = (seq as usize * frame_samples + n) as f32 / sample_rate as f32;
                (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5
            })
            .collect();
        sent_ref.push(samples.clone());

        codec.encode_f32(&samples, &mut payload).unwrap();
        let pkt = AudioPacket {
            header: PacketHeader {
                version: PACKET_VERSION,
                kind: codec.kind(),
                flags: flags::NONE,
                channels: 1,
                sample_rate,
                sequence: seq,
                timestamp_ms: seq as u64 * 10,
                payload_len: payload.len() as u16,
            },
            payload: payload.clone(),
        };

        if seq == 5 {
            queued_pkt_5 = Some(pkt);
            continue;
        }
        tx.send_packet(&pkt, rx_addr, &mut wire).unwrap();
        if seq == 6 {
            if let Some(p5) = queued_pkt_5.take() {
                tx.send_packet(&p5, rx_addr, &mut wire).unwrap();
            }
        }
    }

    let mut jb = JitterBuffer::new(2, 32);
    let mut recv_buf = [0u8; 2048];
    for _ in 0..total_packets {
        let (pkt, _) = rx.recv_packet(&mut recv_buf).expect("recv udp packet");
        jb.push(pkt);
    }

    let mut decoded = Vec::new();
    let mut recovered = 0u32;
    while let Some(pkt) = jb.pop() {
        assert_eq!(pkt.header.sequence, recovered);
        codec.decode_to_f32(&pkt.payload, &mut decoded).unwrap();
        for (a, b) in sent_ref[recovered as usize].iter().zip(decoded.iter()) {
            assert!((a - b).abs() < 1e-4, "audio sample mismatch at seq {recovered}");
        }
        recovered += 1;
    }

    assert_eq!(recovered, total_packets);
    println!(
        "PASS: {recovered}/{total_packets} UDP packets transmitted, reordered, and decoded with <1e-4 PCM error."
    );
}

fn cmd_stream(args: &[String]) {
    let mut cfg = EngineConfig::default();
    let mut use_stun = false;
    let mut do_punch = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" if i + 1 < args.len() => {
                cfg.direction = match args[i + 1].as_str() {
                    "send" => StreamDirection::SendOnly,
                    "recv" => StreamDirection::ReceiveOnly,
                    "duplex" => StreamDirection::Duplex,
                    other => {
                        eprintln!("Invalid --mode: {other}");
                        std::process::exit(1);
                    }
                };
                i += 2;
            }
            "--bind" if i + 1 < args.len() => {
                cfg.bind_addr = args[i + 1].clone();
                i += 2;
            }
            "--peer" if i + 1 < args.len() => {
                cfg.peer_addr = Some(args[i + 1].parse::<SocketAddr>().expect("invalid --peer"));
                i += 2;
            }
            "--input" if i + 1 < args.len() => {
                cfg.input_device = Some(args[i + 1].clone());
                i += 2;
            }
            "--output" if i + 1 < args.len() => {
                cfg.output_device = Some(args[i + 1].clone());
                i += 2;
            }
            "--rate" if i + 1 < args.len() => {
                cfg.sample_rate = args[i + 1].parse().expect("invalid --rate");
                i += 2;
            }
            "--channels" if i + 1 < args.len() => {
                cfg.channels = args[i + 1].parse().expect("invalid --channels");
                i += 2;
            }
            "--frame-ms" if i + 1 < args.len() => {
                cfg.frame_duration_ms = args[i + 1].parse().expect("invalid --frame-ms");
                i += 2;
            }
            "--stun" => {
                use_stun = true;
                i += 1;
            }
            "--punch" => {
                do_punch = true;
                i += 1;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(1);
            }
        }
    }

    let mut engine = SonexEngine::new(cfg.clone()).expect("create SonexEngine");
    println!("Bound local UDP: {}", engine.local_addr().unwrap());

    if use_stun {
        match engine.discover_public_addr(DEFAULT_STUN_SERVERS, Duration::from_secs(2)) {
            Ok((addr, srv)) => println!("Public STUN address: {addr} (via {srv})"),
            Err(e) => eprintln!("Warning: STUN discovery failed: {e}"),
        }
    }

    if do_punch {
        if let Some(peer) = cfg.peer_addr {
            println!("Sending UDP hole-punch probes to {peer}...");
            engine
                .punch(peer, 5, Duration::from_millis(50))
                .expect("punch failed");
        } else {
            eprintln!("--punch requires --peer <IP:PORT>");
        }
    }

    engine.start().expect("start SonexEngine");
    println!("Streaming started (Ctrl+C to stop)...");

    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    ctrlc::set_handler(move || {
        stop_flag.store(true, Ordering::SeqCst);
    })
    .expect("set Ctrl+C handler");

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_secs(1));
        let s = engine.stats();
        let ping_str = if s.ping_ms >= 0.0 {
            format!("{:.1}ms", s.ping_ms)
        } else {
            "--".to_string()
        };
        println!(
            "tx: {} pkts ({} B) | rx: {} pkts ({} B) | ping: {} | lat: {:.1}ms | in: {:.2} | out: {:.2} | late: {} | lost: {}",
            s.packets_sent,
            s.bytes_sent,
            s.packets_received,
            s.bytes_received,
            ping_str,
            s.estimated_latency_ms,
            s.input_peak,
            s.output_peak,
            s.dropped_late,
            s.lost_frames
        );
    }

    engine.stop();
    println!("Stopped cleanly.");
}
