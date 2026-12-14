//! Media, thumbnails and duplicate detection for the native window.
//!
//! The desktop calls `detect_ffmpeg`, `write_image_thumb`, `phash_jobs` /
//! `compute_phash_for` and `find_duplicate_groups`. Where server.js shells out
//! to PowerShell (make-thumbs.ps1 / make-phash.ps1), this port computes the same
//! outputs natively with the `image` crate: thumbnails are longest-side 400
//! composited onto white at JPEG quality 82, fingerprints are 9x8 dHash
//! gradients rendered as 16 lowercase hex digits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::models::{Item, THUMB_SUPPORTED_EXT};
use crate::paths::{from_stored_path, js_extname, resolve_archive_root};
use crate::state::Db;

/// NEAR_DUP_MAX_DISTANCE (server.js L1445): two images whose dHashes differ in
/// at most this many bits count as a near-duplicate pair.
const NEAR_DUP_MAX_DISTANCE: u32 = 8;
/// $MaxSize in make-thumbs.ps1: longest thumbnail side.
const THUMB_MAX_SIZE: u32 = 400;
/// JPEG quality parameter in make-thumbs.ps1.
const THUMB_JPEG_QUALITY: u8 = 82;
/// detectFfmpeg's five-second budget (server.js L1312).
const FFMPEG_PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// CREATE_NO_WINDOW — mirrors Node's `windowsHide` on the probe child.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Largest allowed side of a combined panorama (both width and height).
#[allow(dead_code)] // backend API; the desktop action is wired separately
const COMBINE_MAX_DIMENSION: u32 = 16_384;
/// Pixel budget for a combined panorama (100 MP = 400 MiB as RGBA8).
#[allow(dead_code)] // backend API; the desktop action is wired separately
const COMBINE_MAX_PIXELS: u64 = 100_000_000;

/* ------------------------------------------------------------------ */
/* ffmpeg detection                                                     */
/* ------------------------------------------------------------------ */

