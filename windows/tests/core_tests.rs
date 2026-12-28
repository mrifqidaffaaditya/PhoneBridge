use std::fs;
use std::path::Path;

use phonebridge::audio::drift::DriftCorrector;
use phonebridge::audio::jitter::JitterBuffer;
use phonebridge::crypto::{
    derive_handshake_keys, derive_session_keys, hex_decode_32, Crypto, ReplayWindow,
};
use phonebridge::input::inject::{InputEvent, InputState};
use phonebridge::input::mapping::{map_touch, MonitorRect};
use phonebridge::net::packet::{Header, Packet, PacketType, StreamId, MAX_VIDEO_CHUNK_LEN};
use phonebridge::session::reconnect_backoff;
use phonebridge::video::fragment::{fragment_frame, FrameReassembler, ReassembleResult};

fn hex_to_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn test_shared_vectors_json() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/vectors.json");
    let raw = fs::read_to_string(path).expect("read vectors.json");
    let v: serde_json::Value = serde_json::from_str(&raw).expect("parse vectors.json");

    let pairing_key = hex_decode_32(v["pairing_key_hex"].as_str().unwrap()).unwrap();
    let client_nonce: [u8; 16] = hex_to_bytes(v["client_nonce_hex"].as_str().unwrap())
        .try_into()
        .unwrap();
    let server_nonce: [u8; 16] = hex_to_bytes(v["server_nonce_hex"].as_str().unwrap())
        .try_into()
        .unwrap();
    let session_id = v["session_id"].as_u64().unwrap() as u32;

    let (hs_c2s, hs_s2c) = derive_handshake_keys(&pairing_key).unwrap();
    let (sess_c2s, sess_s2c) =
        derive_session_keys(&pairing_key, &client_nonce, &server_nonce).unwrap();

    assert_eq!(hs_c2s.to_vec(), hex_to_bytes(v["derived_keys"]["handshake_c2s_hex"].as_str().unwrap()));
    assert_eq!(hs_s2c.to_vec(), hex_to_bytes(v["derived_keys"]["handshake_s2c_hex"].as_str().unwrap()));
    assert_eq!(sess_c2s.to_vec(), hex_to_bytes(v["derived_keys"]["session_c2s_hex"].as_str().unwrap()));
    assert_eq!(sess_s2c.to_vec(), hex_to_bytes(v["derived_keys"]["session_s2c_hex"].as_str().unwrap()));

    let hello_wire = hex_to_bytes(v["packets"]["hello"]["wire_hex"].as_str().unwrap());
    let (_, hello_pt) = Crypto::open_handshake(&hs_c2s, &hello_wire).unwrap();
    assert_eq!(hello_pt, hex_to_bytes(v["packets"]["hello"]["plaintext_hex"].as_str().unwrap()));

    let ack_wire = hex_to_bytes(v["packets"]["hello_ack"]["wire_hex"].as_str().unwrap());
    let (_, ack_pt) = Crypto::open_handshake(&hs_s2c, &ack_wire).unwrap();
    assert_eq!(ack_pt, hex_to_bytes(v["packets"]["hello_ack"]["plaintext_hex"].as_str().unwrap()));

    let mut client_crypto = Crypto::new(sess_c2s, sess_s2c);
    let audio_wire = hex_to_bytes(v["packets"]["audio_speaker"]["wire_hex"].as_str().unwrap());
    let (_, audio_pt) = client_crypto.open(&audio_wire, session_id).unwrap();
    assert_eq!(audio_pt, hex_to_bytes(v["packets"]["audio_speaker"]["plaintext_hex"].as_str().unwrap()));

    // Replay of the exact same audio packet must fail.
    assert!(client_crypto.open(&audio_wire, session_id).is_err());

    let mut server_crypto = Crypto::new(sess_s2c, sess_c2s);
    let ping_wire = hex_to_bytes(v["packets"]["ping"]["wire_hex"].as_str().unwrap());
    let (_, ping_pt) = server_crypto.open(&ping_wire, session_id).unwrap();
    assert_eq!(ping_pt, hex_to_bytes(v["packets"]["ping"]["plaintext_hex"].as_str().unwrap()));
}

