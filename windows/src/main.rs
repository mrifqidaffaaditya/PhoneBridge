use anyhow::Result;
use std::env;
use std::time::{Duration, Instant};

use phonebridge::audio::gain::apply_gain_s16le;
use phonebridge::audio::loopback::LoopbackCapture;
use phonebridge::audio::render::CableRender;
use phonebridge::config::Config;
use phonebridge::input::inject::InputEvent;
use phonebridge::input::mapping::enable_per_monitor_dpi_awareness;
use phonebridge::net::packet::{
    decode_ping_pong, encode_ack, encode_ping_pong, AudioPayload, ControlCommand, ControlPayload,
    Header, PacketType, StreamId,
};
use phonebridge::net::socket::BridgeSocket;
use phonebridge::pairing::qr::{build_pairing_uri, render_ascii_qr};
use phonebridge::session::ServerSession;

fn print_usage() {
    eprintln!("PhoneBridge Windows host");
    eprintln!("Usage:");
    eprintln!("  phonebridge run       Start UDP server on configured port");
    eprintln!("  phonebridge devices   List available audio render devices");
    eprintln!("  phonebridge pair      Print pairing URI and QR code");
}

fn cmd_devices() -> Result<()> {
    let devices = LoopbackCapture::list_render_devices()?;
    if devices.is_empty() {
        println!("No Windows WASAPI render devices available on this platform.");
    } else {
        for (idx, name) in devices.iter().enumerate() {
            println!("[{idx}] {name}");
        }
    }
    Ok(())
}

fn detect_local_ip() -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if !addr.ip().is_loopback() && !addr.ip().is_unspecified() {
                    return addr.ip().to_string();
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

fn cmd_pair(cfg: &Config) -> Result<()> {
    let key = cfg.pairing_key()?;
    let ip = if cfg.bind_ip == "0.0.0.0" {
        detect_local_ip()
    } else {
        cfg.bind_ip.clone()
    };
    let uri = build_pairing_uri(&ip, cfg.port, &key);
    println!("Pairing URI (simpan pribadi, jangan bagikan ke publik):");
    println!("{uri}\n");
    println!("{}", render_ascii_qr(&uri)?);
    Ok(())
}

fn cmd_run(cfg: &Config) -> Result<()> {
    enable_per_monitor_dpi_awareness();
    let bind_addr = format!("{}:{}", cfg.bind_ip, cfg.port);
    let socket = BridgeSocket::bind(&bind_addr)?;
    let mut session = ServerSession::new(cfg.pairing_key()?)?;
    let mut cable = CableRender::new(Some(cfg.cable_device_name.clone()));
    let _ = cable.open();
    println!("PhoneBridge listening on {}", socket.local_addr()?);

    loop {
        if let Some((buf, peer)) = socket.recv_from()? {
            if let Ok(hdr) = Header::decode(&buf) {
                if hdr.packet_type == PacketType::Hello {
                    if let Ok(ack) = session.handle_hello(&buf, peer) {
                        let _ = socket.send_to(&ack, peer);
                    }
                    continue;
                }
            }

            if let Ok((hdr, payload)) = session.open_packet(&buf, peer) {
                match hdr.packet_type {
                    PacketType::Ping => {
                        if let Ok(ts) = decode_ping_pong(&payload) {
                            if let Some(crypto) = session.active_crypto.as_mut() {
                                let pong_hdr = Header {
                                    packet_type: PacketType::Pong,
                                    stream: StreamId::Control,
                                    flags: 0,
                                    session: hdr.session,
                                    counter: 0,
                                };
                                if let Ok(wire) = crypto.seal(pong_hdr, &encode_ping_pong(ts)) {
                                    let _ = socket.send_to(&wire, peer);
                                }
                            }
                        }
                    }
                    PacketType::Audio if hdr.stream == StreamId::Mic => {
                        if let Ok(mut audio) = AudioPayload::decode(&payload) {
                            apply_gain_s16le(&mut audio.pcm_s16le, cfg.mic_gain_percent);
                            let _ = cable.write(&audio.pcm_s16le);
                        }
                    }
                    PacketType::Control => {
                        if let Ok(ctrl) = ControlPayload::decode(&payload) {
                            match ctrl.command {
                                ControlCommand::SpeakerEnable
                                | ControlCommand::MicEnable
                                | ControlCommand::VideoEnable
                                | ControlCommand::RequestKeyframe
                                | ControlCommand::StatsReport => {}
                            }
                        }
                    }
                    PacketType::Input => {
                        if let Ok((event_id, ev)) = InputEvent::decode(&payload) {
                            let reliable = ev.is_reliable();
                            if session.input_state.should_apply(event_id, reliable) {
                                let _ = session.input_state.inject(&ev);
                            }
                            if reliable {
                                if let Some(crypto) = session.active_crypto.as_mut() {
                                    let ack_hdr = Header {
                                        packet_type: PacketType::Ack,
                                        stream: StreamId::Input,
                                        flags: 0,
                                        session: hdr.session,
                                        counter: 0,
                                    };
                                    if let Ok(wire) = crypto.seal(ack_hdr, &encode_ack(event_id)) {
                                        let _ = socket.send_to(&wire, peer);
                                    }
                                }
                            }
                        }
                    }
                    PacketType::Stop => {
                        session.transition_disconnected(false);
                    }
                    _ => {}
                }
            }
        } else if session.state == phonebridge::session::SessionState::Connected
            && Instant::now().duration_since(session.last_activity) > Duration::from_secs(5)
        {
            session.transition_disconnected(true);
        }
    }
}

fn pause_before_exit() {
    use std::io::{self, Write};
    print!("\nTekan Enter untuk keluar...");
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().read_line(&mut line);
}

fn cmd_interactive(cfg: &Config) -> Result<()> {
    println!("=== PhoneBridge Windows Host ===");
    println!("Port UDP       : {}", cfg.port);
    println!("Boost Output   : {}%", cfg.speaker_gain_percent);
    println!("Boost Input    : {}%", cfg.mic_gain_percent);
    println!();
    println!("Perintah CLI yang tersedia:");
    println!("  phonebridge run       Jalankan server UDP");
    println!("  phonebridge devices   Lihat daftar perangkat audio");
    println!("  phonebridge pair      Tampilkan QR pairing");
    println!();
    cmd_pair(cfg)?;
    println!("\nMenjalankan server (tutup jendela ini atau tekan Ctrl+C untuk berhenti)...");
    cmd_run(cfg)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let no_args = args.len() <= 1;

    let result = (|| -> Result<()> {
        let cfg_path = Config::default_path();
        let cfg = if cfg_path.exists() {
            Config::load(&cfg_path)?
        } else {
            let generated = Config::generate_default();
            let _ = generated.save(&cfg_path);
            generated
        };

        match args.get(1).map(String::as_str) {
            Some("devices") => cmd_devices(),
            Some("pair") => cmd_pair(&cfg),
            Some("run") => cmd_run(&cfg),
            Some("--help") | Some("-h") | Some("help") => {
                print_usage();
                Ok(())
            }
            Some(other) => {
                eprintln!("Perintah tidak dikenal: {other}\n");
                print_usage();
                Ok(())
            }
            None => cmd_interactive(&cfg),
        }
    })();

    if let Err(err) = result {
        eprintln!("\nError: {err:#}");
        if no_args {
            pause_before_exit();
        }
        std::process::exit(1);
    }
}