/// Mirrors `detectFfmpeg()` — true when an ffmpeg binary is runnable.
///
/// The probe runs with every stdio handle ignored (no pipes, so it also works
/// in locked-down shells) and a five-second budget, exactly like the Node
/// version. It never panics: a missing binary, a hung probe or a failed wait
/// all answer false, since this runs at startup before anything else.
pub fn detect_ffmpeg() -> bool {
    let mut child = match spawn_ffmpeg_probe() {
        Ok(child) => child,
        Err(_) => return false,
    };
    let deadline = Instant::now() + FFMPEG_PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn spawn_ffmpeg_probe() -> std::io::Result<std::process::Child> {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.arg("-version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
}

/* ------------------------------------------------------------------ */
/* Thumbnails                                                           */
/* ------------------------------------------------------------------ */

/// Decode an image with hard limits, so a tiny crafted file cannot allocate
/// gigabytes (decompression bomb).
pub(crate) fn decode_image_limited(path: &Path) -> Option<image::DynamicImage> {
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}

/// writeThumb from scripts/make-thumbs.ps1: longest side <= 400, bicubic-ish
/// resize composited onto a white background, JPEG quality 82. Broken or
/// unsupported files are skipped silently.
///
/// `pub(crate)` so the native import path can fill `data/thumbs` synchronously
/// without duplicating the resize/composite logic.
pub(crate) fn write_image_thumb(src: &Path, dst: &Path) {
    let img = match decode_image_limited(src) {
        Some(img) => img,
        None => return,
    };
    let width = img.width();
    let height = img.height();
    let longest = width.max(height);
    if longest == 0 {
        return;
    }
    let scale = (THUMB_MAX_SIZE as f64 / longest as f64).min(1.0);
    // .NET's [Math]::Round is banker's rounding; round_ties_even matches it.
    let tw = ((width as f64 * scale).round_ties_even() as u32).max(1);
    let th = ((height as f64 * scale).round_ties_even() as u32).max(1);
    let rgba = img.to_rgba8();
    let resized = image::imageops::resize(&rgba, tw, th, image::imageops::FilterType::CatmullRom);
    // GDI+ clears the canvas to white first, so transparency composites over white.
    let mut canvas = image::RgbaImage::from_pixel(tw, th, image::Rgba([255, 255, 255, 255]));
    image::imageops::overlay(&mut canvas, &resized, 0, 0);
    let rgb = image::DynamicImage::ImageRgba8(canvas).to_rgb8();
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(file) = std::fs::File::create(dst) {
        use image::ImageEncoder;
        let encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(file, THUMB_JPEG_QUALITY);
        let _ = encoder.write_image(rgb.as_raw(), tw, th, image::ExtendedColorType::Rgb8);
    }
}

/* ------------------------------------------------------------------ */
/* Panorama tile combination                                           */
/* ------------------------------------------------------------------ */

/// Decode one panorama tile with the same hard limits the combiner enforces
/// on its output, so a crafted input cannot bypass the guardrails. Decode
/// failures carry the file name for the UI to show.
#[allow(dead_code)] // backend API; the desktop action is wired separately
fn load_combine_tile(path: &Path) -> Result<image::DynamicImage, String> {
    let name = path.display();
    let mut reader = image::ImageReader::open(path)
        .map_err(|err| format!("{name}: {err}"))?
        .with_guessed_format()
        .map_err(|err| format!("{name}: {err}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(COMBINE_MAX_DIMENSION);
    limits.max_image_height = Some(COMBINE_MAX_DIMENSION);
    limits.max_alloc = Some(COMBINE_MAX_PIXELS * std::mem::size_of::<image::Rgba<u8>>() as u64);
    reader.limits(limits);
    reader.decode().map_err(|err| format!("{name}: {err}"))
}

/// Concatenate split-panorama tiles in the order given, scaling them to a
/// common cross-section first: for a horizontal strip every tile gets the
/// largest tile height, with its width scaled proportionally; for a vertical
/// strip every tile gets the largest tile width, with its height scaled
/// proportionally. Tiles already at the common size are copied unchanged.
/// All tiles are normalized to RGBA8, so mixed formats work.
///
/// This is **honest concatenation, not seamless stitching**: split-panorama
/// seams are copied verbatim and are never blended, aligned or feathered.
///
/// Returns the composed image rather than writing a file — that keeps the
/// helper deterministic and side-effect free, so the UI can preview it and
/// decide where/how to encode it (e.g. next to `paths[0]`). The caller owns
/// saving. Empty input, over-large results and decode errors are reported as
/// `Err` with the relevant limit or offending file name.
#[allow(dead_code)] // backend API; the desktop action is wired separately
pub fn combine_images(paths: &[PathBuf], vertical: bool) -> Result<image::DynamicImage, String> {
    if paths.is_empty() {
        return Err("No images to combine".to_string());
    }

    let mut tiles = Vec::with_capacity(paths.len());
    for path in paths {
        tiles.push(load_combine_tile(path)?.to_rgba8());
    }

    // The largest cross-section is the deterministic common size: it avoids
    // downscaling the other tiles unnecessarily.
    let common = if vertical {
        tiles.iter().map(image::RgbaImage::width).max().unwrap().max(1)
    } else {
        tiles.iter().map(image::RgbaImage::height).max().unwrap().max(1)
    };

    let mut scaled = Vec::with_capacity(tiles.len());
    let mut extent: u64 = 0; // total width (horizontal) or height (vertical)
    let cross = common; // output height (horizontal) or width (vertical)
    for tile in &tiles {
        let (w, h) = (tile.width(), tile.height());
        let target = if vertical {
            let h = ((f64::from(h) * f64::from(common) / f64::from(w)).round_ties_even() as u32).max(1);
            extent += u64::from(h);
            (common, h)
        } else {
            let w = ((f64::from(w) * f64::from(common) / f64::from(h)).round_ties_even() as u32).max(1);
            extent += u64::from(w);
            (w, common)
        };
        let resized = if (tile.width(), tile.height()) == target {
            tile.clone()
        } else {
            image::imageops::resize(
                tile,
                target.0,
                target.1,
                image::imageops::FilterType::CatmullRom,
            )
        };
        scaled.push(resized);
    }

    let (width, height) = if vertical {
        (u64::from(cross), extent)
    } else {
        (extent, u64::from(cross))
    };
    if width > u64::from(COMBINE_MAX_DIMENSION) || height > u64::from(COMBINE_MAX_DIMENSION) {
        return Err(format!(
            "Combined image {width}x{height} exceeds the {COMBINE_MAX_DIMENSION} px side limit"
        ));
    }
    if width.saturating_mul(height) > COMBINE_MAX_PIXELS {
        return Err(format!(
            "Combined image {width}x{height} exceeds the {COMBINE_MAX_PIXELS} pixel budget"
        ));
    }

    let (width, height) = (width as u32, height as u32);
    let mut canvas = image::RgbaImage::new(width, height);
    let mut offset = 0u32;
    for tile in &scaled {
        if vertical {
            image::imageops::overlay(&mut canvas, tile, 0, i64::from(offset));
            offset += tile.height();
        } else {
            image::imageops::overlay(&mut canvas, tile, i64::from(offset), 0);
            offset += tile.width();
        }
    }
    Ok(image::DynamicImage::ImageRgba8(canvas))
}

/* ------------------------------------------------------------------ */
/* Perceptual near-duplicates (dHash fingerprints)                     */
/* ------------------------------------------------------------------ */

/// PHASH_RE = /^[0-9a-f]{16}$/ (server.js L1446), hand-rolled without regex.
pub(crate) fn phash_hex_valid(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// phashBytes + the hex parse in server.js: a valid 16-digit dHash as 64 bits.
pub(crate) fn phash_value(hex: &str) -> Option<u64> {
    if !phash_hex_valid(hex) {
        return None;
    }
    u64::from_str_radix(hex, 16).ok()
}

/// phashDistance from server.js L1516-1520: Hamming distance between two
/// 64-bit dHashes (its byte-popcount table is equivalent to u64 XOR popcount).
pub(crate) fn phash_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// New-DHash from scripts/make-phash.ps1: squash to 9x8, compare every pixel
/// with its right neighbour (8 rows x 8 comparisons = 64 gradient bits, MSB
/// first), render as 16 lowercase hex digits. The 9x8 GDI+ bitmap starts out
/// transparent black, so alpha composites over black before the luma compare.
/// Unreadable/unsupported files answer None, like the script skipping them.
fn compute_phash(src: &Path) -> Option<String> {
    let img = image::open(src).ok()?;
    let rgba = img.to_rgba8();
    let small = image::imageops::resize(&rgba, 9, 8, image::imageops::FilterType::CatmullRom);
    let luma = |x: u32, y: u32| -> f64 {
        let p = small.get_pixel(x, y);
        let a = f64::from(p[3]) / 255.0;
        a * (f64::from(p[0]) * 299.0 + f64::from(p[1]) * 587.0 + f64::from(p[2]) * 114.0) / 1000.0
    };
    let mut bits = String::with_capacity(64);
    for y in 0..8u32 {
        for x in 0..8u32 {
            bits.push(if luma(x, y) > luma(x + 1, y) { '1' } else { '0' });
        }
    }
    let value = u64::from_str_radix(&bits, 2).ok()?;
    Some(format!("{:016x}", value))
}

/// Items that are missing a fingerprint, as (item id, absolute source path).
/// Used by the native window's "Fingerprint missing images" action.
pub(crate) fn phash_jobs(db: &Db) -> Vec<(String, PathBuf)> {
    let root = resolve_archive_root(&db.config);
    db.items
        .iter()
        .filter(|item| item.phash.is_none() && phash_supported(item))
        .filter_map(|item| {
            from_stored_path(&root, &item.path)
                .ok()
                .map(|path| (item.id.clone(), path))
        })
        .collect()
}

/// Synchronous fingerprint for one file (the server batches this on Tokio).
pub(crate) fn compute_phash_for(src: &Path) -> Option<String> {
    compute_phash(src)
}

/// phashSupported from server.js L1468-1471.
fn phash_supported(item: &Item) -> bool {
    let ext = js_extname(&item.filename).to_lowercase();
    item.kind == "image"
        && item.phash.as_deref().unwrap_or("").is_empty()
        && THUMB_SUPPORTED_EXT.contains(&ext.as_str())
}

/* ------------------------------------------------------------------ */
/* Duplicate report                                                     */
/* ------------------------------------------------------------------ */

fn brief_item(item: &Item) -> Value {
    serde_json::json!({
        "id": item.id,
        "filename": item.filename,
        "path": item.path,
        "title": item.title,
        "kind": item.kind,
        "size": item.size,
        "width": item.width,
        "height": item.height,
        "addedAt": item.addedAt,
    })
}

/// suggestKeep from server.js L1532-1543: biggest file first, then highest
/// resolution, then the oldest copy (the original in a re-encode pair).
fn suggest_keep(list: &[&Item]) -> (String, String) {
    if list.len() == 1 {
        return (list[0].id.clone(), "only copy".to_string());
    }
    let area = |item: &Item| (item.width as i128) * (item.height as i128);
    // Stable sort like Array.prototype.sort: size desc, area desc, addedAt asc.
    let mut sorted: Vec<&Item> = list.to_vec();
    sorted.sort_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| area(b).cmp(&area(a)))
            .then_with(|| a.addedAt.cmp(&b.addedAt))
    });
    let best = sorted[0];
    let runner = sorted[1];
    let reason = if best.size > runner.size {
        "largest file"
    } else if area(best) > area(runner) {
        "highest resolution"
    } else {
        "oldest copy"
    };
    (best.id.clone(), reason.to_string())
}

fn find_root(parent: &mut [usize], mut i: usize) -> usize {
    // Path halving, exactly like the Node findRoot.
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Mirrors `findDuplicateGroups()` (server.js L1545-1595) — groups items by
/// exact SHA-256 (`exact`) and dHash similarity (`near`), plus the count of
/// images still missing a fingerprint (`missing`). Group and item order follow
/// the Node version's insertion-ordered Maps.
pub fn find_duplicate_groups(db: &Db) -> Value {
    // byHash mirrors the insertion-ordered Map: groups come out in first-seen
    // hash order.
    let mut hash_order: Vec<String> = Vec::new();
    let mut by_hash: HashMap<String, Vec<usize>> = HashMap::new();
    // hashed: (item index, dHash bits) for items with a valid fingerprint.
    let mut hashed: Vec<(usize, u64)> = Vec::new();
    for (idx, item) in db.items.iter().enumerate() {
        if !item.hash.is_empty() {
            if !by_hash.contains_key(&item.hash) {
                hash_order.push(item.hash.clone());
            }
            by_hash.entry(item.hash.clone()).or_default().push(idx);
        }
        if let Some(hex) = item.phash.as_deref() {
            if let Some(bits) = phash_value(hex) {
                hashed.push((idx, bits));
            }
        }
    }

    let exact: Vec<Value> = hash_order
        .iter()
        .filter_map(|hash| by_hash.get(hash))
        .filter(|list| list.len() >= 2)
        .map(|list| {
            let members: Vec<&Item> = list.iter().map(|&idx| &db.items[idx]).collect();
            let (keep_id, keep_reason) = suggest_keep(&members);
            serde_json::json!({
                "items": members.iter().map(|&item| brief_item(item)).collect::<Vec<_>>(),
                "keepId": keep_id,
                "keepReason": keep_reason,
            })
        })
        .collect();

    // Union-find over pairwise near matches. Byte-identical pairs are skipped
    // here — they already appear in the exact-duplicate groups.
    let n = hashed.len();
    let mut parent: Vec<usize> = (0..n).collect();
    for i in 0..n {
        for j in (i + 1)..n {
            let item_i = &db.items[hashed[i].0];
            let item_j = &db.items[hashed[j].0];
            if !item_i.hash.is_empty() && item_i.hash == item_j.hash {
                continue;
            }
            if phash_distance(hashed[i].1, hashed[j].1) <= NEAR_DUP_MAX_DISTANCE {
                let ra = find_root(&mut parent, i);
                let rb = find_root(&mut parent, j);
                if ra != rb {
                    parent[rb] = ra;
                }
            }
        }
    }
    // components, keyed by root and iterated in first-seen root order.
    let mut comp_order: Vec<usize> = Vec::new();
    let mut components: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        let root = find_root(&mut parent, i);
        if !components.contains_key(&root) {
            comp_order.push(root);
        }
        components.entry(root).or_default().push(i);
    }
    let near: Vec<Value> = comp_order
        .iter()
        .filter_map(|root| components.get(root))
        .filter(|members| members.len() >= 2)
        .map(|members| {
            let members_items: Vec<&Item> =
                members.iter().map(|&m| &db.items[hashed[m].0]).collect();
            let (keep_id, keep_reason) = suggest_keep(&members_items);
            serde_json::json!({
                "items": members_items.iter().map(|&item| brief_item(item)).collect::<Vec<_>>(),
                "keepId": keep_id,
                "keepReason": keep_reason,
            })
        })
        .collect();

    let missing = db.items.iter().filter(|item| phash_supported(item)).count();
    serde_json::json!({ "exact": exact, "near": near, "missing": missing })
}
