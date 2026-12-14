# Windows packaging (maintainers)

This folder holds the inputs for the two Windows artifacts produced by the
tag-driven `Release` workflow:

- `mobilis.iss` — Inno Setup 6 script for the per-user installer.
- `PORTABLE-README.txt` — note shipped inside the portable ZIP.

The version is **never** hardcoded here. It comes from `[package].version` in
`Cargo.toml` and is passed in full, including any pre-release suffix (for
example `2.0.0-rc.1`), so installer names and ZIP names match the Cargo
version exactly.

## Design (and why it must stay this way)

MOBILIS resolves its app root by walking up from the executable looking for
`config.json` (`src/paths.rs`) and writes `config.json`, `data\` and `archive\`
next to that root. A `Program Files` install would break that model, so:

- `PrivilegesRequired=lowest` — per-user install, no admin/UAC prompt.
- `DefaultDirName={localappdata}\Programs\MOBILIS` — `%LOCALAPPDATA%\Programs\MOBILIS`.
- Stable `AppId` GUID — upgrades install over the same directory.
- Start Menu shortcut, plus an optional desktop shortcut (`desktopicon` task).
- Post-install "Launch MOBILIS" run entry.
- `Compression=lzma2`, `SolidCompression=yes`, `WizardStyle=modern`.
- `OutputBaseFilename=MOBILIS-setup-{#AppVersion}` → e.g. `MOBILIS-setup-2.0.0-rc.1.exe`.

The branding icon at `assets/branding/icon/mobilis.ico` is optional. The script
guards it with `#if FileExists(IconFile)`; if it is missing, the build still
succeeds and the shortcuts simply use the executable's own icon.

## What the installer does and does not touch

Installs: `mobilis.exe`, and `mobilis.ico` when the branding icon exists. It
also creates the Start Menu / optional desktop shortcuts and an Uninstall
entry.

Does **not** install or delete: `config.json`, `data\`, `archive\`, or anything
inside them. There is deliberately no `[UninstallDelete]` section, so:

- Upgrades keep your settings, metadata, backups, thumbnails and media.
- Uninstalling removes the app and its shortcuts but leaves `config.json`,
  `data\` and `archive\` in place. Remove them manually if you really want to
  delete your archive.

## Build locally

With Inno Setup 6 installed (`ISCC.exe`, typically
`C:\Program Files (x86)\Inno Setup 6\ISCC.exe`):

```bat
cd C:\MOBILIS\packaging\windows
"C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=2.0.0-rc.1 mobilis.iss
```

The result is `packaging\windows\Output\MOBILIS-setup-2.0.0-rc.1.exe`. Build
the binary first with `cargo build --release` from the repository root; the
script reads `..\..\target\release\mobilis.exe` by default.

Working from a different directory? Pass absolute paths so `FileExists` and
`[Files]` resolve identically:

```bat
ISCC.exe /DAppVersion=2.0.0-rc.1 ^
  /DMyAppExePath=C:\MOBILIS\target\release\mobilis.exe ^
  /DIconFile=C:\MOBILIS\assets\branding\icon\mobilis.ico ^
  C:\MOBILIS\packaging\windows\mobilis.iss
```

## How CI passes the version

`.github/workflows/release.yml` reads `[package].version` from `Cargo.toml`,
checks that the pushed tag is exactly `v<that version>`, then calls ISCC with
`/DAppVersion=<full version>`. No parsing or suffix stripping happens: a
`2.0.0-rc.1` Cargo version becomes a `v2.0.0-rc.1` tag,
`MOBILIS-setup-2.0.0-rc.1.exe`, and `mobilis-2.0.0-rc.1-portable.zip`. The
release is published with `prerelease: true` for `rc` tags.

See [DOCUMENTATION/installer.md](../../DOCUMENTATION/installer.md) for the
user-facing guide and the pre-release / stable release checklists.
