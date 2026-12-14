# MOBILIS Windows icon assets

Rasterized from [`../logo.svg`](../logo.svg) (32×32 viewBox: teal `#35d0c0` nautilus spiral in a `#071016` porthole with a `#ffc857` center point).

## Files

| File | Dimensions | Bytes | Notes |
|---|---|---|---|
| `icon-16.png` | 16×16 | 730 | Faithful downscale of `logo.svg` |
| `icon-24.png` | 24×24 | 1159 | Faithful downscale |
| `icon-32.png` | 32×32 | 1540 | Native size |
| `icon-48.png` | 48×48 | 2369 | Faithful upscale |
| `icon-256.png` | 256×256 | 12847 | Faithful upscale |
| `mobilis.ico` | — | 18731 | 5 PNG-compressed entries: 16, 24, 32, 48, 256 |
| `icon-16-simplified.png` | 16×16 | 670 | Optional, **clearer** 16px alternative (see below) |

Byte counts are from the generation run; they can vary slightly with tool versions.

## Tool used

No SVG rasterizer was installed in the environment: ImageMagick (`magick`), Inkscape, `resvg`, `rsvg-convert` and `ffmpeg` are all absent. Python has Pillow and NumPy but no CairoSVG/cairo. (`convert.exe` on PATH is the Windows disk-conversion utility, **not** ImageMagick.)

So a throwaway Rust crate was built **outside the repo** at:

```
C:\Users\alyss\AppData\Local\Temp\opencode\icon-tool
```

It uses **`resvg` 0.51.0** (which re-exports `usvg` and `tiny-skia`). `usvg` parses the SVG; `resvg::render` rasterizes with a scale transform computed as `target_size / 32`; `tiny_skia::Pixmap::encode_png` writes the PNGs. The ICO container is assembled directly in Rust: a standard 6-byte `ICONDIR` (`reserved = 0`, `type = 1`, `count = 5`) followed by five 16-byte `ICONDIRENTRY` records and the five PNG blobs. Every entry is 32 bpp with no palette; the 256px entry uses the ICO convention of `0` in the width/height bytes (meaning 256). No dependency was added to the MOBILIS `Cargo.toml`, and no existing repo file was modified.

## Validation

Verified with Python (Pillow + `struct`):

- Each PNG starts with the 8-byte PNG signature and its IHDR width/height exactly matches its filename (16, 24, 32, 48, 256); all files are non-zero.
- `mobilis.ico`: `reserved = 0`, `type = 1`, `count = 5`; each directory entry's embedded PNG magic is valid, its dimensions match the directory entry (with `0` treated as 256), and its offset/size lie inside the file.

## 16px legibility

At 16px the full spiral **does degrade into mush**: the inner turns merge into a solid teal blob and the faint outer ring (`stroke-opacity: 0.3`) disappears. The outer curl and the gold center are still readable, so it is *partially* legible rather than completely unreadable — but it is a visibly weaker rendition of the mark.

Because of that, `icon-16-simplified.png` is included as an optional, clearly named alternative. It keeps the brand palette, porthole and gold center, but uses a single open coil (~1.3 turns, radius 2.2–6.0, 1.2px stroke) so the gaps between turns stay visible at 16px. It is **not** in `mobilis.ico` by default; the ICO contains the faithful renders. To use it in the ICO, replace the 16px PNG blob (entry 0) with its bytes.

## Regenerating

From the throwaway crate directory (still present unless temp files were cleaned):

```powershell
$tool = 'C:\Users\alyss\AppData\Local\Temp\opencode\icon-tool'
$out  = 'C:\MOBILIS\assets\branding\icon'

# Faithful PNGs + mobilis.ico
cargo run --release --manifest-path "$tool\Cargo.toml" --bin icon-tool

# Simplified 16px variant: cand2.svg is the source used above
cargo run --release --manifest-path "$tool\Cargo.toml" --bin simplified -- `
  "$tool\cand2.svg" "$out\icon-16-simplified.png" 16

# Validate
python "$tool\validate.py"
```

If the temp crate has been removed, recreate it: `cargo new icon-tool --bin`, put `resvg = "0.51"` in `Cargo.toml`, and restore `src/main.rs` (render loop + ICO writer) from the description above. The rendering call is:

```rust
let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default(),
                                       &resvg::usvg::Resolvers::default())?;
let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
resvg::render(&tree,
              resvg::tiny_skia::Transform::from_scale(size as f32 / 32.0, size as f32 / 32.0),
              &mut pixmap.as_mut());
pixmap.encode_png()?;
```
