// tunnel-erapor-simple
// Simple CLI untuk Cloudflare Tunnel e-Rapor SMP dengan LICENSE.
// Bundled cloudflared.exe (zstd compressed), auto-admin elevation, menu-based.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr;
use std::time::Duration;

const API_BASE: &str = "https://api.ssh-net.eu.org/data";
const ERAPOR_ENV: &str = r"C:\newappraporsmp2025\wwwroot\.env";
const DEFAULT_BASE_URL: &str = "http://localhost:8080/";
const APP_VERSION: &str = env!("APP_VERSION");

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const CYAN: &str = "\x1b[96m";
const _BLUE: &str = "\x1b[94m";
const GREEN: &str = "\x1b[92m";
const RED: &str = "\x1b[91m";
const YELLOW: &str = "\x1b[93m";
const GRAY: &str = "\x1b[90m";
const WHITE: &str = "\x1b[97m";

fn ensure_online() -> Result<(), String> {
    // Quick HTTP HEAD to a reliable endpoint
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    match agent.head("https://www.google.com").call() {
        Ok(resp) if resp.status() == 200 => Ok(()),
        Ok(_) => Err("Koneksi internet tidak stabil".into()),
        Err(_) => Err("Tidak ada koneksi internet".into()),
    }
}

fn set_console_title() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::SetConsoleTitleW;
        let title = format!("Tunnel E-Rapor SMP {}", APP_VERSION);
        let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        SetConsoleTitleW(wide.as_ptr());
    }
}

fn enlarge_font() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{
            GetConsoleScreenBufferInfo, GetCurrentConsoleFontEx, GetStdHandle,
            SetConsoleWindowInfo, SetCurrentConsoleFontEx, SetConsoleScreenBufferSize,
            CONSOLE_FONT_INFOEX, CONSOLE_SCREEN_BUFFER_INFO, SMALL_RECT,
            COORD, STD_OUTPUT_HANDLE,
        };
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if h.is_null() { return; }

        let mut csbi: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        let has_win = GetConsoleScreenBufferInfo(h, &mut csbi) != 0;
        let old_rect = csbi.srWindow;

        let mut info: CONSOLE_FONT_INFOEX = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<CONSOLE_FONT_INFOEX>() as u32;
        if GetCurrentConsoleFontEx(h, 0, &mut info) == 0 { return; }

        let old_h = if info.dwFontSize.Y > 0 { info.dwFontSize.Y } else { 16 };
        let old_x = if info.dwFontSize.X > 0 { info.dwFontSize.X } else { (old_h + 1) / 2 };
        let target_h: i16 = 20.max(old_h);
        let new_x = ((old_x as i32 * target_h as i32) / old_h as i32).max(1) as i16;

        // Paksa pakai font TrueType Consolas agar simbol/box drawing tidak jadi kotak
        info.dwFontSize.Y = target_h;
        info.dwFontSize.X = new_x;
        info.FontFamily = 0x36; // FF_MODERN | TMPF_TRUETYPE
        info.FontWeight = 400;
        info.FaceName = [0u16; 32];
        for (i, ch) in "Consolas".encode_utf16().enumerate() {
            info.FaceName[i] = ch;
        }

        if SetCurrentConsoleFontEx(h, 0, &info) == 0 { return; }

        let mut check: CONSOLE_FONT_INFOEX = std::mem::zeroed();
        check.cbSize = std::mem::size_of::<CONSOLE_FONT_INFOEX>() as u32;
        if GetCurrentConsoleFontEx(h, 0, &mut check) == 0 { return; }
        let actual_h = if check.dwFontSize.Y > 0 { check.dwFontSize.Y } else { target_h };
        let actual_x = if check.dwFontSize.X > 0 { check.dwFontSize.X } else { new_x };

        // Kecilkan jumlah kolom/baris agar ukuran fisik window (pixel) tetap sama
        if has_win && actual_h > 0 && actual_x > 0 {
            let old_cols = (old_rect.Right - old_rect.Left + 1).max(1) as i32;
            let old_rows = (old_rect.Bottom - old_rect.Top + 1).max(1) as i32;
            let px_w = old_cols * old_x as i32;
            let px_h = old_rows * old_h as i32;
            let new_cols = (px_w / actual_x as i32).max(1) as i16;
            let new_rows = (px_h / actual_h as i32).max(1) as i16;
            let new_rect = SMALL_RECT {
                Left: old_rect.Left,
                Top: old_rect.Top,
                Right: old_rect.Left + new_cols - 1,
                Bottom: old_rect.Top + new_rows - 1,
            };
            let _ = SetConsoleWindowInfo(h, 1, &new_rect);

            // Set buffer size = window size → disable scrollbar
            let buf_size = COORD {
                X: new_cols,
                Y: new_rows,
            };
            let _ = SetConsoleScreenBufferSize(h, buf_size);
        }
    }
}

