# PRD: PhoneBridge Audio

Rifqi · 28 Desember 2026 · Draf 1

## Ringkasan

Tool gratis yang menjadikan HP Android sebagai speaker, mikrofon, monitor tambahan, dan pengendali untuk laptop Windows lewat Wi-Fi lokal. Prioritas: hemat RAM, lalu delay rendah, lalu fitur. Nama PhoneBridge masih sementara.

## Tujuan dan batasan

**Tujuan**

- Audio dua arah berjalan bersamaan.
- Ringan di perangkat berspek rendah.
- Gratis, tanpa akun, tanpa server internet.

**Di luar cakupan v1**

- Bluetooth, USB, dan akses lewat internet.
- Driver audio Windows buatan sendiri.
- Peredam gema, noise suppression, equalizer.
- iOS dan Linux.

## Keputusan teknis

| Bagian | Pilihan | Alasan |
| --- | --- | --- |
| Aplikasi Windows | Rust + crate `wasapi` | Tanpa garbage collector, memori dan jeda mudah dikendalikan |
| Aplikasi Android | Kotlin, Android Views, `AudioRecord` dan `AudioTrack` | Tanpa runtime tambahan |
| Transport | UDP unicast | Paket telat dibuang, tidak menahan antrean |
| Format | PCM 16-bit, 48 kHz | Tanpa encode dan decode |
| Mic virtual | VB-Cable | Menghindari pembuatan driver |

Go juga bisa dipakai, tetapi runtime dan garbage collector-nya menambah pemakaian memori. Untuk prioritas hemat RAM, Rust lebih cocok.

## Arsitektur

- **Speaker:** suara Windows → WASAPI loopback → UDP → `AudioTrack` di HP.
- **Mikrofon:** `AudioRecord` di HP → UDP → aplikasi Windows → CABLE Input → aplikasi lain memilih CABLE Output sebagai mic.

## Protokol

Port UDP 50505 untuk audio dan kontrol.

| Field header | Ukuran | Isi |
| --- | --- | --- |
| magic | 2 byte | `PB` |
| version | 1 byte | `1` |
| type | 1 byte | lihat tabel tipe paket |
| stream | 1 byte | 0 kontrol, 1 speaker, 2 mic, 3 video, 4 input |
| flags | 1 byte | bit 0 = keyframe |
| reserved | 2 byte | `0` |
| session | 4 byte | ID sesi |
| counter | 8 byte | naik per paket, per arah |

- Speaker: stereo, 5 ms per paket (960 byte audio).
- Mic: mono, 10 ms per paket (960 byte audio).
- Kedua ukuran muat dalam satu paket Wi-Fi tanpa fragmentasi.

## Kebutuhan fungsional

1. Laptop menampilkan QR berisi alamat IP dan kunci acak 256-bit; HP memindainya untuk tersambung.
2. Speaker dan mic bisa dinyalakan atau dimatikan terpisah.
3. Jitter buffer mulai 20 ms, naik otomatis sampai 80 ms saat paket hilang.
4. Paket hilang diisi hening.
5. Selisih clock HP dan laptop dikoreksi dengan membuang atau menyisipkan sampel.
6. Tersambung ulang otomatis setelah Wi-Fi putus sebentar.
7. Audio tetap jalan saat layar HP mati.

## Kebutuhan Android 16

