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

- affected MOBILIS version and mode (native desktop app or `--server`);
- steps to reproduce, the expected and actual result;
- any relevant logs (please redact personal archive paths, tags and media).

You should get an acknowledgement within a few days. We will coordinate a fix
and a public release with you before disclosing details.

## Scope and threat model

MOBILIS is a **single-user, local-first** app. There is no account, no cloud
service and no authentication.

- In `--server` mode the HTTP server binds **127.0.0.1** by default. The API
  has **no authentication**: anyone who can reach that port can read and
  modify the archive. It also checks `Host`/`Origin` to guard against
  DNS rebinding and cross-site requests, but that is not a substitute for
  authentication.
- Setting **`MOBILIS_HOST`** deliberately changes the bind address. If you set
  it to `0.0.0.0` or a LAN address, you are exposing an unauthenticated API to
  your network. Do this only on a trusted network, and never on the public
  internet. Reports that assume an authenticated multi-user server are out of
  scope.
- The native desktop window needs no server and no listening port at all.

In scope: vulnerabilities in MOBILIS itself, its on-disk data handling and the
released Windows binary. Out of scope: third-party services and tools the app
can optionally call (X/Twitter, the FxTwitter resolver, SauceNAO, gallery-dl /
yt-dlp, ffmpeg) and issues caused by deliberately exposing the server.

## Data leaving your machine

Your archive, metadata and settings stay local. **Nothing is uploaded from the
archive except** the optional **Link** import (fetching a public post/image),
the optional **URL** import (downloading from a URL you provide) and SauceNAO
reverse-image search ("Find source", which asks for confirmation first).
Video thumbnails use a locally installed ffmpeg. If your report involves one
of these paths, please say which feature was used.
