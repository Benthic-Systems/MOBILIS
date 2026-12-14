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

#[tokio::main]
async fn main() {
    // The native egui window is the default: double-clicking the exe opens it.
    // `--server` keeps the original axum server behavior (start.bat passes it),
    // and `--desktop` / `--gui` are still accepted as explicit no-ops.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let server = args.iter().any(|arg| arg == "--server");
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