fn enable_vt() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{
            GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            STD_OUTPUT_HANDLE,
        };
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if !h.is_null() {
            let mut mode: u32 = 0;
            if GetConsoleMode(h, &mut mode) != 0 {
                SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }
}

#[derive(serde::Deserialize, Debug)]
struct School {
    npsn: String,
    sekolah: String,
    token: String,
    url: String,
}

fn temp_dir() -> PathBuf {
    env::temp_dir().join("tunnel-erapor-smp")
}

fn license_file() -> PathBuf {
    temp_dir().join("license.txt")
}

fn token_file() -> PathBuf {
    temp_dir().join("token.txt")
}

fn read_license() -> Option<String> {
    fs::read_to_string(license_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn write_license(license: &str) {
    let dir = temp_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(license_file(), license.trim());
}

fn write_token(token: &str) {
    let dir = temp_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(token_file(), token.trim());
}

#[allow(dead_code)]
fn read_token() -> Option<String> {
    fs::read_to_string(token_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn get_cloudflared() -> Result<PathBuf, String> {
    let dir = temp_dir();
    let _ = fs::create_dir_all(&dir);
    let cf_path = dir.join("cloudflared.exe");

    if cf_path.is_file() {
        return Ok(cf_path);
    }

    // Embedded zstd-compressed cloudflared.exe (set by build.rs)
    const CLOUDFLARED_ZST: &[u8] = include_bytes!(env!("CLOUDFLARED_ZST_PATH"));

    let decompressed = zstd::decode_all(CLOUDFLARED_ZST)
        .map_err(|e| format!("Gagal dekompres cloudflared.exe: {e}"))?;

    fs::write(&cf_path, &decompressed)
        .map_err(|e| format!("Gagal tulis cloudflared.exe: {e}"))?;
    Ok(cf_path)
}

fn run_cmd(program: &PathBuf, args: &[&str]) -> Result<(bool, String), String> {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.args(args);
    let out = cmd.output().map_err(|e| format!("Gagal jalankan {}: {}", program.display(), e))?;
    let mut text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !err.is_empty() {
        if !text.is_empty() { text.push('\n'); }
        text.push_str(&err);
    }
    Ok((out.status.success(), text))
}

fn sanitize_token_output(text: &str, token: &str) -> String {
    if token.is_empty() { return text.to_string(); }
    text.replace(token, "***")
}

#[allow(dead_code)]
fn port_open() -> bool {
    use std::net::TcpStream;
    TcpStream::connect_timeout(&"127.0.0.1:8534".parse().unwrap(), Duration::from_millis(300)).is_ok()
}

#[allow(dead_code)]
fn parse_token_id(token: &str) -> Option<String> {
    use base64::{Engine as _, prelude::BASE64_STANDARD, prelude::BASE64_URL_SAFE_NO_PAD};
    let normalized = token.trim_end_matches('=');
    let decoded = BASE64_STANDARD.decode(normalized).or_else(|_| BASE64_URL_SAFE_NO_PAD.decode(normalized)).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    v.get("t").and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn apply_base_url(url: &str) -> Result<bool, String> {
    let path = PathBuf::from(ERAPOR_ENV);
    let old = fs::read_to_string(&path).map_err(|e| format!("Gagal baca .env: {e}"))?;
    let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let normalized = if url.ends_with('/') { url.to_string() } else { format!("{url}/") };
    let new_line = format!("app.baseURL = '{normalized}'{eol}");

    let mut out = Vec::new();
    let mut replaced = false;
    for line in old.split_inclusive('\n').map(String::from) {
        let trimmed = line.trim_start();
        let is_active = trimmed.starts_with("app.baseURL") && !trimmed.starts_with("#");
        if is_active && !replaced {
            out.push(new_line.clone());
            replaced = true;
        } else if !is_active {
            out.push(line);
        }
    }
    if !replaced {
        if let Some(pos) = out.iter().position(|l| l.trim_start().starts_with("#app.baseURL")) {
            out.insert(pos + 1, new_line);
        } else {
            out.push(new_line);
        }
    }
    let new_text = out.concat();
    if new_text == old { return Ok(false); }

    let backup = PathBuf::from(r"C:\newappraporsmp2025\tunnel-state\.env.bak");
    if !backup.exists() {
        if let Some(dir) = backup.parent() { let _ = fs::create_dir_all(dir); }
        let _ = fs::write(&backup, old.as_bytes());
    }
    let tmp = path.with_extension("env.tmp");
    fs::write(&tmp, new_text.as_bytes()).map_err(|e| format!("Gagal tulis .env: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Gagal ganti .env: {e}"))?;
    Ok(true)
}

fn reset_base_url() -> Result<bool, String> {
    let path = PathBuf::from(ERAPOR_ENV);
    let old = fs::read_to_string(&path).map_err(|e| format!("Gagal baca .env: {e}"))?;
    let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = Vec::new();
    let mut has_default = false;
    for line in old.split_inclusive('\n').map(String::from) {
        let trimmed = line.trim_start();
        let is_active = trimmed.starts_with("app.baseURL") && !trimmed.starts_with("#");
        let is_default = trimmed.starts_with("#app.baseURL");
        if is_active {
            continue;
        } else if is_default {
            has_default = true;
            out.push(line);
        } else {
            out.push(line);
        }
    }
    if !has_default {
        out.push(format!("#app.baseURL = '{DEFAULT_BASE_URL}'{eol}"));
    }
    let new_text = out.concat();
    if new_text == old { return Ok(false); }

    let tmp = path.with_extension("env.tmp");
    fs::write(&tmp, new_text.as_bytes()).map_err(|e| format!("Gagal tulis .env: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Gagal ganti .env: {e}"))?;
    Ok(true)
}

fn fetch_school(license: &str) -> Result<School, String> {
    let url = format!("{API_BASE}?license={}", urlencoding::encode(license.trim()));
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .timeout_connect(Some(Duration::from_secs(6)))
        .build()
        .new_agent();
    let mut res = agent.get(&url).call()
        .map_err(|e| format!("Tidak bisa hubungi server: {e}"))?;
    let status = res.status();
    let body = res.body_mut().read_to_string().map_err(|e| format!("Gagal baca respons: {e}"))?;
    if status != 200 {
        return Err(format!("Server HTTP {status}"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|_| "JSON tidak valid")?;
    let first = v.as_array().and_then(|a| a.first()).ok_or("Data kosong")?;
    Ok(School {
        npsn: first.get("NPSN").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        sekolah: first.get("SEKOLAH").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        token: first.get("TOKEN").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        url: first.get("URL").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    })
}

fn is_admin() -> bool {
    #[cfg(windows)]
    {
        unsafe {
            use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
            IsUserAnAdmin() != 0
        }
    }
    #[cfg(not(windows))]
    { false }
}

fn relaunch_as_admin() -> bool {
    #[cfg(windows)]
    {
        let Ok(exe) = env::current_exe() else { return false; };
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        let result = unsafe {
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            ShellExecuteW(ptr::null_mut(), verb.as_ptr(), file.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL)
        };
        (result as isize) > 32
    }
    #[cfg(not(windows))]
    { false }
}

fn query_service() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Services::{CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_STATUS};

        const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;

        unsafe fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
        unsafe fn close(h: SC_HANDLE) { unsafe { if !h.is_null() { CloseServiceHandle(h); } } }

        unsafe {
            let scm = OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CONNECT);
            if scm.is_null() { return format!("gagal (kode {})", GetLastError()); }
            let name = wide("cloudflared");
            let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
            if svc.is_null() {
                let err = GetLastError();
                close(scm);
                if err == ERROR_SERVICE_DOES_NOT_EXIST { return "belum terpasang".into(); }
                return format!("gagal buka (kode {err})");
            }
            let mut status: SERVICE_STATUS = std::mem::zeroed();
            let ok = QueryServiceStatus(svc, &mut status);
            let err = GetLastError();
            close(svc);
            close(scm);
            if ok == 0 { return format!("gagal query (kode {err})"); }
            match status.dwCurrentState {
                1 => "berhenti".into(),
                2 | 3 => "sedang berubah".into(),
                4 => "berjalan".into(),
                _ => format!("tidak diketahui ({})", status.dwCurrentState),
            }
        }
    }
    #[cfg(not(windows))]
    { "N/A".into() }
}

fn install_service(cloudflared: &PathBuf, token: &str) -> Result<(), String> {
    let svc_status = query_service();

    if svc_status == "berjalan" {
        return Ok(());
    }

    if svc_status != "belum terpasang" {
        match start_service_robust() {
            Ok(_) => {
                if wait_for_state("berjalan", 30) { return Ok(()); }
            }
            Err(_) => {
                force_uninstall()?;
            }
        }
    }

    let (ok, out) = run_cmd(cloudflared, &["service", "install", token])?;
    if !ok {
        if out.contains("already exists") || out.contains("1073") || out.contains("1056") {
            force_uninstall()?;
            let (ok2, out2) = run_cmd(cloudflared, &["service", "install", token])?;
            if !ok2 { return Err(format!("Gagal install service: {}", sanitize_token_output(&out2, token))); }
        } else {
            return Err(format!("Gagal install service: {}", sanitize_token_output(&out, token)));
        }
    }

    start_service_robust()?;

    if wait_for_state("berjalan", 40) {
        Ok(())
    } else {
        Err("Service tidak running setelah 20 detik (cek log cloudflared)".into())
    }
}

fn start_service_robust() -> Result<(), String> {
    #[cfg(windows)]
    {
        // Try sc.exe start first
        let (ok, out) = run_cmd(&PathBuf::from("sc.exe"), &["start", "cloudflared"])?;
        if ok || out.contains("1056") {
            return Ok(()); // 1056 = already running
        }
        // If failed, try net start
        let (ok2, out2) = run_cmd(&PathBuf::from("net.exe"), &["start", "cloudflared"])?;
        if ok2 || out2.contains("already started") || out2.contains("1056") {
            return Ok(());
        }
        // If still failed, check specific error codes
        let combined = format!("{out}\n{out2}");
        if combined.contains("1053") {
            return Err("Service start timeout (1053) - cloudflared butuh waktu lebih lama".into());
        }
        if combined.contains("5") || combined.contains("Access denied") {
            return Err("Access denied (5) - butuh hak Administrator".into());
        }
        Err(format!("Gagal start service: {combined}"))
    }
}

fn wait_for_state(target: &str, max_tries: u32) -> bool {
    for _ in 0..max_tries {
        std::thread::sleep(Duration::from_millis(500));
        let state = query_service();
        if state == target {
            return true;
        }
        // Early exit jika state error
        if state.contains("gagal") || state.contains("error") {
            println!("{RED}  Status error: {state}{RESET}");
            return false;
        }
    }
    false
}

fn force_uninstall() -> Result<(), String> {
    // Stop first via sc
    let _ = run_cmd(&PathBuf::from("sc.exe"), &["stop", "cloudflared"]);
    std::thread::sleep(Duration::from_millis(500));
    
    // Uninstall via cloudflared
    if let Ok(cf) = get_cloudflared() {
        let _ = run_cmd(&cf, &["service", "uninstall"]);
    }
    
    // Fallback: delete via sc
    let _ = run_cmd(&PathBuf::from("sc.exe"), &["delete", "cloudflared"]);
    
    // Fallback: Windows API DeleteService
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Services::{CloseServiceHandle, DeleteService, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT};
        const DELETE_ACCESS: u32 = 0x00010000;
        unsafe fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
        unsafe fn close(h: windows_sys::Win32::System::Services::SC_HANDLE) { unsafe { if !h.is_null() { CloseServiceHandle(h); } } }
        unsafe {
            let scm = OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CONNECT);
            if !scm.is_null() {
                let name = wide("cloudflared");
                let svc = OpenServiceW(scm, name.as_ptr(), DELETE_ACCESS);
                if !svc.is_null() {
                    DeleteService(svc);
                    close(svc);
                }
                close(scm);
            }
        }
    }
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

fn stop_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Services::{CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, SERVICE_CONTROL_STOP, SERVICE_STATUS, SC_MANAGER_CONNECT, SERVICE_STOP};
        unsafe fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
        unsafe fn close(h: windows_sys::Win32::System::Services::SC_HANDLE) { unsafe { if !h.is_null() { CloseServiceHandle(h); } } }
        unsafe {
            let scm = OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CONNECT);
            if scm.is_null() { return Err(format!("scm gagal ({})", GetLastError())); }
            let name = wide("cloudflared");
            let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_STOP);
            if svc.is_null() {
                let err = GetLastError();
                close(scm);
                if err == 1060 { return Ok(()); } // Not exist = already stopped
                return Err(format!("buka svc gagal ({err})"));
            }
            let mut status: SERVICE_STATUS = std::mem::zeroed();
            let ok = ControlService(svc, SERVICE_CONTROL_STOP, &mut status);
            let err = GetLastError();
            close(svc);
            close(scm);
            if ok == 0 && err != 1062 { return Err(format!("stop gagal ({err})")); }
        }
    }
    // Also try sc stop as backup
    let _ = run_cmd(&PathBuf::from("sc.exe"), &["stop", "cloudflared"]);
    
    if wait_for_state("berhenti", 30) { Ok(()) }
    else { Err("Service belum berhenti setelah 15 detik".into()) }
}

