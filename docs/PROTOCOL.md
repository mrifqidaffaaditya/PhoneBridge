# PhoneBridge Protocol Specification (v1)

Dokumen ini melengkapi dan memperjelas bagian protokol pada [PRD.md](./PRD.md) agar implementasi Windows (Rust) dan Android (Kotlin) interoperabel 100%.

## 1. Transport & Endianness

- **Transport:** UDP unicast.
- **Peran:** Laptop (Windows) mendengarkan pada `0.0.0.0:50505` (dapat dikonfigurasi). HP (Android) bertindak sebagai klien.
- **Ukuran datagram maksimum:** `1200` byte (untuk menghindari fragmentasi IP di Wi-Fi).
- **Endianness:**
  - Semua angka di header dan metadata payload menggunakan **big-endian** (network byte order).
  - Pengecualian eksplisit: sampel audio **PCM 16-bit signed** pada payload `AUDIO` menggunakan **little-endian (`s16le`)** sesuai format native WASAPI dan `AudioRecord`/`AudioTrack`.

## 2. Format Header (20 byte)

| Offset | Ukuran | Field | Nilai / Keterangan |
| --- | --- | --- | --- |
| 0 | 2 byte | `magic` | ASCII `PB` (`0x50 0x42`) |
| 2 | 1 byte | `version` | `1` |
| 3 | 1 byte | `type` | Kode tipe paket (lihat bagian 4) |
| 4 | 1 byte | `stream` | `0`=control, `1`=speaker, `2`=mic, `3`=video, `4`=input |
| 5 | 1 byte | `flags` | Bit 0 (`0x01`) = `KEYFRAME` (khusus video). Bit lain wajib `0`. |
| 6 | 2 byte | `reserved` | Wajib `0x0000` |
| 8 | 4 byte | `session` | ID sesi 32-bit acak (`0` saat `HELLO`) |
| 12 | 8 byte | `counter` | Counter paket 64-bit naik per arah (`0` saat `HELLO`/`HELLO_ACK`) |

Seluruh 20 byte header dipakai sebagai **Associated Authenticated Data (AAD)** pada ChaCha20-Poly1305.

## 3. Enkripsi & KDF

- **Algoritma AEAD:** `ChaCha20-Poly1305` (RFC 8439), kunci 32 byte, nonce 12 byte, tag 16 byte.
- **KDF:** `HKDF-SHA256` (RFC 5869), output 32 byte.

### Kunci Pairing

- Dibangkitkan secara acak (CSPRNG) oleh laptop: **32 byte**.
- Direpresentasikan pada URI QR dan input manual sebagai **64 karakter hex huruf kecil**:
  `phonebridge://pair?ip=<ipv4>&port=50505&key=<64-hex>`

### Kunci Handshake (`HELLO` dan `HELLO_ACK`)

- `salt`: kosong (`""`, diperlakukan sebagai 32 byte nol oleh RFC 5869).
- `info` (HP → Laptop, `HELLO`): `b"phonebridge-v1-handshake-c2s"`
- `info` (Laptop → HP, `HELLO_ACK`): `b"phonebridge-v1-handshake-s2c"`
- Wire format paket handshake:
  `[header 20B] [random_nonce 12B] [ciphertext] [tag 16B]`
- Nilai header: `session = 0` pada `HELLO`, `session = assigned_session_id` pada `HELLO_ACK`, `counter = 0`.

### Kunci Sesi (seluruh paket selain `HELLO` / `HELLO_ACK`)

- `salt`: `client_nonce (16B) || server_nonce (16B)` (total 32 byte).
- `info` (HP → Laptop): `b"phonebridge-v1-session-c2s"`
- `info` (Laptop → HP): `b"phonebridge-v1-session-s2c"`
- Nonce AEAD 12 byte (deterministik, tidak dikirim terpisah):
  `[0x00, 0x00, 0x00, 0x00] || counter_be (8B)`
- Wire format paket sesi:
  `[header 20B] [ciphertext] [tag 16B]`

### Anti-Replay

- Penerima menjaga `highest_counter: u64` dan bitmask 64-bit `window`.
- Paket dengan `counter` lebih tua dari `highest_counter - 63` ditolak.
- Paket dengan `counter` yang bit-nya sudah diset di `window` ditolak.
- Counter hanya diperbarui **setelah** dekripsi dan autentikasi AEAD berhasil.
- Sesi baru di laptop baru dianggap aktif setelah menerima paket valid pertama yang terenkripsi dengan **kunci sesi**, sehingga replay `HELLO` lama tidak mengganti sesi aktif.

## 4. Tipe Paket & Skema Payload

