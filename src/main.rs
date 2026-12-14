//! MOBILIS — local art archive (native desktop app and HTTP server).
//!
//! Startup mirrors `server.js` L2796-2810: load persisted state, detect ffmpeg,
//! backfill image dimensions, print the banner, then serve on `$PORT`
//! (default 8787). Any startup failure prints `Failed to start: <err>` and
//! exits with code 1, matching the Node `.catch(...)`.

// A release build is a windowed app: double-clicking the exe never opens a
// console. Server mode re-attaches to the console of the cmd window that
// start.bat creates (see `ensure_server_console`).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod danbooru;
mod desktop_backup;
mod desktop_bulk;
mod desktop_curation;
mod desktop_files;
mod desktop_import;
mod desktop_settings;
mod desktop_suggest;
mod desktop_ui;
mod desktop_video;
mod http;
mod jsutil;
mod media;
mod models;
mod normalize;
mod paths;
mod remote;
mod router;
mod routes_misc;
mod search;
mod serve;
mod state;
mod stats;
mod store;
mod wiki_core;
mod wiki_images;

#[cfg(test)]
mod tests;

use crate::state::AppState;

/// Cross-process single-instance guard, held for the whole of `main`.
///
/// Windows uses a named mutex rather than a lock file: the OS releases it even
/// when the process crashes, so a stale lock can never brick the app. A second
/// process gets `ERROR_ALREADY_EXISTS` and exits with a clear message. Other
/// platforms use a PID lock file under `data/` that a later start treats as
/// stale once that PID is gone.
struct InstanceGuard {
    #[cfg(target_os = "windows")]
    handle: isize,
    #[cfg(not(target_os = "windows"))]
    lock_path: Option<std::path::PathBuf>,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        // SAFETY: `handle` is the owned mutex handle from CreateMutexW; closing
        // it on normal exit is paired with the OS closing it on abnormal exit.
        unsafe {
            CloseHandle(self.handle);
        }
        #[cfg(not(target_os = "windows"))]
        if let Some(path) = self.lock_path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(target_os = "windows")]
