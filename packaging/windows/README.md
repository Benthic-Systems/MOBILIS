# Windows packaging (maintainers)

This folder holds the inputs for the two Windows artifacts produced by the
tag-driven `Release` workflow:

- `mobilis.iss` contains the Inno Setup 6 script for the per-user installer.
- `PORTABLE-README.txt` is the note shipped inside the portable ZIP.

The version is **never** hardcoded here. It comes from `[package].version` in
`Cargo.toml` and is passed in full, including any pre-release suffix (for
example `2.0.0-rc.1`), so installer names and ZIP names match the Cargo
version exactly.

## Design (and why it must stay this way)

MOBILIS resolves its app root by walking up from the executable looking for
`config.json` (`src/paths.rs`) and writes `config.json`, `data\` and `archive\`
next to that root. A `Program Files` install would break that model, so:

- `PrivilegesRequired=lowest` installs for the current user without an administrator prompt.
- `DefaultDirName={localappdata}\Programs\MOBILIS` resolves to `%LOCALAPPDATA%\Programs\MOBILIS`.
- The stable `AppId` GUID makes upgrades install over the same directory.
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

## Optional Authenticode signing

The `Release` workflow signs automatically once both repository secrets are
set; while they are absent the signing steps are skipped and the output is the
same unsigned build as before:

- `WINDOWS_SIGNING_PFX_BASE64` contains the base64 text of the code-signing `.pfx`
  (private key included).
- `WINDOWS_SIGNING_PFX_PASSWORD` contains the password for that `.pfx`.

Create the base64 value from a PFX with PowerShell, then paste it into the
secret (one line, never committed):

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("C:\path\to\mobilis-signing.pfx")) | Set-Clipboard
```

CI decodes it to a temp file under `RUNNER_TEMP`, signs
`target\release\mobilis.exe` before staging it into the portable ZIP and before
Inno Setup compiles the installer, then signs `MOBILIS-setup-<version>.exe`, and
deletes the temp PFX. Both use `signtool` (from the Windows SDK) with a SHA-256
file digest and the RFC 3161 timestamp server `http://timestamp.digicert.com`:

```
signtool sign /f <pfx> /p <password> /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 <file>
```

An **EV** certificate builds SmartScreen reputation faster than an **OV**
certificate, but a fresh certificate of either kind still shows *"Windows
protected your PC"* until reputation accumulates. Signing is not an instant
pass. Always verify the publisher under **Properties → Digital Signatures** and
the hashes in `SHA256SUMS.txt`.

**Manual fallback:** when the secrets are unavailable, sign the built exe with
`signtool` (command above), rebuild the installer so it embeds that signed exe,
then sign `MOBILIS-setup-<version>.exe` the same way. Regenerate
`SHA256SUMS.txt` after signing.

See [DOCUMENTATION/installer.md](../../DOCUMENTATION/installer.md) for the
user-facing guide and the pre-release / stable release checklists.
