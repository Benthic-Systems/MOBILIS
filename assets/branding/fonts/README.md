# Bundled brand fonts

Static TrueType fonts vendored here so the native egui app can load them with
`include_bytes!`. Both families are licensed under the **SIL Open Font License,
Version 1.1**; the license texts are included in this directory.

Only new files live here; nothing outside `assets/branding/fonts/` was changed.

## Sources and versions

### Inter (UI family)

- **Version 4.001** (upstream release tag **v4.1**).
- Downloaded from the official release asset
  <https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip>,
  specifically the static TTFs under `extras/ttf/`.
- Release page: <https://github.com/rsms/inter/releases/tag/v4.1>
- License: the zip's `LICENSE.txt` is saved verbatim as `Inter-OFL.txt`.
- Google Fonts mirror (variable font only, so not used here):
  <https://github.com/google/fonts/tree/main/ofl/inter>

### Fraunces (display family)

- **Version 1.003** (per the font `name` table; hinted with ttfautohint
  v1.8.4.16-eb64).
- Static instances from the official Undercase Type repository:
  <https://github.com/undercasetype/Fraunces/tree/master/fonts/ttf>
- Files taken: `Fraunces144pt-Regular.ttf` and `Fraunces144pt-SemiBold.ttf`.
  `144pt` is the display optical size and is the upstream default for the
  `opsz` axis, which suits Fraunces' role as the display family. Smaller
  (`9pt`, `72pt`) and softer (`Soft`, `SuperSoft`) cuts are available at the
  same URL if a different optical size is wanted later.
- License: the repo's `OFL.txt` is saved verbatim as `Fraunces-OFL.txt`.
  <https://github.com/undercasetype/Fraunces/blob/master/OFL.txt>
- Google Fonts mirror (variable font only):
  <https://github.com/google/fonts/tree/main/ofl/fraunces>

## File list

| File | Bytes | Internal family / subfamily | Role |
| --- | ---: | --- | --- |
| `Inter-Regular.ttf` | 411,640 | Inter / Regular | UI body (400) |
| `Inter-Medium.ttf` | 417,300 | Inter Medium / Regular | UI emphasis (500) |
| `Inter-SemiBold.ttf` | 419,744 | Inter SemiBold / Regular | UI labels/headings (600) |
| `Inter-Bold.ttf` | 420,428 | Inter / Bold | UI strong (700) |
| `Fraunces-Regular.ttf` | 92,140 | Fraunces 144pt / Regular | Display/wordmark (400) |
| `Fraunces-SemiBold.ttf` | 93,808 | Fraunces 144pt SemiBold / Regular | Display heading (600) |
| `Inter-OFL.txt` | 4,380 | Not applicable | Inter license text |
| `Fraunces-OFL.txt` | 4,391 | Not applicable | Fraunces license text |

Total font bytes: **1,855,060** (~1.8 MB, well under the ~20 MB budget).

Note: some static Inter cuts store the weight in the *family* name
(`Inter Medium`, `Inter SemiBold`) rather than the subfamily name. egui loads
the raw bytes directly, so this is cosmetic only; it matters just when
inspecting the files with font tools.

## Verification performed

Each `.ttf` was checked with a throwaway script (kept outside the repo):

- sfnt magic bytes are `0x00010000` (TrueType outlines) for all six files;
  none are `OTTO`/`true`, and none failed the check.
- Each file is larger than 50 KB (smallest is 92,140 bytes).
- The family/subfamily/full name and version were read from the font `name`
  table; the values are in the table above.

## License note

Both fonts are under the SIL Open Font License 1.1. Keep `Inter-OFL.txt` and
`Fraunces-OFL.txt` alongside the embedded fonts in any distribution and do not
rename or modify the font files.

## Recommended embed set for egui

- **UI family (Inter):** embed all four files
  `Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf`,
  `Inter-Bold.ttf`. Register them as the normal UI font family and map them
  to egui text styles / `FontId`s for body, emphasis, label and strong text.
  If only one Inter face can be embedded, use `Inter-Regular.ttf`.
- **Display family (Fraunces):** embed `Fraunces-Regular.ttf` and
  `Fraunces-SemiBold.ttf` for headings and the wordmark; use one of them as
  the display `FontId`. Static instances are preferred over the Google Fonts
  variable files because egui/ab_glyph renders a variable font at its default
  instance (Fraunces defaults to Black), whereas these give fixed 400/600
  weights.

Example (path is relative to the Rust source file that contains the macro):

```rust
const UI_REGULAR: &[u8] = include_bytes!("../../assets/branding/fonts/Inter-Regular.ttf");
const DISPLAY_SEMIBOLD: &[u8] = include_bytes!("../../assets/branding/fonts/Fraunces-SemiBold.ttf");
```