| Tipe | Kode | Stream | Skema Payload (plaintext) |
| --- | --- | --- | --- |
| `HELLO` | 1 | 0 | `client_nonce[16]`, `name_len: u8`, `device_name_utf8[name_len]` (maks 64 byte) |
| `HELLO_ACK` | 2 | 0 | `server_nonce[16]`, `session_id: u32` |
| `AUDIO` | 3 | 1 / 2 | `seq: u32`, `sample_pos: u32`, `pcm_s16le[...]` |
| `VIDEO` | 4 | 3 | `frame_id: u32`, `frag_index: u16`, `frag_count: u16`, `h264_chunk[...]` |
| `INPUT` | 5 | 4 | `event_id: u32`, `kind: u8`, `data[...]` |
| `ACK` | 6 | 4 | `event_id: u32` |
| `CONTROL` | 7 | 0 | `command: u8`, `arg[...]` |
| `PING` | 8 | 0 | `timestamp_ms: u64` |
| `PONG` | 9 | 0 | `timestamp_ms: u64` |
| `STOP` | 10 | 0 | `reason: u8` |

### Detail Audio

- **Format:** PCM 16-bit signed (`s16le`), 48 kHz.
- **Speaker (stream 1):** stereo (2 ch), 5 ms/paket = 240 frame = **960 byte** PCM.
  Total datagram: `20 (hdr) + 8 (seq+pos) + 960 (pcm) + 16 (tag) = 1004 byte`.
- **Mikrofon (stream 2):** mono (1 ch), 10 ms/paket = 480 frame = **960 byte** PCM.
  Total datagram: `1004 byte`.

### Detail Video

- Overhead paket video: `20 (hdr) + 8 (frame+idx+count) + 16 (tag) = 44 byte`.
- Ukuran potongan H.264 maksimum per datagram: **`1156 byte`**.
- Jika satu potongan hilang atau frame baru datang sebelum frame lama lengkap, buang frame lama dan kirim `CONTROL` perintah `REQUEST_KEYFRAME`.

### Detail `CONTROL`

| Kode | Nama | Argumen |
| --- | --- | --- |
| 1 | `SPEAKER_ENABLE` | `enabled: u8` (`0`/`1`) |
| 2 | `MIC_ENABLE` | `enabled: u8` (`0`/`1`) |
| 3 | `VIDEO_ENABLE` | `enabled: u8` (`0`/`1`) |
| 4 | `REQUEST_KEYFRAME` | kosong |
| 5 | `STATS_REPORT` | `rtt_ms: u16`, `loss_permille: u16` |

### Detail `INPUT`

| Kode | Jenis | Data | Reliable (ACK + retry)? |
| --- | --- | --- | --- |
| 1 | `TOUCH_MOVE` | `x_norm: u16` (0..65535), `y_norm: u16` | Tidak |
| 2 | `TOUCH_DOWN` | `x_norm: u16`, `y_norm: u16`, `button: u8` | Ya |
| 3 | `TOUCH_UP` | `x_norm: u16`, `y_norm: u16`, `button: u8` | Ya |
| 4 | `CURSOR_DELTA` | `dx: i16`, `dy: i16` | Tidak |
| 5 | `SCROLL` | `dx: i16`, `dy: i16` | Tidak |
| 6 | `KEY_DOWN` | `vk: u16` | Ya |
| 7 | `KEY_UP` | `vk: u16` | Ya |
| 8 | `TEXT_UTF8` | `text_len: u8`, `utf8[text_len]` | Ya |

- Tombol (`button`): `1` = kiri, `2` = kanan, `3` = tengah.
- Event reliable dikirim ulang setiap **30 ms** sampai menerima `ACK(event_id)`, maksimal **5 kali**, dan dideduplikasi di sisi penerima.
- Saat sesi keluar dari state `Connected`, penerima wajib melepaskan semua tombol mouse dan keyboard yang sedang ditekan.

### Detail `STOP`

| Kode | Alasan |
| --- | --- |
| 0 | Normal (pengguna menekan Berhenti) |
| 1 | Timeout / koneksi terputus |
| 2 | Sesi tidak valid / ditolak |
| 3 | Aplikasi ditutup |

## 5. Keepalive & Reconnect

- `PING` dikirim setiap **1 detik**.
- Tanpa `PONG` selama **5 detik**, klien berpindah ke `Reconnecting` dengan backoff eksponensial: **1 s, 2 s, 4 s, lalu tetap 5 s**.
- State sesi: `Idle` → `Connecting` → `Connected` → `Reconnecting` → `Connected` atau `Idle`.

## 6. Test Vectors

`testdata/vectors.json` berisi vektor uji sintetis (bukan kunci pengguna) untuk memverifikasi kesesuaian implementasi header, HKDF-SHA256, ChaCha20-Poly1305, dan handshake antara Rust dan Kotlin.
