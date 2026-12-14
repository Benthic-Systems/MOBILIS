//! Native-window video preview, without a decoder dependency.
//!
//! This module deliberately stays small: it offers the desktop UI a **still
//! frame** for a video item plus a way to hand the full file to the OS player.
//! It never links a decoder crate. Real in-app playback (motion + audio,
//! seeking, volume) would require a media/decoder crate (and an audio sink),
//! which is out of scope here — the browser dashboard's `<video>` element is
//! not reproducible with egui alone.
//!
//! The still frame is the same JPEG that the server would generate: the cached
//! `<thumb_dir>/<item_id>.jpg` is reused when present, otherwise ffmpeg is
//! shelled out to synchronously with the exact argument list used by
//! `media::extract_video_thumb`. No Tokio runtime is needed, so this is safe to
//! call from an egui event callback. Playback falls back to
//! [`open_external`], which launches the OS default player.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::paths::thumb_dir;

/// `CREATE_NO_WINDOW` — mirrors Node's `windowsHide` and the flag used by
/// `media::detect_ffmpeg` / `media::run_ffmpeg_frame` so ffmpeg never flashes a
/// console window over the native UI.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// One extracted (or cached) preview frame.
#[derive(Clone, Debug)]
pub struct VideoFrame {
    /// Absolute path to the JPEG on disk (always `<thumb_dir>/<item_id>.jpg`).
    pub path: PathBuf,
    /// `true` when the file already existed and ffmpeg was not run.
    pub from_cache: bool,
}

/// Whether an ffmpeg binary can be run, via the same probe the server uses at
/// startup (`media::detect_ffmpeg`). The probe has a five-second budget and
/// never panics, so calling this from a UI callback is acceptable.
pub fn ffmpeg_available() -> bool {
    crate::media::detect_ffmpeg()
}

/// Return the preview JPEG for `item_id`, extracting it from `video_path` when
/// it is not cached yet.
///
/// The destination is exactly `paths::thumb_dir()/<item_id>.jpg`, the same path
/// `load_thumbnail` in the desktop UI decodes, so the grid and the preview share
/// one cache. On a cache hit ffmpeg is never touched. On a miss, ffmpeg is
/// invoked synchronously with the same arguments as the server's frame
/// extractor: `-hide_banner -loglevel error -ss <seek> -i <video_path>
/// -frames:v 1 -q:v 2 -y <dst>`, first at 1 second and then at 0 for clips too
/// short to have a frame at 1 second. Any partial output is removed on failure.
///
/// Returns `Err` with a clear message when ffmpeg is missing or when it could
/// not produce a file. The caller can then fall back to [`open_external`].
pub fn frame_for(item_id: &str, video_path: &Path) -> Result<VideoFrame, String> {
    let dst = thumb_dir().join(format!("{}.jpg", item_id));

    // Cache hit: no subprocess, no blocking work beyond a stat.
    if dst.exists() {
        return Ok(VideoFrame {
            path: dst,
            from_cache: true,
        });
    }

    if !ffmpeg_available() {
        return Err(format!(
            "ffmpeg is not available, so no preview frame could be extracted from '{}'. \
             Install ffmpeg or open the video externally.",
            video_path.display()
        ));
    }

    // `media::extract_video_thumb` assumes the thumb directory already exists;
    // make sure it does so this synchronous path cannot fail on a fresh install.
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    for seek in ["1", "0"] {
        if extract_frame_once(video_path, &dst, seek) && dst.exists() {
            return Ok(VideoFrame {
                path: dst,
                from_cache: false,
            });
        }
    }

    // Drop a partial file, mirroring the server's cleanup on failure.
    let _ = std::fs::remove_file(&dst);
    Err(format!(
        "ffmpeg could not extract a preview frame from '{}'.",
        video_path.display()
    ))
}

/// Run ffmpeg once for a single seek target; `true` only on a clean exit.
///
/// Mirrors `media::run_ffmpeg_frame` and the argument list in
/// `media::extract_video_thumb`, but uses `std::process::Command` so it works
/// on the desktop UI thread with no Tokio runtime. All stdio is discarded, as
/// in the server.
fn extract_frame_once(src: &Path, dst: &Path, seek: &str) -> bool {
    let args: &[&OsStr] = &[
        OsStr::new("-ss"),
        OsStr::new(seek),
        OsStr::new("-i"),
        src.as_os_str(),
        OsStr::new("-frames:v"),
        OsStr::new("1"),
        OsStr::new("-q:v"),
        OsStr::new("2"),
        OsStr::new("-y"),
        dst.as_os_str(),
    ];

    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    matches!(cmd.status(), Ok(status) if status.success())
}

/// Open `path` in the OS default video player, giving the native UI a playback
/// fallback (it cannot play audio/motion itself — see the module docs).
///
/// On Windows this runs `cmd /C start "" "<path>"`. The empty first quoted
/// argument is the window title that `start` expects; passing it explicitly
/// prevents a quoted path containing spaces from being mistaken for the title.
/// `std::process::Command` quotes the path for us. `CREATE_NO_WINDOW` keeps the
/// helper `cmd` itself from flashing a console.
///
/// On other platforms the equivalent `open` (macOS) / `xdg-open` fallback is
/// used. Returns `Err` if the launcher cannot be started or exits unsuccessfully.
pub fn open_external(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", ""]).arg(path);
        cmd.creation_flags(CREATE_NO_WINDOW);
        return match cmd.status() {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!(
                "Could not open '{}' in the default player (exit status {}).",
                path.display(),
                status
            )),
            Err(err) => Err(format!(
                "Could not open '{}' in the default player: {}.",
                path.display(),
                err
            )),
        };
    }

    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        return match std::process::Command::new(opener).arg(path).status() {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!(
                "Could not open '{}' in the default player (exit status {}).",
                path.display(),
                status
            )),
            Err(err) => Err(format!(
                "Could not open '{}' in the default player: {}.",
                path.display(),
                err
            )),
        };
    }
}