- Izin: `RECORD_AUDIO`, `INTERNET`, `POST_NOTIFICATIONS`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MICROPHONE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`.
- Foreground service dimulai saat aplikasi sedang terbuka, agar mic diizinkan.
- `targetSdk` 36, `minSdk` 28. Jika naik ke 37, tambahkan izin `ACCESS_LOCAL_NETWORK`.
- `AudioTrack` memakai mode low latency.

## Monitor tambahan dan kontrol dari HP

**Monitor tambahan**

- Monitor virtual memakai [Virtual Display Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver), jadi tidak perlu menulis driver sendiri.
- Laptop menangkap layar virtual, meng-encode H.264 dengan encoder hardware (Media Foundation), lalu mengirimnya lewat UDP.
- HP men-decode dengan `MediaCodec` ke `SurfaceView`.
- Bawaan 720p 30 fps, sekitar 5 Mbps. Resolusi bisa dinaikkan jika perangkat kuat.

**Kontrol dari HP**

- Mode sentuh: ketukan di layar HP menjadi klik pada posisi yang sama di monitor virtual.
- Mode touchpad: menggerakkan kursor, klik kanan, dan scroll di seluruh layar laptop.
- Keyboard HP mengirim teks dan tombol pintas.
- Laptop menjalankan input dengan `SendInput`.

**Target tambahan** (harus diukur): delay gambar di bawah 120 ms, RAM di bawah 100 MB di tiap perangkat saat video aktif. Target RAM di tabel performa berlaku untuk mode audio saja.

**Risiko tambahan**

- Laptop lama mungkin tidak punya encoder H.264 hardware, sehingga CPU terbebani.
- `SendInput` dari aplikasi biasa tidak bisa mengendalikan jendela yang berjalan sebagai administrator.
- Video bisa mengganggu audio di Wi-Fi lemah, jadi paket audio diprioritaskan.

## Target performa

Angka berikut adalah target yang harus diukur, bukan jaminan.

| Metrik | Target |
| --- | --- |
| RAM aplikasi Windows | di bawah 15 MB |
| RAM aplikasi Android | di bawah 40 MB |
| Delay satu arah, Wi-Fi 5 GHz | di bawah 80 ms |
| CPU laptop | di bawah 5% |
| Berjalan tanpa putus | 1 jam |

## Keamanan

- Semua paket dienkripsi dan diautentikasi (ChaCha20-Poly1305) dengan kunci dari QR, karena kontrol jarak jauh tanpa ini memungkinkan orang lain di Wi-Fi mengendalikan laptop.
- Paket dengan ID sesi salah atau yang diulang ditolak.
- Mic dan kontrol hanya aktif setelah pengguna menekan Mulai, dengan notifikasi yang selalu terlihat.

## Tahapan

1. **Speaker:** loopback Windows ke HP, IP diisi manual.
2. **Mikrofon:** HP ke VB-Cable.
3. **Stabilitas:** jitter buffer adaptif, koreksi clock, sambung ulang.
4. **Pairing dan enkripsi:** QR, ikon tray Windows, simpan pengaturan.
5. **Monitor tambahan:** driver virtual, capture, encode, decode.
6. **Kontrol:** mode sentuh, touchpad, dan keyboard.

Tahap 1 dianggap selesai jika musik terdengar di HP selama 10 menit tanpa putus yang mengganggu.

## Risiko

| Risiko | Penanganan |
| --- | --- |
| Speaker laptop ikut berbunyi saat loopback | Uji mute atau volume nol; jika loopback ikut hening, arahkan output ke perangkat virtual kedua |
| Wi-Fi tidak stabil | Jitter buffer adaptif, sarankan hotspot 5 GHz |
| Gema dari speaker HP masuk ke mic | Pakai earphone kabel |
| Vendor HP mematikan service | Minta pengecualian optimasi baterai |

## Instruksi untuk agent AI

- Kerjakan satu tahap per giliran. Jangan mulai tahap berikutnya sebelum kriteria selesai terpenuhi.
- Cek dokumentasi terbaru sebelum memakai crate atau API, lalu kunci versinya di lockfile.
- Jangan menambah dependensi atau fitur di luar dokumen ini tanpa persetujuan.
- Setiap tahap harus bisa di-build, punya unit test untuk logika murni, dan memperbarui README.
- Jangan pernah menulis kunci ke log atau repository.
- Jika perlu pengujian di perangkat fisik, berikan langkah ujinya dan tunggu hasilnya.

## Struktur kode

```text
phonebridge/
  README.md
  docs/PRD.md
  docs/PROTOCOL.md
  testdata/vectors.json        # contoh paket terenkripsi untuk kedua sisi
  windows/
    Cargo.toml
    src/
      main.rs                  # CLI, start/stop
      config.rs                # baca/tulis config.toml
      session.rs               # handshake, state, reconnect
      net/{socket,packet}.rs
      crypto.rs                # HKDF, ChaCha20-Poly1305, anti-replay
      audio/{loopback,render,jitter,drift}.rs
      video/{capture,encoder,fragment}.rs
      input/{inject,mapping}.rs
      pairing/qr.rs
      ui/tray.rs
  android/app/src/main/kotlin/net/aikeigroup/phonebridge/
    MainActivity.kt
    ScanActivity.kt
    DisplayActivity.kt          # monitor + sentuh
    TouchpadActivity.kt
    BridgeService.kt            # foreground service
    Session.kt
    net/{Transport,Packet}.kt
    crypto/Crypto.kt
    audio/{Speaker,Mic,JitterBuffer}.kt
    video/VideoDecoder.kt
    input/InputSender.kt
    Settings.kt