#[test]
fn test_packet_roundtrip_and_corruption() {
    let pkt = Packet {
        header: Header {
            packet_type: PacketType::Ping,
            stream: StreamId::Control,
            flags: 0,
            session: 99,
            counter: 7,
        },
        payload: vec![1, 2, 3, 4, 5, 6, 7, 8],
    };
    let wire = pkt.encode().unwrap();
    assert_eq!(Packet::decode(&wire).unwrap(), pkt);

    let mut bad_magic = wire.clone();
    bad_magic[0] = b'X';
    assert!(Packet::decode(&bad_magic).is_err());

    let mut bad_ver = wire.clone();
    bad_ver[2] = 9;
    assert!(Packet::decode(&bad_ver).is_err());
}

#[test]
fn test_replay_window_64() {
    let mut rw = ReplayWindow::default();
    assert!(rw.check(10));
    rw.accept(10);
    assert!(!rw.check(10));
    assert!(rw.check(100));
    rw.accept(100);
    assert!(!rw.check(36)); // 100 - 36 = 64 -> outside window
    assert!(rw.check(37));  // 100 - 37 = 63 -> inside window
    rw.accept(37);
    assert!(!rw.check(37));
}

#[test]
fn test_jitter_buffer_reorder_and_loss() {
    let mut jb = JitterBuffer::new(5, 8);
    jb.push(0, vec![1; 8]);
    jb.push(2, vec![3; 8]);
    jb.push(3, vec![4; 8]);
    jb.push(4, vec![5; 8]);
    assert_eq!(jb.pop(), vec![1; 8]);
    // seq 1 missing -> silence and adaptive target increases
    assert_eq!(jb.pop(), vec![0; 8]);
    assert!(jb.target_ms() > 20);
    assert_eq!(jb.pop(), vec![3; 8]);
}

#[test]
fn test_drift_corrector() {
    let dc = DriftCorrector::new(2, 10, 2);
    let pcm = vec![1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0];
    assert_eq!(dc.adjust(&pcm, 10).len(), pcm.len());
    assert_eq!(dc.adjust(&pcm, 15).len(), pcm.len() - 4);
    assert_eq!(dc.adjust(&pcm, 5).len(), pcm.len() + 4);
}

#[test]
fn test_video_fragment_and_drop_requests_keyframe() {
    let frame = vec![0xAA; MAX_VIDEO_CHUNK_LEN * 2 + 123];
    let frags = fragment_frame(1, &frame).unwrap();
    assert_eq!(frags.len(), 3);

    let mut reasm = FrameReassembler::default();
    assert_eq!(reasm.push(frags[0].clone()), ReassembleResult::Incomplete);
    assert_eq!(reasm.push(frags[2].clone()), ReassembleResult::Incomplete);
    assert_eq!(
        reasm.push(frags[1].clone()),
        ReassembleResult::Complete {
            frame_id: 1,
            data: frame.clone()
        }
    );

    // Drop incomplete frame 2 when frame 3 arrives.
    let f2 = fragment_frame(2, &vec![0xBB; MAX_VIDEO_CHUNK_LEN * 2]).unwrap();
    let f3 = fragment_frame(3, &vec![0xCC; MAX_VIDEO_CHUNK_LEN * 2]).unwrap();
    assert_eq!(reasm.push(f2[0].clone()), ReassembleResult::Incomplete);
    assert_eq!(
        reasm.push(f3[0].clone()),
        ReassembleResult::DroppedRequestKeyframe { dropped_frame_id: 2 }
    );
}

#[test]
fn test_map_touch_and_input_dedup_release() {
    let mon = MonitorRect {
        x: 1920,
        y: 0,
        width: 1280,
        height: 720,
    };
    assert_eq!(map_touch(0.0, 0.0, mon), (1920, 0));
    assert_eq!(map_touch(1.0, 1.0, mon), (3199, 719));
    assert_eq!(map_touch(-0.5, 2.0, mon), (1920, 719));

    let mut state = InputState::default();
    assert!(state.should_apply(10, true));
    assert!(!state.should_apply(10, true));
    state.inject(&InputEvent::KeyDown { vk: 0x41 }).unwrap();
    assert!(state.pressed_keys.contains(&0x41));
    state.release_all();
    assert!(state.pressed_keys.is_empty());

    assert_eq!(reconnect_backoff(0).as_secs(), 1);
    assert_eq!(reconnect_backoff(1).as_secs(), 2);
    assert_eq!(reconnect_backoff(2).as_secs(), 4);
    assert_eq!(reconnect_backoff(10).as_secs(), 5);
}
