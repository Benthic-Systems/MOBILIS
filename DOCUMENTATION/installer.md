# Installing MOBILIS on Windows

MOBILIS is a single-user, offline, native Windows app. Every release (including
release candidates) ships two artifacts: a per-user **installer** and a
**portable ZIP**. Pre-releases are tagged `vX.Y.Z-rc.N` (for example
`v2.0.0-rc.1`) and published as GitHub prereleases; they are not marked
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
2. Double-click it. No administrator prompt appears. The app installs for the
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
It does **not** delete `config.json`, `data\` or `archive\`. Your archive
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
download as from an "unknown publisher".

- **Unsigned builds (no signing secrets configured):** there is no publisher
  identity to verify, so this warning is expected and is not a sign of malware.
  To run one: **More info → Run anyway**. Verify the SHA-256 checksum from
  `SHA256SUMS.txt` against your download first, and only download from the
  official Releases page.
- **Signed builds (maintainer has configured the secrets below):** the
  `mobilis.exe` in every artifact and the `MOBILIS-setup-<version>.exe`
  installer are Authenticode-signed with a SHA-256 digest and an RFC 3161
  timestamp. Windows then shows the certificate's publisher name instead of
  "unknown publisher".

**A fresh certificate still warns.** SmartScreen reputation belongs to the
certificate and grows with the number of signed downloads Windows has seen. It
is not an instant consequence of having a valid signature. A newly issued
certificate, even an EV one, will keep showing *"Windows protected your PC"*
until reputation builds; an EV certificate typically shortens that period, an
OV certificate takes longer. You can confirm the publisher and signature under
**Properties → Digital Signatures** in the meantime, and should always check
`SHA256SUMS.txt`.

Manual signing is the fallback when CI secrets are unavailable; see the
maintainer section at the end of this document.

---

## Maintainer: cutting a pre-release (rc) first

Stable releases are promoted only after at least one release candidate. The
`Release` workflow builds and publishes the artifacts when a `v*` tag is
pushed; it never creates the tag itself.

1. **Version**. Bump `[package].version` in `Cargo.toml` to the full version
   including the suffix, e.g. `2.0.0-rc.1`. Do not strip `-rc.1` anywhere;
   it flows into `AppVersion`, `MOBILIS-setup-2.0.0-rc.1.exe` and
   `mobilis-2.0.0-rc.1-portable.zip`. (The parent/maintainer owns this edit.)
2. **Changelog**. Add the matching `## [2.0.0-rc.1]` entry to `CHANGELOG.md`.
3. **Commit and push** those changes to `main`.
4. **Tag on main**. Run `git tag v2.0.0-rc.1` (the tag must be exactly `v` plus the
   Cargo version), then `git push origin v2.0.0-rc.1`.
5. **Workflow**. It builds `mobilis.exe`, the portable ZIP, the Inno installer
   (Inno Setup 6 installed via `choco install innosetup -y`), and
   `SHA256SUMS.txt`, then uploads all four to the GitHub Release. `rc` tags are
   published with `prerelease: true`, so they are not "latest".
6. **Release notes**. Replace or adjust the generated notes with the relevant
   `CHANGELOG.md` entry; state clearly that it is a release candidate and ask
   for testing.
7. **Verify**. Download each artifact, check it against `SHA256SUMS.txt`, and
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

## Maintainer: optional code signing (automatic once configured)

Signing is wired into `.github/workflows/release.yml` as an optional step. It
turns on by itself as soon as both repository secrets are set, and changes
nothing when they are absent. The signing steps are skipped and the
build stays green:

- `WINDOWS_SIGNING_PFX_BASE64` contains the base64 text of the code-signing `.pfx`
  (including its private key).
- `WINDOWS_SIGNING_PFX_PASSWORD` contains the password for that `.pfx`.

Produce the base64 value from a PFX on the machine that holds it, then paste it
into the secret (do not commit it; keep it on one line):

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("C:\path\to\mobilis-signing.pfx")) | Set-Clipboard
```

In CI the workflow decodes the PFX into a temporary file under `RUNNER_TEMP`,
signs `target\release\mobilis.exe` **before** it is staged into the portable ZIP
and before Inno Setup embeds it, then signs `MOBILIS-setup-<version>.exe`, and
deletes the temporary PFX at the end of each signing step. Both signatures use
`signtool` from the Windows SDK (the workflow locates it on the runner):

```
signtool sign /f <pfx> /p <password> /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 <file>
```

The RFC 3161 timestamp server is `http://timestamp.digicert.com`; the timestamp
keeps the signature valid after the certificate expires. DigiCert is an example
here. Any reachable RFC 3161 timestamp authority works.

**Certificate choice:** an **EV** code-signing certificate gives the fastest
SmartScreen reputation build-up (and is stored on hardware); an **OV**
certificate is cheaper but reputation accumulates more slowly. Either way, a
brand-new certificate still triggers *"Windows protected your PC"* until enough
signed downloads have been seen by Windows. Signing is not an instant
exemption. Verify the publisher name and signature in **Properties → Digital
Signatures**, and check `SHA256SUMS.txt`, regardless.

**Manual fallback:** if the secrets cannot be configured (for example, the
certificate lives on an offline token), sign locally after building. Sign the
built exe first, rebuild the installer so it embeds the signed exe, then sign
the installer:

```powershell
signtool sign /f C:\path\to\mobilis-signing.pfx /p "<password>" /fd SHA256 `
  /tr http://timestamp.digicert.com /td SHA256 target\release\mobilis.exe
# Rebuild the installer with ISCC so it embeds the signed exe, then:
signtool sign /f C:\path\to\mobilis-signing.pfx /p "<password>" /fd SHA256 `
  /tr http://timestamp.digicert.com /td SHA256 MOBILIS-setup-<version>.exe
```

Regenerate `SHA256SUMS.txt` after signing, and keep the PFX and password out of
the repository. Until secrets are configured, keep documenting the unsigned
status in release notes.
