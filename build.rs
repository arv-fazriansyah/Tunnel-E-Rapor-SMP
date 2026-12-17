use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    #[cfg(windows)]
    {
        // Set icon
        let mut res = winres::WindowsResource::new();
        res.set_icon(r"assets\logo128.ico");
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

        // Auto version from git tag
        let version = get_git_version().unwrap_or_else(|| "unknown".to_string());
        println!("cargo:rustc-env=APP_VERSION={}", version);
    }
}

fn get_git_version() -> Option<String> {
    let output = Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output()
        .ok()?;
    if output.status.success() {
        let version = String::from_utf8(output.stdout).ok()?.trim().to_string();
        if !version.is_empty() {
            return Some(version);
        }
    }
    None
}