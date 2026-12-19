# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| 1.0.x (latest release) | ✅ |
| < 1.0 | ❌ |

Only the latest released version receives security fixes. Please update before
reporting an issue that may already be fixed.

## Reporting a vulnerability

Please **do not** open a public GitHub issue for a security problem.

Use the **Security** tab of this repository → **Report a vulnerability** to
open a private GitHub Security Advisory. Include:

- affected MOBILIS version and platform (MOBILIS is now a native-only desktop app);
- steps to reproduce, the expected and actual result;
- any relevant logs (please redact personal archive paths, tags and media).

You should get an acknowledgement within a few days. We will coordinate a fix
and a public release with you before disclosing details.

## Scope and threat model

MOBILIS is a **single-user, local-first** native desktop app. There is no
account, no cloud service and no authentication. As of 2026-12-14 the server
mode (`--server`), its HTTP API and the Danbooru-compatible API have been
removed: the native egui window is the only mode. **There is no listening port
and no HTTP API to attack.** Reports that assume a network listener, an
authenticated multi-user server, or an exposed dashboard are out of scope.

The relevant attack surface is the data and content the app ingests locally:

- **Untrusted imported media and metadata** include image and video files added to the
  archive, backup/export files imported back in, and their tags, titles, notes
  and other metadata (i.e. parsing malformed or hostile files).
- **The archive's stored paths** include `item.path`, `sourcePath` and other stored
  paths must be resolved safely under the archive root and never trusted as
  absolute paths or as paths outside that root.
- **Outbound requests** include the optional **Link** and **URL** imports
  (fetching a public post/image or a URL you provide) and SauceNAO reverse-image
  search ("Find source"). MOBILIS sends these requests to third parties and exposes
  no service for them.

In scope: vulnerabilities in MOBILIS itself, its handling of the untrusted
content and stored paths above, its outbound request handling, its on-disk data
handling, and the released Windows binary. Out of scope: third-party services
and tools the app can optionally call (X/Twitter, the FxTwitter resolver,
SauceNAO, gallery-dl / yt-dlp, ffmpeg), and issues that require a server or HTTP
listener that no longer exists.

## Data leaving your machine

Your archive, metadata and settings stay local. **Nothing is uploaded from the
archive except** the optional **Link** import (fetching a public post/image),
the optional **URL** import (downloading from a URL you provide) and SauceNAO
reverse-image search ("Find source", which asks for confirmation first).
Video thumbnails use a locally installed ffmpeg. If your report involves one
of these paths, please say which feature was used.