fn uninstall_service(_cloudflared: &PathBuf) -> Result<(), String> {
    force_uninstall()
}

fn clear_screen() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd").args(["/c", "cls"]).status();
    }
    #[cfg(not(windows))]
    {
        print!("\x1B[2J\x1B[1;1H");
    }
}

const BOX_INNER: usize = 56;
const BOX_CONTENT: usize = 54;

fn box_top(title: &str) -> String {
    let prefix = if title.is_empty() { String::new() } else { format!("─ {title} ") };
    let rem = BOX_INNER.saturating_sub(prefix.chars().count());
    format!("  {CYAN}╭{prefix}{}╮{RESET}", "─".repeat(rem))
}

fn box_bottom() -> String {
    format!("  {CYAN}╰{}╯{RESET}", "─".repeat(BOX_INNER))
}

fn box_divider() -> String {
    format!("  {CYAN}├{}┤{RESET}", "─".repeat(BOX_INNER))
}

fn box_row(plain: &str, colored: &str) -> String {
    let pad = BOX_CONTENT.saturating_sub(plain.chars().count());
    format!("  {CYAN}│{RESET} {colored}{} {CYAN}│{RESET}", " ".repeat(pad))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

fn kv_row(key: &str, plain_val: &str, colored_val: &str) -> String {
    let k = format!("{key:<8}");
    let plain = format!("  {k}: {plain_val}");
    let colored = format!("  {GRAY}{k}:{RESET} {colored_val}");
    box_row(&plain, &colored)
}

fn print_banner() {
    clear_screen();
}

fn print_info(school: &School) {
    let svc = query_service();
    let (status_plain, status_colored) = match svc.as_str() {
        "berjalan" => ("Connected".to_string(), format!("{BOLD}{GREEN}Connected{RESET}")),
        "berhenti" | "belum terpasang" => ("Disconnected".to_string(), format!("{BOLD}{RED}Disconnected{RESET}")),
        _ => ("Sedang berubah".to_string(), format!("{BOLD}{YELLOW}Sedang berubah{RESET}")),
    };
    let npsn = truncate(&school.npsn, 42);
    let nama = truncate(&school.sekolah, 42);
    let url = truncate(school.url.trim(), 42);

    println!();
    println!("{}", box_top("INFO SEKOLAH"));
    println!("{}", kv_row("NPSN", &npsn, &format!("{BOLD}{WHITE}{npsn}{RESET}")));
    println!("{}", kv_row("Sekolah", &nama, &format!("{BOLD}{WHITE}{nama}{RESET}")));
    println!("{}", kv_row("URL", &url, &format!("{CYAN}{url}{RESET}")));
    println!("{}", box_divider());
    println!("{}", kv_row("Status", &status_plain, &status_colored));
    println!("{}", box_bottom());
}

fn print_menu() {
    println!();
    println!("{}", box_top("MENU"));
    println!("{}", box_row(
        "  [1]  Start Tunnel",
        &format!("  {BOLD}{GREEN}[1]{RESET}  {WHITE}Start Tunnel{RESET}")
    ));
    println!("{}", box_row(
        "  [2]  Stop Tunnel",
        &format!("  {BOLD}{RED}[2]{RESET}  {WHITE}Stop Tunnel{RESET}")
    ));
    println!("{}", box_row(
        "  [3]  Keluar",
        &format!("  {BOLD}{YELLOW}[3]{RESET}  {WHITE}Keluar{RESET}")
    ));
    println!("{}", box_bottom());
}

fn pause() {
    // Jeda singkat agar pesan sempat terbaca, lalu layar otomatis dibersihkan
    std::thread::sleep(Duration::from_millis(1500));
}

fn main() {
    // Panic hook: log ke file + stderr biar tau error kalau force-close
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {:?}\n{}", info, std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(r"C:\temp\tunnel-erapor-panic.log", &msg);
        eprintln!("{}", msg);
    }));

    enable_vt();
    enlarge_font();
    set_console_title();

    // 1. Cek admin, jika bukan minta elevation
    if !is_admin() {
        println!("{BOLD}{YELLOW}Butuh hak Administrator.{RESET}");
        if relaunch_as_admin() {
            return; // Process baru akan jalan, ini exit
        }
        eprintln!("{BOLD}{RED}Gagal mendapatkan hak Administrator.{RESET}");
        pause();
        std::process::exit(1);
    }

    // 2 & 3. Ambil license & data sekolah, ulangi sampai berhasil
    let school = loop {
        let license = match read_license() {
            Some(l) => l,
            None => {
                print_banner();
                println!();
                println!("{GRAY}Masukkan LICENSE untuk mengaktifkan tunnel:{RESET}");
                print!("{BOLD}{CYAN}>{RESET} {BOLD}LICENSE:{RESET} ");
                io::stdout().flush().unwrap();
                let mut input = String::new();
                let n = io::stdin().read_line(&mut input).unwrap_or(0);
                if n == 0 { std::process::exit(0); }
                let lic = input.trim().to_string();
                if lic.is_empty() {
                    println!("{BOLD}{YELLOW}Mohon masukkan LICENSE Anda terlebih dahulu!{RESET}");
                    pause();
                    continue;
                }
                lic
            }
        };

        if let Err(e) = ensure_online() {
            eprintln!("{BOLD}{RED}{e}{RESET}");
            pause();
            continue;
        }

        match fetch_school(&license) {
            Ok(s) if !s.token.is_empty() && !s.url.is_empty() => {
                write_license(&license);
                write_token(&s.token);
                break s;
            }
            Ok(_) => {
                eprintln!("{BOLD}{RED}LICENSE tidak terdaftar! Periksa kembali LICENSE Anda.{RESET}");
                let _ = fs::remove_file(license_file());
                pause();
            }
            Err(e) => {
                if e == "Data kosong" {
                    eprintln!("{BOLD}{RED}LICENSE tidak terdaftar! Periksa kembali LICENSE Anda.{RESET}");
                } else {
                    eprintln!("{BOLD}{RED}Gagal ambil data: {e}. Coba lagi.{RESET}");
                }
                let _ = fs::remove_file(license_file());
                pause();
            }
        }
    };

    // 4. Loop menu
    loop {
        print_banner();
        print_info(&school);
        print_menu();
        println!();
        print!("{BOLD}{CYAN}>{RESET} {BOLD}Pilih menu [1-3]:{RESET} ");
        io::stdout().flush().unwrap();

        let mut choice = String::new();
        io::stdin().read_line(&mut choice).unwrap();
        let choice = choice.trim();

        let cloudflared = match get_cloudflared() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{BOLD}{RED}{e}{RESET}");
                pause();
                continue;
            }
        };

        match choice {
            "1" => {
                if let Err(e) = ensure_online() {
                    eprintln!("{BOLD}{RED}{e}{RESET}");
                    pause();
                    continue;
                }
                match install_service(&cloudflared, &school.token) {
                    Ok(_) => {
                        let _ = apply_base_url(&school.url);
                        println!("\n{BOLD}{GREEN}Tunnel aktif!{RESET}");
                        println!("{GRAY}Akses e-Rapor via:{RESET} {BOLD}{CYAN}{}{RESET}", school.url);
                    }
                    Err(e) => println!("\n{BOLD}{RED}Gagal: {e}{RESET}"),
                }
                pause();
            }
            "2" => {
                let stopped = stop_service();
                let _ = uninstall_service(&cloudflared);
                let _ = reset_base_url();
                match stopped {
                    Ok(_) => println!("\n{BOLD}{GREEN}Tunnel dihentikan!{RESET}"),
                    Err(e) => println!("\n{BOLD}{RED}Gagal stop: {e}{RESET}"),
                }
                pause();
            }
            "3" => {
                println!("{GRAY}Keluar...{RESET}");
                break;
            }
            _ => {
                println!("{BOLD}{YELLOW}Pilihan tidak valid.{RESET}");
                std::thread::sleep(Duration::from_millis(800));
            }
        }
    }
}