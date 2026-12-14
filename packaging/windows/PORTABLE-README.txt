MOBILIS - portable build
========================

This ZIP contains mobilis.exe only. No installation, no admin rights required.

1. Extract the ZIP anywhere you can write to (for example a folder in your
   Documents, or a USB drive).
2. Double-click mobilis.exe to open the app.

Do NOT place mobilis.exe in "C:\Program Files": MOBILIS keeps its settings and
archive next to the executable, and Program Files is not writable by normal
users.

Where your data lives
---------------------
On first run MOBILIS creates, next to mobilis.exe:

  config.json    settings
  data\          metadata, backups, thumbnails, fingerprints
  archive\       your media files (default layout)

Keep these together with the exe. Copy the whole folder to move or back up
MOBILIS. You can point archiveRoot at an absolute path in config.json if you
want the media stored somewhere else.

Upgrading
---------
Extract the new ZIP over the same folder (or copy the new mobilis.exe over the
old one). config.json, data\ and archive\ are left untouched.

Removing
--------
There is no uninstaller: delete the extracted folder. Copy your archive
somewhere safe first if you want to keep it.

Windows SmartScreen may warn because these builds are not code-signed. See
DOCUMENTATION/installer.md for details.

More information: https://github.com/redivonaut/MOBILIS