```

**Dependensi Windows:** `wasapi`, `windows`, `chacha20poly1305`, `hkdf`, `sha2`, `rand`, `qrcode`, `serde`, `toml`, `anyhow`. Memakai thread biasa dan channel berbatas, tanpa async runtime.

**Dependensi Android:** API bawaan untuk audio, video, dan kripto. Hanya pemindai QR yang memakai library (ZXing).

## Detail protokol

HP adalah klien, laptop mendengarkan di UDP 50505. Semua angka big-endian.

**Enkripsi**

- Kunci pairing 32 byte acak dibuat laptop.
- `HELLO` dan `HELLO_ACK` memakai kunci hasil HKDF-SHA256 dari kunci pairing. Nonce AEAD 12 byte acak dikirim tepat setelah header.
- Keduanya membawa nonce acak 16 byte dari pengirim. Kunci sesi = HKDF(kunci pairing, nonce HP + nonce laptop), terpisah untuk tiap arah.
- Paket lain memakai nonce = 4 byte nol + counter. Header menjadi data tambahan (AAD), tag 16 byte di akhir.
- Penerima menolak counter lama dengan jendela 64 paket.
- Sesi baru aktif setelah laptop menerima paket valid pertama dengan kunci sesi, sehingga `HELLO` yang diulang tidak berpengaruh.

| Tipe | Kode | Payload |
| --- | --- | --- |
| HELLO | 1 | nonce HP, nama perangkat |
| HELLO\_ACK | 2 | nonce laptop, ID sesi |
| AUDIO | 3 | seq u32, posisi sampel u32, PCM s16le |
| VIDEO | 4 | frame u32, indeks u16, jumlah u16, potongan H.264 |
| INPUT | 5 | event u32, jenis u8, data |
| ACK | 6 | event u32 |
| CONTROL | 7 | perintah u8, argumen |
| PING / PONG | 8 / 9 | waktu pengirim u64 |
| STOP | 10 | alasan u8 |

- Ukuran datagram maksimal 1200 byte.
- Video: jika satu potongan hilang, buang frame itu dan minta keyframe.
- Input tombol, klik, dan teks dikirim ulang tiap 30 ms sampai ada ACK, maksimal 5 kali, dan dijalankan sekali saja. Gerakan kursor tidak dikirim ulang.
- `PING` tiap 1 detik. Tanpa balasan 5 detik, sambung ulang dengan jeda 1, 2, 4, lalu maksimal 5 detik.

**State sesi:** `Idle` → `Connecting` → `Connected` → `Reconnecting` → `Connected` atau `Idle`. Saat keluar dari `Connected`, lepaskan semua tombol yang sedang tertekan.

## Fungsi utama

| Fungsi | Tugas |
| --- | --- |
| `Packet::encode / decode` | Serialisasi header dan payload, tolak paket cacat |
| `Crypto::seal / open` | Enkripsi, dekripsi, cek replay |
| `LoopbackCapture::start` | Ambil suara sistem 48 kHz stereo, potong per 5 ms |
| `CableRender::write` | Tulis suara mic ke CABLE Input |
| `JitterBuffer::push / pop` | Urutkan paket, isi hening, atur target 20–80 ms |
| `DriftCorrector::adjust` | Sisipkan atau buang satu sampel bila buffer bergeser |
| `ScreenCapture::next_frame` | Ambil frame monitor virtual saja |
| `H264Encoder::encode` | Mode low latency, tanpa B-frame, keyframe tiap 2 detik atau saat diminta |
| `map_touch(x, y)` | Ubah koordinat 0–1 di HP menjadi posisi di monitor virtual |
| `inject(event)` | Jalankan `SendInput` |

Pada Windows, aktifkan DPI awareness per-monitor agar posisi sentuhan tepat.

## Desain antarmuka

**Android** (tema gelap, Android Views, tanpa animasi)

```text
+--------------------------+
| PhoneBridge    Terputus  |
| [ Pindai QR ]            |
|                          |
| Speaker        [ on/off ]|
| Mikrofon       [ on/off ]|
| [ Monitor tambahan ]     |
| [ Touchpad & keyboard ]  |
|                          |
| Delay 42 ms | Loss 0.3%  |
| [ MULAI / BERHENTI ]     |
+--------------------------+
```

- Layar monitor: penuh, landscape, layar tetap menyala, tombol keluar kecil di sudut.
- Sentuh: ketuk = klik kiri, tahan = klik kanan, geser dua jari = scroll.
- Touchpad: area gerak besar, tombol kiri dan kanan, tombol keyboard, Esc, Tab, Ctrl, Alt, Win.
- Notifikasi service menampilkan status dan tombol Berhenti.

**Windows**

- Tahap awal: CLI `phonebridge run`, `phonebridge devices`, `phonebridge pair`.
- Tahap 4: ikon tray dengan status, tampilkan QR, pilih perangkat audio, berhenti, keluar.
- Config di `%APPDATA%\PhoneBridge\config.toml`; kunci pairing dilindungi DPAPI.

## Rincian tahapan

**Tahap 0: Fondasi**

- Buat struktur repository, format paket, kripto, dan test vector bersama.
- Selesai jika: Rust dan Kotlin bisa saling membuka paket dari `vectors.json`.

**Tahap 1: Speaker**

- Handshake, loopback, pengiriman, pemutaran di HP, foreground service. IP dan kunci (hex) diisi manual.
- Tambahkan aturan firewall Windows untuk UDP 50505 pada jaringan privat.
- Selesai jika: musik terdengar 10 menit tanpa putus yang mengganggu.

**Tahap 2: Mikrofon**

- `AudioRecord` di HP, pengiriman, `CableRender` di laptop.
- Selesai jika: suara terekam di aplikasi perekam Windows lewat CABLE Output, bersamaan dengan speaker.

**Tahap 3: Stabilitas**

- Jitter buffer adaptif, koreksi drift, reconnect, statistik delay dan loss.
- Selesai jika: jalan 1 jam, dan pulih sendiri setelah Wi-Fi mati 10 detik.

**Tahap 4: Pairing dan kenyamanan**

- QR berformat `phonebridge://pair?ip=..&port=50505&key=..`, tray, penyimpanan pengaturan.
- Selesai jika: pengguna baru bisa tersambung tanpa mengetik apa pun.

**Tahap 5: Monitor tambahan**

- Pasang Virtual Display Driver secara manual, lalu pilih monitornya di aplikasi.
- Capture, encode, fragmentasi, decode ke `SurfaceView`.
- Selesai jika: jendela bisa digeser ke HP dan tampil 720p 30 fps selama 15 menit.

**Tahap 6: Kontrol**

- Mode sentuh, touchpad, keyboard.
- Selesai jika: klik meleset tidak lebih dari beberapa piksel dan tidak ada tombol tersangkut setelah koneksi putus.

## Pengujian

- **Unit:** parsing paket, paket rusak, replay, jitter buffer dengan paket acak dan hilang, pemetaan koordinat.
- **Integrasi:** klien palsu di laptop yang meniru HP, termasuk simulasi loss 5%.
- **Delay:** putar bunyi klik, rekam laptop dan HP dengan satu perekam ketiga, lalu ukur selisihnya.
- **RAM dan CPU:** Task Manager dan Android Studio Profiler, dicatat di setiap tahap.
