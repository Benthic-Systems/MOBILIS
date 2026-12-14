# Installing MOBILIS on Windows

MOBILIS is a single-user, offline, native Windows app. Every release (including
release candidates) ships two artifacts: a per-user **installer** and a
**portable ZIP**. Pre-releases are tagged `vX.Y.Z-rc.N` (for example
`v1.0.0-rc.1`) and published as GitHub prereleases; they are not marked
"latest".

## Installer vs portable

| | Installer | Portable ZIP |
|---|---|---|
| File | `MOBILIS-setup-<version>.exe` | `mobilis-<version>-portable.zip` |
| Admin rights | No (per-user) | No |
| Install location | `%LOCALAPPDATA%\Programs\MOBILIS` | Wherever you extract it |
| Shortcuts | Start Menu, optional desktop | None (make your own) |
| Uninstall | Windows "Apps" / Start Menu | Delete the folder |

Both run the same `mobilis.exe` and use the same data layout.

## Installing

1. Download `MOBILIS-setup-<version>.exe` from the
   [Releases page](https://github.com/redivonaut/MOBILIS/releases).
2. Double-click it. No administrator prompt appears — the app installs for the
   current user only.
3. Optionally accept the desktop shortcut, then finish the wizard. MOBILIS can
   be launched immediately from the final page.

It installs to:

```
%LOCALAPPDATA%\Programs\MOBILIS
```

(typically `C:\Users\<you>\AppData\Local\Programs\MOBILIS`). The Start Menu
entry is named **MOBILIS**.

## Where your data lives (and why it is not in Program Files)

MOBILIS locates its app root by walking up from the executable looking for
`config.json`, and keeps everything it writes next to that root:

```
%LOCALAPPDATA%\Programs\MOBILIS\
  mobilis.exe
  config.json      settings
  data\            metadata, backups, thumbnails, duplicate fingerprints
  archive\         your media files (default layout archive/<series>/<artist>/<file>)
```

`config.json`, `data\` and `archive\` are created on first run and are never
shipped or modified by the installer. This is why the installer deliberately
uses a per-user directory instead of `Program Files`: a normal user cannot
write to `Program Files`, and the app needs to write all three of those paths.

## Upgrading

Download the newer setup and run it. It installs over the same directory and
leaves `config.json`, `data\` and `archive\` exactly as they were. Your
settings, tags, backups and media are preserved. If you installed the portable
ZIP instead, extract the new version over the same folder.

## Uninstalling

Use **Settings → Apps → Installed apps → MOBILIS → Uninstall**, or the Start
Menu entry. This removes `mobilis.exe`, the shortcuts and the Uninstall entry.
It does **not** delete `config.json`, `data\` or `archive\` — your archive
stays on disk. To remove everything, delete the install folder yourself after
copying out anything you want to keep.

## Portable ZIP

Extract `mobilis-<version>-portable.zip` anywhere writable and double-click
`mobilis.exe`. Everything is created next to the exe on first run, exactly as
above. Do not put it in `Program Files`. There is no uninstaller; delete the
folder to remove it. Copy the whole folder to move or back up the app, and see
the included `README.txt` for details.

## SmartScreen and code signing (honest status)

Windows may show *"Windows protected your PC"* / SmartScreen, or label the
download as from an "unknown publisher". **These builds are currently
unsigned**: the project does not yet have a code-signing certificate, so there
is no publisher identity to verify. This is expected, not a sign of malware.

To run an unsigned build: **More info → Run anyway**. Verify the SHA-256
checksum from `SHA256SUMS.txt` against your download first, and only download
from the official Releases page.

Signing is a planned future step; see the maintainer section below. Until a
certificate is configured, the warning will remain.

---

## Maintainer: cutting a pre-release (rc) first

Stable releases are promoted only after at least one release candidate. The
`Release` workflow builds and publishes the artifacts when a `v*` tag is
pushed; it never creates the tag itself.

1. **Version** — bump `[package].version` in `Cargo.toml` to the full version
   including the suffix, e.g. `1.0.0-rc.1`. Do not strip `-rc.1` anywhere;
   it flows into `AppVersion`, `MOBILIS-setup-1.0.0-rc.1.exe` and
   `mobilis-1.0.0-rc.1-portable.zip`. (The parent/maintainer owns this edit.)
2. **Changelog** — add the matching `## [1.0.0-rc.1]` entry to `CHANGELOG.md`.
3. **Commit and push** those changes to `main`.
4. **Tag on main** — `git tag v1.0.0-rc.1` (the tag must be exactly `v` plus the
   Cargo version), then `git push origin v1.0.0-rc.1`.
5. **Workflow** — builds `mobilis.exe`, the portable ZIP, the Inno installer
   (Inno Setup 6 installed via `choco install innosetup -y`), and
   `SHA256SUMS.txt`, then uploads all four to the GitHub Release. `rc` tags are
   published with `prerelease: true`, so they are not "latest".
6. **Release notes** — replace/adjust the generated notes with the relevant
   `CHANGELOG.md` entry; state clearly that it is a release candidate and ask
   for testing.
7. **Verify** — download each artifact, check it against `SHA256SUMS.txt`, and
   smoke-test the installer (per-user path, Start Menu shortcut, launch) and
   the portable ZIP on a clean Windows user account if possible. Do not tag a
   stable version until the rc has been exercised.

## Maintainer: promoting rc to stable (later)

After the rc has been validated:

1. Bump `Cargo.toml` to the stable version (`1.0.0`).
2. Add the final `CHANGELOG.md` entry.
3. Commit/push to `main`, then tag `v1.0.0` on `main` and push the tag.
4. Confirm the Release is **not** prerelease and is marked latest; write the
   notes from the stable CHANGELOG entry.
5. Verify artifacts and checksums the same way as for the rc.

The same `packaging/windows/mobilis.iss` and workflow serve both cases: only
the version string changes.

## Maintainer: optional code signing (not configured)

No signing secrets are wired into the workflow today, so every artifact is
unsigned and SmartScreen will warn as described above. When a certificate is
available, the intended path is:

- Store the base64-encoded PFX in a secret named `WINDOWS_SIGNING_PFX_BASE64`
  and its password in `WINDOWS_SIGNING_PFX_PASSWORD` (names only — do not add
  the secrets here).
- Decode the PFX into a temporary file in CI and sign `mobilis.exe` with
  `signtool sign /f <pfx> /p <password> /tr <RFC3161 timestamp URL> /fd SHA256`,
  and sign the generated `MOBILIS-setup-<version>.exe` the same way. Ideally
  the setup exe embeds a signed `mobilis.exe` (Inno Setup `SignTool` can do
  this), so both layers carry the publisher identity.
- Remove the temporary PFX in CI and keep the secret values out of logs.

Until that is implemented, document the unsigned status in release notes.
