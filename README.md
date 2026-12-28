# PhoneBridge

Tool gratis dan ringan untuk menjadikan HP Android sebagai **speaker**, **mikrofon**, **monitor tambahan**, dan **pengendali (touch/touchpad/keyboard)** untuk laptop Windows melalui Wi-Fi lokal.

- Spesifikasi produk: [docs/PRD.md](./docs/PRD.md)
- Spesifikasi protokol final (v1): [docs/PROTOCOL.md](./docs/PROTOCOL.md)
- Test vector bersama (sintetis): [testdata/vectors.json](./testdata/vectors.json)

## Struktur Repository

```text
PhoneBridge/
  README.md
  docs/PRD.md
  docs/PROTOCOL.md
  scripts/vectors.py            # generator & verifier RFC 8439 + RFC 5869
  testdata/vectors.json
  windows/                      # aplikasi Windows (Rust)
  android/                      # aplikasi Android (Kotlin, Android Views)
```

## Status Implementasi (Tahap 0–6)

| Tahap | Cakupan | Status Kode |
| --- | --- | --- |
| 0 | Fondasi, format paket, HKDF-SHA256, ChaCha20-Poly1305, `testdata/vectors.json` | Selesai (vector terverifikasi) |
| 1 | Handshake, UDP 50505, `LoopbackCapture` (`#[cfg(windows)]`), `BridgeService`, `Speaker` (`AudioTrack` low latency) | Selesai (perlu build & uji di Windows + HP fisik) |
| 2 | `Mic` (`AudioRecord`) + `CableRender` (`VB-Cable`) | Selesai (perlu uji VB-Cable di Windows) |
| 3 | `JitterBuffer` adaptif (20–80 ms), `DriftCorrector`, keepalive `PING/PONG`, reconnect backoff `1/2/4/5s` | Selesai |
| 4 | QR pairing (`phonebridge://pair?...`), `config.toml`, `ui/tray.rs`, `ScanActivity.kt` (ZXing) | Selesai |
| 5 | Fragmentasi & reassembly H.264 (maks 1156 B/fragmen), `ScreenCapture`/`H264Encoder` hook, `VideoDecoder` (`MediaCodec`) | Kerangka & logika selesai (hook DXGI/MF butuh runtime Windows) |
| 6 | `map_touch`, `InputState` (dedup + release all), `SendInput` (`#[cfg(windows)]`), `InputSender`, `DisplayActivity`, `TouchpadActivity` | Selesai |

## Cara Build & Test

### 1. Verifikasi test vector protokol & kripto (lintas platform)

```bash
python3 scripts/vectors.py --verify
```

### 2. Windows (Rust)

```bash
cd windows
cargo test
cargo build --release
```

CLI yang tersedia:

```bash
phonebridge devices   # daftar perangkat output audio WASAPI
phonebridge pair      # tampilkan URI pairing dan QR di terminal
phonebridge run       # jalankan server UDP 50505
```

> **Firewall Windows:** buka UDP `50505` untuk jaringan **Private** saat pertama kali menjalankan server.

### 3. Android (Kotlin / Gradle)

Buka folder `android/` di Android Studio (SDK 36, JDK 17+) atau jalankan dengan Gradle wrapper setelah tersedia di lingkungan Android Anda:

```bash
cd android
gradle testDebugUnitTest
gradle assembleDebug
```

## Catatan Pengujian Perangkat Fisik

Pengujian runtime berikut memerlukan perangkat Windows dan HP Android fisik (Wi-Fi 5 GHz direkomendasikan):
1. Tahap 1: Putar musik 10 menit dari Windows ke HP tanpa putus mengganggu.
2. Tahap 2: Rekam suara mic HP lewat `CABLE Output` bersamaan dengan speaker.
3. Tahap 3: Uji jalan 1 jam dan matikan Wi-Fi 10 detik untuk memverifikasi reconnect otomatis.
4. Tahap 4: Pindai QR dari HP tanpa mengetik IP/kunci manual.
5. Tahap 5: Pasang Virtual Display Driver, pilih monitornya, uji 720p 30 fps 15 menit.
6. Tahap 6: Uji ketepatan klik dan pastikan tidak ada tombol tersangkut saat koneksi putus.
