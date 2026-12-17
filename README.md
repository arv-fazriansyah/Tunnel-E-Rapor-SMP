# Tunnel E-Rapor SMP

CLI Windows untuk mengelola **Cloudflare Tunnel** pada aplikasi e-Rapor SMP.  
Menggunakan autentikasi berbasis **LICENSE** (fetch token dari API), bundled `cloudflared.exe`, auto-elevate UAC, dan menu terminal berwarna.

---

## Fitur

| Fitur | Deskripsi |
|-------|-----------|
| **License-based auth** | Input LICENSE → fetch token/URL dari `https://api.ssh-net.eu.org/data` |
| **Bundled cloudflared** | `cloudflared.exe` (~60 MB) dikompres zstd & di-embed di binary (~19.5 MB) |
| **Auto-admin elevation** | Detek non-admin → relaunch via UAC otomatis |
| **Service management** | Install/start/stop/uninstall Windows service `cloudflared` |
| **Menu CLI berwarna** | Box-drawing, ANSI color, clear-screen (`cls`) tiap render |
| **.env toggle otomatis** | `app.baseURL` di `C:\newappraporsmp2025\wwwroot\.env` diganti tunnel URL ↔ default |
| **Internet check on-demand** | Cek koneksi hanya saat butuh (input LICENSE, Start Tunnel) |
| **No scrollbar** | Buffer size = window size → terminal tidak bisa di-scroll |
| **Version dari git tag** | `git describe --tags --always --dirty` → `APP_VERSION` |

---

## Persyaratan

- **Windows 10/11 64-bit**
- **Hak Administrator** (wajib untuk service install/start)
- **Koneksi internet** (validasi LICENSE + Cloudflare Tunnel)
- Folder target `.env` harus ada: `C:\newappraporsmp2025\wwwroot\.env`

---

## Install & Jalankan (User)

1. Download **`Tunnel-E-Rapor-SMP.exe`** dari [Releases](https://github.com/arv-fazriansyah/Tunnel-E-Rapor-SMP/releases)
2. Klik kanan → **Run as Administrator**
3. Masukkan **LICENSE** saat pertama kali
4. Pilih menu:
   - `[1] Start Tunnel` — install & start service, set `.env` ke tunnel URL
   - `[2] Stop Tunnel` — stop & uninstall service, reset `.env` ke default
   - `[3] Keluar`

---

## Build dari Source (Developer)

### Prasyarat

```powershell
# Install Rust (stable)
winget install Rustlang.Rust

# Clone repo
git clone https://github.com/arv-fazriansyah/Tunnel-E-Rapor-SMP.git
cd Tunnel-E-Rapor-SMP
```

### Siapkan `cloudflared.exe`

```powershell
# Download cloudflared resmi (harus ada di root repo sebelum build)
irm https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe -OutFile cloudflared.exe
```

### Build Release

```powershell
# Build optimasi (output di target2/release/)
cargo build --release --target-dir target2

# Jalankan binary hasil build
target2\release\tunnel-erapor-simple.exe
```

**Output:** `target2/release/tunnel-erapor-simple.exe` (~19.5 MB)

---

## CI/CD (GitHub Actions)

Workflow: `.github/workflows/build.yml`

### Trigger
- Push tag `v*` (contoh: `v1.0.9`) → build + create GitHub Release
- Push ke `main` (non-tag) → build + upload artifact (retensi 7 hari)

### Alur CI
1. Checkout code
2. Install Rust stable
3. **Download `cloudflared.exe` via GitHub API + `curl.exe`** (handle redirect)
4. Validasi size > 10 MB
5. `cargo build --release --target-dir target2`
6. Rename binary → `Tunnel-E-Rapor-SMP.exe`
7. Upload ke Release / Artifact

### Buat Release Baru

```powershell
# 1. Commit semua perubahan
git add -A
git commit -m "feat: deskripsi perubahan"

# 2. Push ke main
git push origin main

# 3. Buat tag versi (semver)
git tag v1.0.10
git push origin v1.0.10
```

GitHub Actions akan build otomatis dan membuat Release dengan asset `Tunnel-E-Rapor-SMP.exe`.

---

## Struktur Proyek

```
tunnel-erapor-simple/
├── .github/workflows/build.yml   # CI/CD pipeline
├── assets/logo128.ico            # Icon aplikasi (embed via winres)
├── build.rs                      # Kompres cloudflared (zstd), set APP_VERSION
├── Cargo.toml                    # Dependencies & metadata
├── src/main.rs                   # Semua logika CLI
├── cloudflared.exe               # (generated) download sebelum build lokal
├── target2/release/              # (generated) binary hasil build
└── README.md                     # File ini
```

---

## Konfigurasi Penting

| Konstanta | Nilai Default | Lokasi |
|-----------|---------------|--------|
| `API_BASE` | `https://api.ssh-net.eu.org/data` | `src/main.rs:14` |
| `ERAPOR_ENV` | `C:\newappraporsmp2025\wwwroot\.env` | `src/main.rs:15` |
| `DEFAULT_BASE_URL` | `http://localhost:8080/` | `src/main.rs:16` |
| Service name | `cloudflared` | hardcoded di service calls |
| Temp dir | `%TEMP%\tunnel-erapor-smp\` | `temp_dir()` fn |

---

## Troubleshooting

| Gejala | Penyebab | Solusi |
|--------|----------|--------|
| `Access denied` / UAC tidak muncul | Bukan run as Admin | Klik kanan → Run as Administrator |
| `cloudflared.exe not found` | File hilang / AV block | Whitelist `%TEMP%\tunnel-erapor-smp\` di AV |
| `Gagal ambil data: ...` | Offline / API error | Cek internet, firewall, API status |
| `Service install failed` | cloudflared version mismatch | Pastikan `cloudflared.exe` versi terbaru |
| Force-close tanpa error | Panic di Rust / Windows API | Jalankan dari CMD untuk lihat output |
| Scrollbar muncul | Buffer > window | Sudah difix: `SetConsoleScreenBufferSize` |

---

## Debug Log

Jika butuh debug, tambah `RUST_BACKTRACE=1`:

```powershell
$env:RUST_BACKTRACE=1
.\target2\release\tunnel-erapor-simple.exe
```

Atau tambah panic hook di `main()` (sudah tidak ada di versi release).

---

## Lisensi

Proyek internal untuk e-Rapor SMP.  
Tidak untuk distribusi publik tanpa izin.

---

## Kontak

- Repository: https://github.com/arv-fazriansyah/Tunnel-E-Rapor-SMP
- API License: https://api.ssh-net.eu.org/data
- Cloudflare Tunnel: https://developers.cloudflare.com/cloudflare-one/connections/connect-apps/