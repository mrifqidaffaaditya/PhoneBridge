#!/usr/bin/env python3
"""
Pure-Python RFC 8439 ChaCha20-Poly1305 + RFC 5869 HKDF-SHA256 generator and
verifier for PhoneBridge testdata/vectors.json.

No third-party dependencies required. Self-tests against RFC 8439 Section 2.8.2
and RFC 5869 Test Case 1 before generating or verifying vectors.
"""

from __future__ import annotations

import hashlib
import hmac
import json
import struct
import sys
from pathlib import Path

MAGIC = b"PB"
VERSION = 1

TYPE_HELLO = 1
TYPE_HELLO_ACK = 2
TYPE_AUDIO = 3
TYPE_VIDEO = 4
TYPE_INPUT = 5
TYPE_ACK = 6
TYPE_CONTROL = 7
TYPE_PING = 8
TYPE_PONG = 9
TYPE_STOP = 10

STREAM_CONTROL = 0
STREAM_SPEAKER = 1
STREAM_MIC = 2
STREAM_VIDEO = 3
STREAM_INPUT = 4

FLAG_KEYFRAME = 0x01

INFO_HANDSHAKE_C2S = b"phonebridge-v1-handshake-c2s"
INFO_HANDSHAKE_S2C = b"phonebridge-v1-handshake-s2c"
INFO_SESSION_C2S = b"phonebridge-v1-session-c2s"
INFO_SESSION_S2C = b"phonebridge-v1-session-s2c"

HEADER_LEN = 20
TAG_LEN = 16
NONCE_LEN = 12
MAX_DATAGRAM = 1200


# --- RFC 5869 HKDF-SHA256 ---

def hkdf_sha256(ikm: bytes, salt: bytes, info: bytes, length: int = 32) -> bytes:
    if not salt:
        salt = b"\x00" * 32
    prk = hmac.new(salt, ikm, hashlib.sha256).digest()
    okm = b""
    t = b""
    counter = 1
    while len(okm) < length:
        t = hmac.new(prk, t + info + bytes([counter]), hashlib.sha256).digest()
        okm += t
        counter += 1
    return okm[:length]


# --- RFC 8439 ChaCha20 ---

def _rotl32(v: int, n: int) -> int:
    return ((v << n) & 0xFFFFFFFF) | (v >> (32 - n))


def _qround(state: list[int], a: int, b: int, c: int, d: int) -> None:
    state[a] = (state[a] + state[b]) & 0xFFFFFFFF
    state[d] ^= state[a]
    state[d] = _rotl32(state[d], 16)
    state[c] = (state[c] + state[d]) & 0xFFFFFFFF
    state[b] ^= state[c]
    state[b] = _rotl32(state[b], 12)
    state[a] = (state[a] + state[b]) & 0xFFFFFFFF
    state[d] ^= state[a]
    state[d] = _rotl32(state[d], 8)
    state[c] = (state[c] + state[d]) & 0xFFFFFFFF
    state[b] ^= state[c]
    state[b] = _rotl32(state[b], 7)


def chacha20_block(key: bytes, counter: int, nonce: bytes) -> bytes:
    constants = (0x61707865, 0x3320646E, 0x79622D32, 0x6B206574)
    key_words = struct.unpack("<8I", key)
    nonce_words = struct.unpack("<3I", nonce)
    init = list(constants) + list(key_words) + [counter & 0xFFFFFFFF] + list(nonce_words)
    work = init[:]
    for _ in range(10):
        _qround(work, 0, 4, 8, 12)
        _qround(work, 1, 5, 9, 13)
        _qround(work, 2, 6, 10, 14)
        _qround(work, 3, 7, 11, 15)
        _qround(work, 0, 5, 10, 15)
        _qround(work, 1, 6, 11, 12)
        _qround(work, 2, 7, 8, 13)
        _qround(work, 3, 4, 9, 14)
    out = [(work[i] + init[i]) & 0xFFFFFFFF for i in range(16)]
    return struct.pack("<16I", *out)