extern "system" {
    fn CreateMutexW(attributes: *const u8, initial_owner: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn SetLastError(code: u32);
    fn CloseHandle(handle: isize) -> i32;
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

fn acquire_instance_guard() -> Result<InstanceGuard, String> {
    #[cfg(target_os = "windows")]
    {
        const ERROR_ALREADY_EXISTS: u32 = 183;
        let name: Vec<u16> = "MOBILIS_SINGLE_INSTANCE\0".encode_utf16().collect();
        // SAFETY: the name is a valid null-terminated UTF-16 string and the
        // security attributes pointer is null (default descriptor). The handle
        // is owned by InstanceGuard and closed on drop or by the OS on exit.
        unsafe {
            SetLastError(0);
            let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
            if handle == 0 {
                return Err(format!(
                    "Could not create the single-instance lock (Win32 error {})",
                    GetLastError()
                ));
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return Err("MOBILIS is already running".to_string());
            }
            Ok(InstanceGuard { handle })
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        use std::fs::{self, OpenOptions};
        use std::io::Write;

        let path = crate::paths::data_dir().join("mobilis.lock");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(pid) = text.trim().parse::<u32>() {
                if pid != std::process::id() && pid_alive(pid) {
                    return Err("MOBILIS is already running".to_string());
                }
            }
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        write!(file, "{}", std::process::id()).map_err(|e| e.to_string())?;
        Ok(InstanceGuard {
            lock_path: Some(path),
        })
    }
}

#[cfg(not(target_os = "windows"))]
fn pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::process::Command::new("kill")
            .arg("-0")
            .arg(pid.to_string())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

/// Print the failure everywhere; the windowed desktop build also needs a
/// visible dialog because it has no console to read stderr from.
fn show_startup_error(server: bool, message: &str) {
    #[cfg(not(target_os = "windows"))]
    let _ = server;
    eprintln!("Failed to start: {}", message);
    #[cfg(target_os = "windows")]
    if !server {
        let text: Vec<u16> = format!("{}\0", message.replace('\n', " "))
            .encode_utf16()
            .collect();
        let caption: Vec<u16> = "MOBILIS\0".encode_utf16().collect();
        // SAFETY: both buffers are null-terminated UTF-16 and a null owner is
        // valid; the call only displays a modal message box.
        unsafe {
            MessageBoxW(0, text.as_ptr(), caption.as_ptr(), 0x10);
        }
    }
}

#[tokio::main]
async fn main() {
    // The native egui window is the default: double-clicking the exe opens it.
    // `--server` keeps the original axum server behavior (start.bat passes it),
    // and `--desktop` / `--gui` are still accepted as explicit no-ops.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let server = args.iter().any(|arg| arg == "--server");

    // Both modes share one archive, so only one process may run at a time.
    // The guard is released when main returns (or by the OS on a crash).
    let _instance = match acquire_instance_guard() {
        Ok(guard) => guard,
        Err(error) => {
            show_startup_error(server, &error);
            std::process::exit(1);
        }
    };

    if !server {
        // Debug builds keep the console subsystem, so a double-click can still
        // flash a console; hide it (release builds have no console at all).
        if args.is_empty() {
            hide_console();
        }
        if let Err(e) = desktop_ui::run() {
            eprintln!("Failed to start: {}", e);
            std::process::exit(1);
        }
        return;
    }

    ensure_server_console();
    if let Err(e) = run().await {
        eprintln!("Failed to start: {}", e);
        std::process::exit(1);
    }
}

/// Hide the console window only when this process owns it (a double-click).
/// When launched from an existing terminal the console has other processes
/// attached and is left alone.
#[cfg(target_os = "windows")]
fn hide_console() {
    extern "system" {
        fn GetConsoleWindow() -> isize;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn ShowWindow(hwnd: isize, command: i32) -> i32;
    }
    const SW_HIDE: i32 = 0;
    // SAFETY: plain Win32 calls on this process's own console; the buffer is
    // valid for `count` entries and a null window handle is checked first.
    unsafe {
        let hwnd = GetConsoleWindow();
        if hwnd == 0 {
            return;
        }
        let mut pids = [0u32; 8];
        let count = GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32);
        if count == 1 {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Release builds are windowed-subsystem, so server mode attaches to the
/// console of the cmd window start.bat opens: the banner stays visible there
/// and closing that window still stops the server.
#[cfg(target_os = "windows")]
fn ensure_server_console() {
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetConsoleWindow() -> isize;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    // SAFETY: AttachConsole is a no-op failure if a console is already
    // attached or the parent has none; the return value is intentionally
    // ignored (the server works without a console either way).
    unsafe {
        if GetConsoleWindow() == 0 {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn hide_console() {}

#[cfg(not(target_os = "windows"))]
fn ensure_server_console() {}

/// Node: `const PORT = Number(process.env.PORT || 8787);` (server.js L31).
/// An empty or unset `PORT` falls back to 8787; an unparseable value does too.
fn port() -> u16 {
    match std::env::var("PORT") {
        Ok(p) if !p.is_empty() => p.trim().parse::<u16>().unwrap_or(8787),
        _ => 8787,
    }
}

async fn run() -> Result<(), String> {
    // loadState().then(detectFfmpeg).then(backfillDimensions) — server.js L2796-2799.
    let db = store::load_state()?;
    let ffmpeg_available = media::detect_ffmpeg();
    let state = AppState::new(db, ffmpeg_available);
    store::backfill_dimensions(&state).await?;

    let port = port();

    // Banner values, read once under the lock (server.js L2801-2808).
    let (items_count, archive_root) = {
        let db = state.db.read().await;
        (db.items.len(), paths::resolve_archive_root(&db.config))
    };

    // Bind before announcing, like the Node listen callback (server.js L2800).
    // Bind loopback by default: the API has no authentication, so it must not
    // be reachable from the network. `MOBILIS_HOST` opts into another address.
    let host = std::env::var("MOBILIS_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let listener = tokio::net::TcpListener::bind((host.as_str(), port))
        .await
        .map_err(|e| e.to_string())?;

    println!();
    println!("  MOBILIS");
    println!("  Open:  http://localhost:{}", port);
    println!("  Files: {}", archive_root.display());
    println!("  Items: {}", items_count);
    println!(
        "  Video thumbs: {}",
        if ffmpeg_available {
            "ffmpeg detected — frames extracted on import"
        } else {
            "ffmpeg not found — videos keep the placeholder icon (install ffmpeg to enable them)"
        }
    );
    println!();

    let app = router::router(state);
    axum::serve(listener, app).await.map_err(|e| e.to_string())?;
    Ok(())
}