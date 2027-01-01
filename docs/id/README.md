**EonMakers AI Agent**

[English](../../README.md) · [简体中文](../zh-Hans/README.md) · [繁體中文](../zh-Hant/README.md) · [Español](../es/README.md) · [Português (Brasil)](../pt-BR/README.md) · **Bahasa Indonesia** · [हिन्दी](../hi/README.md)

# Misi kami

**Pendidikan perlu bentuk baru untuk era AI, dan bentuk itu belum muncul.**

Kita sedang mewujudkannya bersama.

**Bisakah kamu mendaratkan wahana di Mars sebelum bahan bakarnya habis?** Ubah pertanyaan itu menjadi gim yang bisa dimainkan. Dengan EonMakers dan aplikasi AI di komputer, kamu juga bisa membuat lab interaktif, film pendek, atau ilustrasi. Mulai dengan satu kalimat, tanpa perlu belajar pemrograman dulu.

**[Buat proyek pertama](#1-pilih-aplikasi-ai)** · [Saya sudah punya aplikasi AI](#2-hubungkan-eonmakers)

## Kredit harian gratis

**Apa yang bisa kamu buat dengan 300 kredit?** Sekitar **68 detik video 720p** atau **14,3 menit narasi**. Pilih media yang paling cocok untuk menyampaikan idemu.

| Hasil | 300 kredit |
|---|---:|
| Video · H3 · 720p | **≈ 68 detik** |
| Gambar · FLUX.2 \[klein\] 4B · 768 × 512 | **≈ 270 gambar** |
| Suara · Qwen3 TTS | **≈ 14,3 menit** |
| Musik · MiniMax Music 3 | **≈ 12 menit** |
| Efek suara · MOSS | **≈ 7,4 menit** |

*Perkiraan dari pengujian GPU L4 dengan seluruh 300 kredit digunakan untuk satu model. Durasi sebenarnya bisa berbeda.*

Untuk membuat gambar, agen lokal mencoba **Codex CLI** terlebih dahulu, lalu **agy CLI**. Jika keduanya tidak bisa memenuhi permintaan, agen menggunakan **FLUX.2**. Perkiraan ini berlaku untuk gambar 768 × 512 yang dibuat berurutan dari teks dengan FLUX.2. Gambar yang lebih besar dan penyuntingan dengan gambar referensi bisa memakai lebih banyak kredit.

**Siapa yang bisa mendapatkannya?** Kredit harian gratis hanya untuk mereka yang memberi kontribusi berharga bagi EonMakers. Syarat penerima dan jumlah kredit dapat berubah sesuai [Ketentuan kami](https://eonmakers.org/terms-id/).

Masuk ke akunmu dan kunjungi [EonMakers.com](https://eonmakers.com/) untuk mendapat **hingga 300 kredit per hari**. Membuka aplikasi AI saja tidak dihitung sebagai kunjungan.

<details>
<summary>Cara kerja batas harian dan biaya</summary>

- Saat kunjungan pertama setiap hari, saldo dapat bertambah hingga mencapai **1.000 kredit**, termasuk kredit yang dicadangkan untuk proses yang berjalan. Jika saldomu 850, kamu mendapat 150. Jika sudah 1.000 atau lebih, kamu tidak mendapat tambahan hari itu meskipun kemudian memakai sebagian kredit.
- Hari baru dimulai pukul 00.00 UTC. Kredit yang sudah diterima tidak kedaluwarsa. Jatah hari yang terlewat tidak diakumulasikan.
- Merencanakan proyek, membuat lab, atau membuat gim di komputer tidak memakai kredit EonMakers. Aplikasi AI mungkin mengenakan biaya sendiri.
- Pembuatan gambar, suara, musik, efek suara, dan video di cloud memerlukan 1 kredit per 6 detik pemrosesan, termasuk untuk pratinjau. Proses yang gagal atau dibatalkan tidak dikenai biaya. Video dari kredit gratis bebas tanda air EonMakers.
- Unduhan pertama sebuah aset memerlukan 1 kredit, atau 5 untuk karakter khusus. Mengunduh ulang versi yang sama gratis.

</details>

## 1. Pilih aplikasi AI

Pasang salah satu aplikasi ini di Mac, Windows, atau Linux, lalu masuk. Jika kamu sudah punya aplikasi AI yang bisa bekerja dengan berkas lokal, pakai saja aplikasi itu.

- [Codex](https://openai.com/codex/) · Gunakan akun ChatGPT.
- [Claude](https://claude.com/download) · Masuk lalu pilih **Code**.
- [Google Antigravity](https://antigravity.google/download) · Gunakan akun Google.

## 2. Hubungkan EonMakers

Mulai percakapan di folder baru yang kosong bernama EonMakers. Tempel pesan ini lalu tekan Enter.

```text
Tolong pasang EonMakers Local Agent dari repositori ini.
https://github.com/eonmakers/eonmakers-agent
Ikuti petunjuk pemasangan di sana. Gunakan versi stabil terbaru dan
tambahkan EonMakers ke aplikasi ini. Buka halaman masuk di peramban dan
tunjukkan kode untuk saya cocokkan. Tangani langkah teknisnya dan beri
tahu saya jika sudah siap.
```

Tinjau permintaan unduhan dan pemasangan. Masuk di peramban lalu cocokkan kode dengan yang muncul di aplikasi. Klik **Create key and connect** hanya jika kamu yang memulai permintaan dan kedua kode sama. Jangan pernah menempelkan kunci akses ke percakapan.

## 3. Mulai berkarya

Pilih satu pesan lalu tempel di aplikasi AI. Ganti topiknya dengan hal yang ingin kamu ajarkan.

**Gim**

```text
Gunakan EonMakers untuk membuat gim pendaratan di Mars. Beri saya bahan
bakar terbatas dan pengatur daya dorong. Setelah setiap percobaan,
tunjukkan perubahan kecepatan saat mendarat.
Pandu saya selangkah demi selangkah. Tunjukkan pratinjau dan minta izin
sebelum mengunggah berkas atau memakai kredit.
```

**Lab**

```text
Buat jam matahari dengan EonMakers. Biarkan saya menggeser Matahari di
langit dan menebak waktu dari bayangan sebelum melihat jawabannya.
Pandu saya selangkah demi selangkah. Tunjukkan pratinjau dan minta izin
sebelum mengunggah berkas atau memakai kredit.
```

**Film**

```text
Gunakan EonMakers untuk membuat film satu menit tentang panggilan telepon
pertama. Awali dengan suara yang terdengar lewat kabel. Tunjukkan
naskahnya dulu.
Pandu saya selangkah demi selangkah. Tunjukkan pratinjau dan minta izin
sebelum mengunggah berkas atau memakai kredit.
```

**Poster**

```text
Buat poster menara tertinggi sepanjang sejarah dengan EonMakers. Gambarkan
semuanya dalam skala yang sama dengan satu orang di sampingnya.
Pandu saya selangkah demi selangkah. Tunjukkan pratinjau dan minta izin
sebelum mengunggah berkas atau memakai kredit.
```

Coba pratinjaunya dan beri tahu aplikasi apa yang ingin kamu ubah. Untuk film, periksa rancangan awal sebelum menyetujui pembuatan video.

## 4. Bagikan karyamu

Simpan di komputer atau kirim ke EonMakers untuk ditinjau. Jika sudah siap, tempel pesan ini.

```text
Periksa proyek saya dan tunjukkan persis apa yang akan dikirim ke
EonMakers. Tunggu persetujuan saya sebelum mengirimnya untuk ditinjau.
```

Lihat hasil peninjauan di **Proyek** di [EonMakers.com](https://eonmakers.com/projects/).

## Perlu bantuan?

```text
Ada masalah. Jelaskan dengan bahasa sederhana apa yang terjadi dan bantu
saya memperbaikinya. Jika saya perlu melakukan sesuatu, tunjukkan bagian
yang harus diklik satu per satu.
```

[Tanya di Discord](https://discord.gg/myf9RRhfxN)

## Hal yang perlu diketahui

- Kamu bisa bekerja di komputer tanpa akun EonMakers. Layanan cloud memerlukan akun dan bisa memakai kredit.
- Karyamu tetap milikmu. Saat mengunggah ke media sosial, termasuk kanal yang dimonetisasi, sertakan tautan [eonmakers.org](https://eonmakers.org/) di unggahan atau deskripsi. Pengiriman karya mengikuti [ketentuan kreator](https://eonmakers.org/terms-id/). Penggunaan komersial lain memerlukan [izin tertulis terlebih dahulu](mailto:support@ntense.ai).
- Setiap aset yang diunduh tetap mengikuti lisensinya sendiri. Minta aplikasi memeriksa izin dan cara mencantumkan sumber.

[Panduan pengguna](../../MANUAL.md) · [Panduan pemasangan untuk asisten AI](../../AGENTS.md) · [Cara berkontribusi](https://github.com/eonmakers/eonmakers-agent/blob/dev/CONTRIBUTING.md) · [Lisensi](../../LICENSE)

Kode yang kamu sumbangkan tetap milikmu. Kamu memberi Ntense AI Pty Ltd lisensi non-eksklusif untuk menggunakan, mengubah, mendistribusikan, dan mengomersialkannya. Lisensi mencakup kode, dokumentasi, petunjuk agen, dan perintah AI. Lisensi mengizinkan penggunaan dan riset nonkomersial, evaluasi, serta berbagi seperti dijelaskan di atas.

## Apresiasi untuk pengembang model berbobot terbuka

Terima kasih kepada tim yang membagikan bobot model untuk alat kreasi EonMakers.

- **Video** · [MiniMax H3](https://huggingface.co/MiniMaxAI/MiniMax-H3) (MiniMax)
- **Suara** · [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS) (Alibaba Qwen)
- **Musik** · [MiniMax Music 3](https://huggingface.co/MiniMaxAI/MiniMax-Music3) (MiniMax)
- **Efek suara** · [MOSS-SoundEffect v2.0](https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0) (OpenMOSS)
- **Gambar** · [FLUX.2 \[klein\] 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4b-fp8) (Black Forest Labs)

---

*The Source Code of Civilization*<br>
Decode civilization. Create the future.

Copyright © 2026 Ntense AI Pty Ltd.