def chacha20_xor(key: bytes, counter: int, nonce: bytes, data: bytes) -> bytes:
    out = bytearray()
    for i in range(0, len(data), 64):
        ks = chacha20_block(key, counter + (i // 64), nonce)
        chunk = data[i : i + 64]
        out.extend(a ^ b for a, b in zip(chunk, ks))
    return bytes(out)


# --- RFC 8439 Poly1305 ---

def poly1305_mac(key: bytes, msg: bytes) -> bytes:
    p = (1 << 130) - 5
    r = int.from_bytes(key[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
    s = int.from_bytes(key[16:32], "little")
    acc = 0
    for i in range(0, len(msg), 16):
        block = msg[i : i + 16] + b"\x01"
        n = int.from_bytes(block, "little")
        acc = ((acc + n) * r) % p
    acc = (acc + s) & ((1 << 128) - 1)
    return acc.to_bytes(16, "little")


def _pad16(data: bytes) -> bytes:
    rem = len(data) % 16
    return b"" if rem == 0 else b"\x00" * (16 - rem)


def aead_seal(key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> tuple[bytes, bytes]:
    otk = chacha20_block(key, 0, nonce)[:32]
    ct = chacha20_xor(key, 1, nonce, plaintext)
    mac_data = (
        aad
        + _pad16(aad)
        + ct
        + _pad16(ct)
        + struct.pack("<QQ", len(aad), len(ct))
    )
    tag = poly1305_mac(otk, mac_data)
    return ct, tag


def aead_open(key: bytes, nonce: bytes, aad: bytes, ct: bytes, tag: bytes) -> bytes:
    otk = chacha20_block(key, 0, nonce)[:32]
    mac_data = (
        aad
        + _pad16(aad)
        + ct
        + _pad16(ct)
        + struct.pack("<QQ", len(aad), len(ct))
    )
    expected = poly1305_mac(otk, mac_data)
    if not hmac.compare_digest(expected, tag):
        raise ValueError("AEAD authentication tag mismatch")
    return chacha20_xor(key, 1, nonce, ct)


# --- PhoneBridge packet helpers ---

def encode_header(pkt_type: int, stream: int, flags: int, session: int, counter: int) -> bytes:
    return struct.pack(">2sBBBBHIQ", MAGIC, VERSION, pkt_type, stream, flags, 0, session, counter)


def decode_header(data: bytes) -> tuple[int, int, int, int, int]:
    if len(data) < HEADER_LEN:
        raise ValueError("header too short")
    magic, version, pkt_type, stream, flags, reserved, session, counter = struct.unpack(
        ">2sBBBBHIQ", data[:HEADER_LEN]
    )
    if magic != MAGIC:
        raise ValueError("bad magic")
    if version != VERSION:
        raise ValueError("unsupported version")
    if reserved != 0:
        raise ValueError("non-zero reserved")
    return pkt_type, stream, flags, session, counter


def session_nonce(counter: int) -> bytes:
    return b"\x00\x00\x00\x00" + struct.pack(">Q", counter)


def self_test() -> None:
    # RFC 8439 Section 2.8.2 test vector
    key = bytes.fromhex(
        "808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f"
    )
    nonce = bytes.fromhex("070000004041424344454647")
    aad = bytes.fromhex("50515253c0c1c2c3c4c5c6c7")
    pt = (
        b"Ladies and Gentlemen of the class of '99: If I could offer you only "
        b"one tip for the future, sunscreen would be it."
    )
    expected_tag = bytes.fromhex("1ae10b594f09e26a7e902ecbd0600691")
    ct, tag = aead_seal(key, nonce, aad, pt)
    assert tag == expected_tag, f"RFC 8439 tag mismatch: {tag.hex()}"
    assert aead_open(key, nonce, aad, ct, tag) == pt

    # RFC 5869 Test Case 1
    ikm = bytes([0x0B] * 22)
    salt = bytes.fromhex("000102030405060708090a0b0c")
    info = bytes.fromhex("f0f1f2f3f4f5f6f7f8f9")
    expected_okm = bytes.fromhex(
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
    )
    assert hkdf_sha256(ikm, salt, info, 42) == expected_okm, "RFC 5869 mismatch"


def generate_vectors() -> dict:
    pairing_key = bytes.fromhex(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
    )
    client_nonce = bytes.fromhex("a0a1a2a3a4a5a6a7a8a9aaabacadaeaf")
    server_nonce = bytes.fromhex("b0b1b2b3b4b5b6b7b8b9babbbcbdbebf")
    session_id = 0x12345678

    hs_c2s_key = hkdf_sha256(pairing_key, b"", INFO_HANDSHAKE_C2S)
    hs_s2c_key = hkdf_sha256(pairing_key, b"", INFO_HANDSHAKE_S2C)
    sess_salt = client_nonce + server_nonce
    sess_c2s_key = hkdf_sha256(pairing_key, sess_salt, INFO_SESSION_C2S)
    sess_s2c_key = hkdf_sha256(pairing_key, sess_salt, INFO_SESSION_S2C)

    # 1. HELLO
    hello_header = encode_header(TYPE_HELLO, STREAM_CONTROL, 0, 0, 0)
    hello_aead_nonce = bytes.fromhex("112233445566778899aabbcc")
    device_name = b"PixelTest"
    hello_payload = client_nonce + bytes([len(device_name)]) + device_name
    hello_ct, hello_tag = aead_seal(hs_c2s_key, hello_aead_nonce, hello_header, hello_payload)
    hello_wire = hello_header + hello_aead_nonce + hello_ct + hello_tag

    # 2. HELLO_ACK
    ack_header = encode_header(TYPE_HELLO_ACK, STREAM_CONTROL, 0, session_id, 0)
    ack_aead_nonce = bytes.fromhex("ccbbbaa99887766554433221")
    ack_payload = server_nonce + struct.pack(">I", session_id)
    ack_ct, ack_tag = aead_seal(hs_s2c_key, ack_aead_nonce, ack_header, ack_payload)
    ack_wire = ack_header + ack_aead_nonce + ack_ct + ack_tag

    # 3. AUDIO (speaker, 4 sample frames s16le)
    audio_counter = 1
    audio_header = encode_header(TYPE_AUDIO, STREAM_SPEAKER, 0, session_id, audio_counter)
    pcm = struct.pack("<4h", 0, 1000, -1000, 32767)
    audio_payload = struct.pack(">II", 42, 10080) + pcm
    audio_ct, audio_tag = aead_seal(sess_s2c_key, session_nonce(audio_counter), audio_header, audio_payload)
    audio_wire = audio_header + audio_ct + audio_tag

    # 4. PING (client -> server)
    ping_counter = 1
    ping_header = encode_header(TYPE_PING, STREAM_CONTROL, 0, session_id, ping_counter)
    ping_payload = struct.pack(">Q", 1735366800123)
    ping_ct, ping_tag = aead_seal(sess_c2s_key, session_nonce(ping_counter), ping_header, ping_payload)
    ping_wire = ping_header + ping_ct + ping_tag

    # 5. INPUT TOUCH_DOWN (client -> server)
    input_counter = 2
    input_header = encode_header(TYPE_INPUT, STREAM_INPUT, 0, session_id, input_counter)
    input_payload = struct.pack(">IBHHB", 7, 2, 32768, 16384, 1)
    input_ct, input_tag = aead_seal(sess_c2s_key, session_nonce(input_counter), input_header, input_payload)
    input_wire = input_header + input_ct + input_tag

    return {
        "comment": "Synthetic test vectors ONLY. Do NOT use these keys in production.",
        "version": VERSION,
        "pairing_key_hex": pairing_key.hex(),
        "client_nonce_hex": client_nonce.hex(),
        "server_nonce_hex": server_nonce.hex(),
        "session_id": session_id,
        "derived_keys": {
            "handshake_c2s_hex": hs_c2s_key.hex(),
            "handshake_s2c_hex": hs_s2c_key.hex(),
            "session_c2s_hex": sess_c2s_key.hex(),
            "session_s2c_hex": sess_s2c_key.hex(),
        },
        "packets": {
            "hello": {
                "direction": "c2s",
                "is_handshake": True,
                "aead_nonce_hex": hello_aead_nonce.hex(),
                "header_hex": hello_header.hex(),
                "plaintext_hex": hello_payload.hex(),
                "wire_hex": hello_wire.hex(),
            },
            "hello_ack": {
                "direction": "s2c",
                "is_handshake": True,
                "aead_nonce_hex": ack_aead_nonce.hex(),
                "header_hex": ack_header.hex(),
                "plaintext_hex": ack_payload.hex(),
                "wire_hex": ack_wire.hex(),
            },
            "audio_speaker": {
                "direction": "s2c",
                "is_handshake": False,
                "counter": audio_counter,
                "header_hex": audio_header.hex(),
                "plaintext_hex": audio_payload.hex(),
                "wire_hex": audio_wire.hex(),
            },
            "ping": {
                "direction": "c2s",
                "is_handshake": False,
                "counter": ping_counter,
                "header_hex": ping_header.hex(),
                "plaintext_hex": ping_payload.hex(),
                "wire_hex": ping_wire.hex(),
            },
            "input_touch_down": {
                "direction": "c2s",
                "is_handshake": False,
                "counter": input_counter,
                "header_hex": input_header.hex(),
                "plaintext_hex": input_payload.hex(),
                "wire_hex": input_wire.hex(),
            },
        },
    }


def verify_vectors(path: Path) -> None:
    data = json.loads(path.read_text(encoding="utf-8"))
    pairing_key = bytes.fromhex(data["pairing_key_hex"])
    client_nonce = bytes.fromhex(data["client_nonce_hex"])
    server_nonce = bytes.fromhex(data["server_nonce_hex"])

    hs_c2s = hkdf_sha256(pairing_key, b"", INFO_HANDSHAKE_C2S)
    hs_s2c = hkdf_sha256(pairing_key, b"", INFO_HANDSHAKE_S2C)
    sess_c2s = hkdf_sha256(pairing_key, client_nonce + server_nonce, INFO_SESSION_C2S)
    sess_s2c = hkdf_sha256(pairing_key, client_nonce + server_nonce, INFO_SESSION_S2C)

    assert hs_c2s.hex() == data["derived_keys"]["handshake_c2s_hex"]
    assert hs_s2c.hex() == data["derived_keys"]["handshake_s2c_hex"]
    assert sess_c2s.hex() == data["derived_keys"]["session_c2s_hex"]
    assert sess_s2c.hex() == data["derived_keys"]["session_s2c_hex"]

    for name, pkt in data["packets"].items():
        wire = bytes.fromhex(pkt["wire_hex"])
        assert len(wire) <= MAX_DATAGRAM, f"{name} exceeds MAX_DATAGRAM"
        header = wire[:HEADER_LEN]
        assert header.hex() == pkt["header_hex"], f"{name} header mismatch"
        _, _, _, _, counter = decode_header(header)
        if pkt["is_handshake"]:
            nonce = wire[HEADER_LEN : HEADER_LEN + NONCE_LEN]
            assert nonce.hex() == pkt["aead_nonce_hex"]
            ct_tag = wire[HEADER_LEN + NONCE_LEN :]
            key = hs_c2s if pkt["direction"] == "c2s" else hs_s2c
        else:
            nonce = session_nonce(counter)
            ct_tag = wire[HEADER_LEN:]
            key = sess_c2s if pkt["direction"] == "c2s" else sess_s2c
        pt = aead_open(key, nonce, header, ct_tag[:-TAG_LEN], ct_tag[-TAG_LEN:])
        assert pt.hex() == pkt["plaintext_hex"], f"{name} plaintext mismatch"

        # Tamper check: flipping 1 bit must fail authentication
        bad_ct_tag = bytearray(ct_tag)
        bad_ct_tag[-1] ^= 0x01
        try:
            aead_open(key, nonce, header, bytes(bad_ct_tag[:-TAG_LEN]), bytes(bad_ct_tag[-TAG_LEN:]))
            raise AssertionError(f"{name} failed tamper test")
        except ValueError:
            pass

    print(f"OK: self-test (RFC 8439 + RFC 5869) and all {len(data['packets'])} vectors verified.")


def main() -> None:
    out_path = Path(__file__).resolve().parent.parent / "testdata" / "vectors.json"
    self_test()
    if "--verify" in sys.argv:
        verify_vectors(out_path)
    else:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        vectors = generate_vectors()
        out_path.write_text(json.dumps(vectors, indent=2) + "\n", encoding="utf-8")
        verify_vectors(out_path)


if __name__ == "__main__":
    main()
