; ---------------------------------------------------------------------------
; MOBILIS - per-user Windows installer (Inno Setup 6)
; ---------------------------------------------------------------------------
;
; DESIGN DECISION (do not "fix" by switching to Program Files):
;   MOBILIS finds its app root by walking up from the executable looking for
;   config.json, and writes config.json, data\ and archive\ next to that root
;   (see src/paths.rs). Installing under Program Files would put writable user
;   data in a protected, per-machine location. We therefore install per-user,
;   with no admin rights, under %LOCALAPPDATA%\Programs\MOBILIS.
;
; DATA PRESERVATION:
;   The installer only ever writes mobilis.exe (and mobilis.ico when present).
;   config.json, data\ and archive\ are created by the app at runtime and are
;   not tracked by Inno Setup. There is deliberately NO [UninstallDelete]
;   section, so an uninstall (or an upgrade) leaves user data in place.
;
; ---------------------------------------------------------------------------

#define MyAppName "MOBILIS"
#define MyAppPublisher "redivonaut"
#define MyAppExeName "mobilis.exe"

; CI passes the FULL Cargo.toml version, including any pre-release suffix:
;   ISCC.exe /DAppVersion=1.0.0-rc.1 packaging\windows\mobilis.iss
; That value flows into AppVersion and OutputBaseFilename unchanged. The
; fallback below is for local experiments only - never ship a build made
; with it.
#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif

; Paths are relative to this script's directory. For local builds, run ISCC
; from packaging\windows; CI passes absolute paths via /D so resolution does
; not depend on the working directory.
#ifndef MyAppExePath
  #define MyAppExePath "..\..\target\release\mobilis.exe"
#endif
#ifndef IconFile
  #define IconFile "..\..\assets\branding\icon\mobilis.ico"
#endif

; The branding icon is optional: a missing icon must never break the build.
#if FileExists(IconFile)
  #define UseIcon 1
#endif

[Setup]
; Stable GUID: never change it, or upgrades become side-by-side installs.
AppId={{FCAA9377-DD2F-47C4-90A3-1C9F5D1E9DB1}
AppName={#MyAppName}
AppVersion={#AppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://github.com/redivonaut/MOBILIS
AppSupportURL=https://github.com/redivonaut/MOBILIS/issues
AppUpdatesURL=https://github.com/redivonaut/MOBILIS/releases
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
; Per-user, no UAC prompt. Do not change to admin: see header comment.
PrivilegesRequired=lowest
; Keep the data location stable so upgrades always land on the same directory.
DisableDirPage=yes
OutputBaseFilename={#MyAppName}-setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#MyAppName} {#AppVersion}
UninstallDisplayIcon={app}\{#MyAppExeName}
; No VersionInfoVersion: it must be numeric and cannot hold an -rc suffix.
; The full Cargo version (including pre-release) lives in AppVersion and in
; the output filename instead.

[Tasks]
Name: desktopicon; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"

[Files]
Source: "{#MyAppExePath}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
#ifdef UseIcon
Source: "{#IconFile}"; DestDir: "{app}"; DestName: "mobilis.ico"; Flags: ignoreversion
#endif
; Intentionally no config.json / data\ / archive\ entries: those belong to the
; user and are created at runtime. See the header comment.

[Icons]
#ifdef UseIcon
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\mobilis.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\mobilis.ico"; Tasks: desktopicon
#else
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
#endif

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

; ---------------------------------------------------------------------------
; Intentionally NO [UninstallDelete] section.
; Inno Setup only removes files it installed. User data (config.json, data\,
; archive\) is created by the app, never listed above, and therefore survives
; uninstalls and upgrades. No [Code] section is needed to enforce this.
; ---------------------------------------------------------------------------
