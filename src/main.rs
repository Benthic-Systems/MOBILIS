//! MOBILIS — local art archive (native desktop app and HTTP server).
//!
//! Startup mirrors `server.js` L2796-2810: load persisted state, detect ffmpeg,
//! backfill image dimensions, print the banner, then serve on `$PORT`
//! (default 8787). Any startup failure prints `Failed to start: <err>` and
//! exits with code 1, matching the Node `.catch(...)`.

mod danbooru;
mod desktop_ui;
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
        // A double-click opens a console alongside the window; hide it. An
        // explicit flag means the user launched from a terminal, so keep it.
        if args.is_empty() {
            hide_console();
        }
        if let Err(e) = desktop_ui::run() {
            eprintln!("Failed to start: {}", e);
            std::process::exit(1);
        }
        return;
    }

    if let Err(e) = run().await {
        eprintln!("Failed to start: {}", e);
        std::process::exit(1);
    }
}

/// Hide the console window that Windows creates for a double-clicked exe.
/// Plain FFI to user32/kernel32, so no extra crate is needed.
#[cfg(target_os = "windows")]
fn hide_console() {
    extern "system" {
        fn GetConsoleWindow() -> isize;
        fn ShowWindow(hwnd: isize, command: i32) -> i32;
    }
    const SW_HIDE: i32 = 0;
    // SAFETY: both calls are plain Win32 window operations on the current
    // process's own console; a null handle (no console) is checked first.
    unsafe {
        let hwnd = GetConsoleWindow();
        if hwnd != 0 {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn hide_console() {}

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
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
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