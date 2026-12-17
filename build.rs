use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    #[cfg(windows)]
    {
        // Set icon
        let mut res = winres::WindowsResource::new();
        res.set_icon(r"C:\newappraporsmp2025\ico\logo128.ico");
        res.compile().unwrap();

        // Compress cloudflared.exe with zstd
        let cloudflared_path = PathBuf::from("cloudflared.exe");
        if cloudflared_path.is_file() {
            let data = fs::read(&cloudflared_path).expect("Gagal baca cloudflared.exe");
            let compressed = zstd::encode_all(&data[..], 19).expect("Gagal kompres zstd");
            let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
            let compressed_path = out_dir.join("cloudflared.zst");
            let mut f = fs::File::create(&compressed_path).expect("Gagal buat file kompres");
            f.write_all(&compressed).expect("Gagal tulis file kompres");
            println!("cargo:rustc-env=CLOUDFLARED_ZST_PATH={}", compressed_path.display());
            println!("cargo:rerun-if-changed={}", cloudflared_path.display());
            eprintln!("cloudflared.exe compressed: {} -> {} bytes ({:.1}%)", 
                data.len(), compressed.len(), 
                compressed.len() as f64 / data.len() as f64 * 100.0);
        } else {
            eprintln!("WARNING: cloudflared.exe not found at {}", cloudflared_path.display());
        }
    }
}