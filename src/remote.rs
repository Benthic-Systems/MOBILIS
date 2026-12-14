//! Remote helpers for the native window: link resolution (the server.js
//! `resolveLink` port and its scraping helpers) plus SauceNAO reverse search.
//!
//! JS semantics notes:
//! * All string coercion goes through jsutil::js_to_string (`String(x)`), with
//!   js_string_value for the `String(null) === "null"` case.
//! * There is no regex crate here, so server.js's regexes are hand-matched
//!   (scan_meta_tags, has_direct_image_extension, parse_status_path, ...).
//! * reqwest is built without the multipart feature, so the SauceNAO
//!   multipart/form-data body is assembled by hand (build_multipart).

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use url::Url;

use crate::http::AppError;
use crate::jsutil::{js_bool, js_to_string};
use crate::normalize::NormalizedMeta;
use crate::paths::{js_extname, safe_segment};

/// crypto.randomBytes(n).toString('hex').
fn rand_hex(bytes: usize) -> String {
    let s = uuid::Uuid::new_v4().simple().to_string();
    s.chars().take(bytes * 2).collect()
}

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// crypto.createHash('sha256').update(buffer).digest('hex').
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX_DIGITS[(byte >> 4) as usize] as char);
        out.push(HEX_DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/* ------------------------------------------------------------------ */
/* JS value helpers shared by the link resolver                        */
/* ------------------------------------------------------------------ */

/// `String(value)` — identical to js_to_string except for null, which becomes
/// "null" in JS.
fn js_string_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        other => js_to_string(other),
    }
}

/// `path.parse(name).name` — basename minus the extension.
pub(crate) fn file_stem(name: &str) -> String {
    let ext = js_extname(name);
    if ext.is_empty() {
        name.to_string()
    } else {
        name[..name.len() - ext.len()].to_string()
    }
}

/// Rebuild the normalized meta as a plain JSON object so it can feed
/// relativePathFor / makeItem / ensureWikiForItem (server.js passes the
/// normalizeMeta output object straight through).
pub(crate) fn meta_from_normalized(normalized: &NormalizedMeta) -> Value {
    json!({
        "title": normalized.title,
        "fandom": normalized.fandom,
        "artist": normalized.artist,
        "tags": normalized.tags,
        "rating": normalized.rating,
        "favorite": normalized.favorite,
        "note": normalized.note,
        "date": normalized.date,
        "contentRating": normalized.content_rating,
    })
}

/// app_error_message: the `.message` of a thrown error, for per-item error
/// lists (server.js pushes `error.message` into errors[]).
fn app_error_message(error: &AppError) -> String {
    match error {
        AppError::Msg(message) => message.clone(),
    }
}

/* ------------------------------------------------------------------ */
/* Remote fetching + link resolution (server.js L1060-1227)            */
/* ------------------------------------------------------------------ */

const REMOTE_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36 ArtArchive/1.0";
const REMOTE_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8";
const REMOTE_TIMEOUT_SECONDS: u64 = 25;
const MAX_REMOTE_BYTES: u64 = 120 * 1024 * 1024;

fn remote_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .user_agent(REMOTE_UA)
        .timeout(Duration::from_secs(REMOTE_TIMEOUT_SECONDS))
        // Re-validate every redirect target: a public URL must not be able to
        // bounce the request into the loopback/LAN space.
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.stop();
            }
            let url = attempt.url();
            let host = url
                .host_str()
                .unwrap_or("")
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_lowercase();
            let port = url.port_or_known_default().unwrap_or(80);
            if is_private_host(&host) || assert_public_resolution(&host, port).is_err() {
                return attempt.stop();
            }
            attempt.follow()
        }))
        .build()
        .map_err(|error| AppError::Msg(error.to_string()))
}

/// Node maps AbortSignal.timeout aborts to a TimeoutError whose message is
/// "The operation was aborted due to timeout"; everything else surfaces as
/// undici's "fetch failed".
fn remote_error(error: &reqwest::Error) -> AppError {
    if error.is_timeout() {
        AppError::Msg("The operation was aborted due to timeout".to_string())
    } else {
        AppError::Msg("fetch failed".to_string())
    }
}

/// fetchRemote(url) — text mode (server.js L1121-1131), with a streaming size
/// cap so a hostile server cannot exhaust memory.
async fn fetch_remote_text(url: &str) -> Result<String, AppError> {
    const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
    let client = remote_client()?;
    let mut response = client
        .get(url)
        .header(reqwest::header::ACCEPT, REMOTE_ACCEPT)
        .send()
        .await
        .map_err(|error| remote_error(&error))?;
    if !response.status().is_success() {
        return Err(AppError::Msg(format!(
            "Remote site returned HTTP {}",
            response.status().as_u16()
        )));
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| AppError::Msg(error.to_string()))?
    {
        if body.len() + chunk.len() > MAX_TEXT_BYTES {
            return Err(AppError::Msg("Remote response is too large".to_string()));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

pub(crate) struct RemoteBuffer {
    pub(crate) buffer: Vec<u8>,
    pub(crate) mime: String,
}

/// fetchRemote(url, true) — buffer mode (server.js L1132-1137): declared
/// content-length pre-check, empty/oversize guards, lowercased mime without
/// parameters.
pub(crate) async fn fetch_remote_buffer(url: &str) -> Result<RemoteBuffer, AppError> {
    let client = remote_client()?;
    let mut response = client
        .get(url)
        .header(reqwest::header::ACCEPT, REMOTE_ACCEPT)
        .send()
        .await
        .map_err(|error| remote_error(&error))?;
    if !response.status().is_success() {
        return Err(AppError::Msg(format!(
            "Remote site returned HTTP {}",
            response.status().as_u16()
        )));
    }
    let declared: i64 = response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);
    if declared > MAX_REMOTE_BYTES as i64 {
        return Err(AppError::Msg("Remote file is too large".to_string()));
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    // Enforce the cap while streaming, not after the whole body is in memory.
    let mut buffer: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| AppError::Msg(error.to_string()))?
    {
        if buffer.len() as u64 + chunk.len() as u64 > MAX_REMOTE_BYTES {
            return Err(AppError::Msg("Remote file is too large".to_string()));
        }
        buffer.extend_from_slice(&chunk);
    }
    if buffer.is_empty() {
        return Err(AppError::Msg("Remote file is empty".to_string()));
    }
    Ok(RemoteBuffer { buffer, mime })
}

/// assertPublicUrl from server.js L1069-1081.
pub(crate) fn assert_public_url(raw: &Value) -> Result<Url, AppError> {
    let url = Url::parse(js_string_value(raw).trim())
        .map_err(|_| AppError::Msg("That does not look like a valid URL".to_string()))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(AppError::Msg("Only http and https links are supported".to_string()));
    }
    // WHATWG hostname() has no brackets; the url crate may include them.
    let host = url
        .host_str()
        .unwrap_or("")
        .to_lowercase()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    if is_private_host(&host) {
        return Err(AppError::Msg("Local and private addresses are not allowed".to_string()));
    }
    // The string check is not enough: resolve and reject internal answers too
    // (localtest.me, IPv6-mapped loopback, rebinding-style names, ...).
    assert_public_resolution(&host, url.port_or_known_default().unwrap_or(80))?;
    Ok(url)
}

/// True for addresses that are not publicly routable.
fn is_private_ip(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_documentation()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
                || v6
                    .to_ipv4_mapped()
                    .map(|v4| v4.is_loopback() || v4.is_private() || v4.is_link_local())
                    .unwrap_or(false)
        }
    }
}

/// Resolve `host` and reject when any answer is internal. This closes the
/// string-only bypasses; a DNS race between this check and the connection is
/// still possible, but redirects are re-checked by the client policy.
fn assert_public_resolution(host: &str, port: u16) -> Result<(), AppError> {
    use std::net::ToSocketAddrs;
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|_| AppError::Msg(format!("Could not resolve {host}")))?;
    for address in addresses {
        if is_private_ip(address.ip()) {
            return Err(AppError::Msg(
                "Local and private addresses are not allowed".to_string(),
            ));
        }
    }
    Ok(())
}

fn is_private_host(host: &str) -> bool {
    if host == "localhost" || host == "::1" {
        return true;
    }
    if host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    if host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
    {
        return true;
    }
    if let Some(rest) = host.strip_prefix("172.") {
        if let Some(dot) = rest.find('.') {
            let segment = &rest[..dot];
            let bytes = segment.as_bytes();
            let matches = bytes.len() == 2
                && match bytes[0] {
                    b'1' => matches!(bytes[1], b'6'..=b'9'),
                    b'2' => bytes[1].is_ascii_digit(),
                    b'3' => matches!(bytes[1], b'0' | b'1'),
                    _ => false,
                };
            if matches {
                return true;
            }
        }
    }
    false
}

/// Case-insensitive `haystack.find(needle)` starting at byte offset `start`
/// (needles used here are ASCII, so byte indices are always char boundaries).
fn find_ignore_ascii_case(haystack: &str, needle: &str, start: usize) -> Option<usize> {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    for pos in start..=(haystack.len() - needle.len()) {
        if haystack[pos..pos + needle.len()].eq_ignore_ascii_case(needle) {
            return Some(pos);
        }
    }
    None
}

/// `text.replaceAll(from, to)` with case-insensitive matching.
fn replace_ignore_ascii_case(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        match find_ignore_ascii_case(rest, from, 0) {
            Some(pos) => {
                out.push_str(&rest[..pos]);
                out.push_str(to);
                rest = &rest[pos + from.len()..];
            }
            None => {
                out.push_str(rest);
                break;
            }
        }
    }
    out
}

/// decodeEntities from server.js L1083-1088. server.js would throw a
/// RangeError on out-of-range/surrogate code points; dropping those entities
/// keeps imports alive instead (documented divergence).
fn decode_entities(text: &str) -> String {
    let mut s = replace_ignore_ascii_case(text, "&amp;", "&");
    s = replace_ignore_ascii_case(&s, "&quot;", "\"");
    s = replace_ignore_ascii_case(&s, "&#39;", "'");
    s = replace_ignore_ascii_case(&s, "&apos;", "'");
    s = replace_ignore_ascii_case(&s, "&lt;", "<");
    s = replace_ignore_ascii_case(&s, "&gt;", ">");
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' && i + 1 < bytes.len() && bytes[i + 1] == b'#' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 && j < bytes.len() && bytes[j] == b';' {
                if let Ok(code) = s[i + 2..j].parse::<u32>() {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
                i = j + 1;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// htmlMeta from server.js L1090-1099: for each key, prefer a `<meta>` whose
/// property/name attr comes before its content attr (regex A), else one where
/// content comes first (regex B). An empty captured value counts as a miss and
/// the next key is tried.
fn html_meta(html: &str, keys: &[&str]) -> String {
    for key in keys {
        if let Some(hit) = meta_match(html, key) {
            if !hit.is_empty() {
                return decode_entities(&hit).trim().to_string();
            }
        }
    }
    String::new()
}

#[derive(Clone, Copy, PartialEq)]
enum MetaAttrKind {
    Content,
    PropertyOrName,
}

/// `a || b` for the two htmlMeta regexes.
fn meta_match(html: &str, key: &str) -> Option<String> {
    if let Some(value) = scan_meta_tags(html, key, true) {
        return Some(value);
    }
    scan_meta_tags(html, key, false)
}

/// Walk `<meta>` tags in document order; for the first tag matching the
/// pattern, return the captured content value (possibly empty).
fn scan_meta_tags(html: &str, key: &str, attr_first: bool) -> Option<String> {
    let mut search = 0usize;
    while let Some(rel) = find_ignore_ascii_case(html, "<meta", search) {
        let tag_start = rel + "<meta".len();
        let Some(gt) = html[tag_start..].find('>') else { break };
        let tag_end = tag_start + gt;
        let tag = &html[tag_start..tag_end];
        search = tag_end + 1;
        let attrs = scan_meta_attrs(tag);
        if attr_first {
            // key attr first, then a content attr after it (regex A).
            for (i, (kind_i, value_i, _, end_i)) in attrs.iter().enumerate() {
                if *kind_i != MetaAttrKind::PropertyOrName || !value_i.eq_ignore_ascii_case(key) {
                    continue;
                }
                for (kind_j, value_j, start_j, _) in attrs.iter().skip(i + 1) {
                    if *kind_j == MetaAttrKind::Content && *start_j > *end_i {
                        return Some(value_j.clone());
                    }
                }
            }
        } else {
            // content attr first, then the key attr after it (regex B).
            for (i, (kind_i, value_i, _, end_i)) in attrs.iter().enumerate() {
                if *kind_i != MetaAttrKind::Content {
                    continue;
                }
                for (kind_j, value_j, start_j, _) in attrs.iter().skip(i + 1) {
                    if *kind_j == MetaAttrKind::PropertyOrName
                        && value_j.eq_ignore_ascii_case(key)
                        && *start_j > *end_i
                    {
                        return Some(value_i.clone());
                    }
                }
            }
        }
    }
    None
}

/// Collect `(kind, value, value_start, value_after_quote)` for every
/// `content=` / `property=` / `name=` attr inside one `<meta>` tag body.
fn scan_meta_attrs(tag: &str) -> Vec<(MetaAttrKind, String, usize, usize)> {
    let mut out = Vec::new();
    let bytes = tag.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let rest = &tag[pos..];
        let rest_lower = rest.to_ascii_lowercase();
        let mut best: Option<(usize, MetaAttrKind, usize)> = None;
        for (needle, kind) in [
            ("content=", MetaAttrKind::Content),
            ("property=", MetaAttrKind::PropertyOrName),
            ("name=", MetaAttrKind::PropertyOrName),
        ] {
            if let Some(offset) = rest_lower.find(needle) {
                if best.is_none_or(|(best_offset, _, _)| offset < best_offset) {
                    best = Some((offset, kind, needle.len()));
                }
            }
        }
        let Some((offset, kind, needle_len)) = best else { break };
        let value_start = pos + offset + needle_len;
        if value_start < bytes.len() && (bytes[value_start] == b'"' || bytes[value_start] == b'\'') {
            let mut j = value_start + 1;
            while j < bytes.len() && bytes[j] != b'"' && bytes[j] != b'\'' {
                j += 1;
            }
            if j < bytes.len() {
                out.push((kind, tag[value_start + 1..j].to_string(), value_start, j + 1));
                pos = j + 1;
                continue;
            }
        }
        // Malformed attr value: step one byte and keep scanning.
        pos += 1;
    }
    out
}

/// mediaUrlFor from server.js L1101-1107.
pub(crate) fn media_url_for(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut parsed) => {
            if parsed.host_str() == Some("pbs.twimg.com") {
                let has_name = parsed.query_pairs().any(|(key, _)| key == "name");
                if has_name {
                    let mut rebuilt: Vec<(String, String)> = Vec::new();
                    let mut replaced = false;
                    for (key, value) in parsed.query_pairs() {
                        if key == "name" {
                            if !replaced {
                                rebuilt.push((key.into_owned(), "orig".to_string()));
                                replaced = true;
                            }
                        } else {
                            rebuilt.push((key.into_owned(), value.into_owned()));
                        }
                    }
                    parsed.query_pairs_mut().clear();
                    for (key, value) in rebuilt {
                        parsed.query_pairs_mut().append_pair(&key, &value);
                    }
                }
            }
            parsed.to_string()
        }
        Err(_) => url.to_string(),
    }
}

/// parseTweetUrl from server.js L1109-1119.
pub(crate) struct TweetRef {
    handle: String,
    id: String,
    canonical: String,
}

pub(crate) fn parse_tweet_url(url: &Url) -> Option<TweetRef> {
    let lowered = url.host_str().unwrap_or("").to_lowercase();
    let host = lowered.strip_prefix("www.").unwrap_or(&lowered);
    let bases = [
        "twitter.com",
        "x.com",
        "fxtwitter.com",
        "fixupx.com",
        "vxtwitter.com",
        "fixvx.com",
    ];
    let host_ok = bases
        .iter()
        .any(|base| host == *base || host.ends_with(&format!(".{}", base)));
    let pathname = url.path();
    if let Some((segment, id)) = parse_status_path(pathname) {
        if host_ok {
            let decoded = decode_uri_component(&segment);
            let handle = decoded.strip_prefix('@').map(str::to_string).unwrap_or(decoded);
            let canonical = format!("https://x.com/{}/status/{}", handle, id);
            return Some(TweetRef {
                handle,
                id,
                canonical,
            });
        }
    }
    if let Some(id) = parse_short_path(pathname) {
        let canonical = format!("https://x.com/i/web/status/{}", id);
        return Some(TweetRef {
            handle: String::new(),
            id,
            canonical,
        });
    }
    None
}

/// `/^\/([^/]+)\/status(?:es)?\/(\d+)/i`
fn parse_status_path(pathname: &str) -> Option<(String, String)> {
    let rest = pathname.strip_prefix('/')?;
    let (segment, after_segment) = rest.split_once('/')?;
    if segment.is_empty() {
        return None;
    }
    let (word, after_word) = after_segment.split_once('/')?;
    if !word.eq_ignore_ascii_case("status") && !word.eq_ignore_ascii_case("statuses") {
        return None;
    }
    let id: String = after_word.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if id.is_empty() {
        return None;
    }
    Some((segment.to_string(), id))
}

/// `/^\/i\/(?:web|status)\/(\d+)/i` — note: no host restriction in server.js.
fn parse_short_path(pathname: &str) -> Option<String> {
    let rest = pathname.strip_prefix('/')?;
    let (segment, after_segment) = rest.split_once('/')?;
    if !segment.eq_ignore_ascii_case("i") {
        return None;
    }
    let (word, after_word) = after_segment.split_once('/')?;
    if !word.eq_ignore_ascii_case("web") && !word.eq_ignore_ascii_case("status") {
        return None;
    }
    let id: String = after_word.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if id.is_empty() {
        return None;
    }
    Some(id)
}

/// decodeURIComponent (percent-decoding only; malformed sequences are kept
/// literally instead of throwing, and invalid UTF-8 is replaced).
fn decode_uri_component(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(byte) = hex_byte(bytes[i + 1], bytes[i + 2]) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_byte(high: u8, low: u8) -> Option<u8> {
    let high = (high as char).to_digit(16)?;
    let low = (low as char).to_digit(16)?;
    Some((high * 16 + low) as u8)
}

/// encodeURIComponent (the unreserved set only).
fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

pub(crate) struct LinkInfo {
    platform: Value,
    source_url: Value,
    handle: Value,
    author_name: Value,
    text: String,
    posted_at: Value,
    images: Vec<Value>,
    resolver: Value,
}

impl LinkInfo {
    pub(crate) fn platform(&self) -> String {
        js_to_string(&self.platform)
    }

    pub(crate) fn source_url(&self) -> String {
        js_to_string(&self.source_url)
    }

    pub(crate) fn handle(&self) -> String {
        js_to_string(&self.handle)
    }

    pub(crate) fn author_name(&self) -> String {
        js_to_string(&self.author_name)
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Used by the link-info unit tests; the binary reads `posted_at` directly.
    #[allow(dead_code)]
    pub(crate) fn posted_at(&self) -> String {
        js_to_string(&self.posted_at)
    }

    pub(crate) fn images(&self) -> &[Value] {
        &self.images
    }

    pub(crate) fn resolver(&self) -> String {
        js_to_string(&self.resolver)
    }
}

/// resolveLink from server.js L1154-1213.
pub(crate) async fn resolve_link(raw: &Value) -> Result<LinkInfo, AppError> {
    let url = assert_public_url(raw)?;
    if let Some(tweet) = parse_tweet_url(&url) {
        let handle_part = if tweet.handle.is_empty() { "i".to_string() } else { tweet.handle.clone() };
        let api_url = format!(
            "https://api.fxtwitter.com/{}/status/{}",
            encode_uri_component(&handle_part),
            tweet.id
        );
        let mut payload: Option<Value> = None;
        if let Ok(text) = fetch_remote_text(&api_url).await {
            if let Ok(json) = serde_json::from_str::<Value>(&text) {
                let code_ok = json.get("code").and_then(Value::as_i64) == Some(200);
                let tweet_field = json.get("tweet");
                if code_ok && tweet_field.map(js_bool).unwrap_or(false) {
                    payload = tweet_field.cloned();
                }
            }
        }
        if let Some(payload) = payload {
            return Ok(fxtwitter_link_info(&payload, &tweet));
        }
        let scraped = match scrape_page(Url::parse(&tweet.canonical).ok()).await {
            Ok(scraped) => scraped,
            Err(error) => {
                return Err(AppError::Msg(format!(
                    "Could not load that post. {}",
                    app_error_message(&error)
                )));
            }
        };
        return Ok(LinkInfo {
            platform: Value::String("twitter".to_string()),
            source_url: Value::String(tweet.canonical.clone()),
            handle: scraped.handle,
            author_name: scraped.author_name,
            text: scraped.text,
            posted_at: scraped.posted_at,
            images: scraped.images,
            resolver: Value::String("page".to_string()),
        });
    }
    if has_direct_image_extension(&url) {
        let url_string = url.to_string();
        let mut image = Map::new();
        image.insert("url".to_string(), Value::String(url_string.clone()));
        image.insert("kind".to_string(), Value::String("image".to_string()));
        return Ok(LinkInfo {
            platform: Value::String("image".to_string()),
            source_url: Value::String(url_string.clone()),
            handle: Value::String(String::new()),
            author_name: Value::String(String::new()),
            text: String::new(),
            posted_at: Value::String(String::new()),
            images: vec![Value::Object(image)],
            resolver: Value::String("direct".to_string()),
        });
    }
    scrape_page(Some(url)).await
}

async fn scrape_page(url: Option<Url>) -> Result<LinkInfo, AppError> {
    async {
        let url = match url {
            Some(url) => url,
            None => return Err(AppError::Msg("Invalid URL".to_string())),
        };
        let html = fetch_remote_text(url.as_str()).await?;
        let image = html_meta(&html, &["og:image", "twitter:image", "twitter:image:src"]);
        let title = html_meta(&html, &["og:title", "twitter:title", "title"]);
        let creator = {
            let creator = html_meta(&html, &["twitter:creator", "article:author"]);
            creator.strip_prefix('@').map(str::to_string).unwrap_or(creator)
        };
        let description = html_meta(&html, &["og:description", "twitter:description", "description"]);
        let mut images: Vec<Value> = Vec::new();
        if !image.is_empty() && !image.contains("/profile_images/") {
            let mut entry = Map::new();
            entry.insert("url".to_string(), Value::String(media_url_for(&image)));
            entry.insert("kind".to_string(), Value::String("image".to_string()));
            entry.insert("thumb".to_string(), Value::String(image));
            images.push(Value::Object(entry));
        }
        Ok(LinkInfo {
            platform: Value::String("web".to_string()),
            source_url: Value::String(url.to_string()),
            handle: Value::String(creator),
            author_name: Value::String(String::new()),
            text: if !description.is_empty() {
                description
            } else if !title.is_empty() {
                title
            } else {
                String::new()
            },
            posted_at: Value::String(String::new()),
            images,
            resolver: Value::String("page".to_string()),
        })
    }
    .await
}

/// fxtwitter payload branch of resolveLink (server.js L1166-1196).
pub(crate) fn fxtwitter_link_info(payload: &Value, tweet: &TweetRef) -> LinkInfo {
    let media = payload.get("media").filter(|value| js_bool(value)).cloned().unwrap_or(Value::Object(Map::new()));
    let mut entries: Vec<Value> = Vec::new();
    for source in ["photos", "all"] {
        let list = match media.get(source) {
            Some(value) if js_bool(value) => value,
            _ => continue,
        };
        let items = match list.as_array() {
            Some(items) => items,
            None => continue,
        };
        for item in items {
            if !js_bool(item) {
                continue;
            }
            let item_url = item.get("url");
            if !item_url.map(js_bool).unwrap_or(false) {
                continue;
            }
            let item_type = item.get("type").and_then(Value::as_str);
            if item_type != Some("photo") && item_type != Some("gif") {
                continue;
            }
            let mut entry = Map::new();
            entry.insert(
                "url".to_string(),
                Value::String(media_url_for(&js_string_value(item_url.unwrap()))),
            );
            entry.insert("kind".to_string(), Value::String("image".to_string()));
            entry.insert("thumb".to_string(), item_url.cloned().unwrap());
            if let Some(width) = item.get("width") {
                entry.insert("width".to_string(), width.clone());
            }
            if let Some(height) = item.get("height") {
                entry.insert("height".to_string(), height.clone());
            }
            let alt = item
                .get("altText")
                .filter(|value| js_bool(value))
                .cloned()
                .unwrap_or(Value::String(String::new()));
            entry.insert("alt".to_string(), alt);
            entries.push(Value::Object(entry));
        }
    }
    let videos = match media.get("videos") {
        Some(value) if js_bool(value) => value,
        _ => &Value::Null,
    };
    if let Some(items) = videos.as_array() {
        for item in items {
            if !js_bool(item) {
                continue;
            }
            let item_url = match item.get("url") {
                Some(value) if js_bool(value) => value,
                _ => continue,
            };
            let formats = match item.get("formats") {
                Some(value) if js_bool(value) => value,
                _ => &Value::Null,
            };
            let best = formats.as_array().and_then(|formats| {
                formats
                    .iter()
                    .find(|format| {
                        format.get("container").and_then(Value::as_str) == Some("mp4")
                            && format.get("url").map(js_bool).unwrap_or(false)
                    })
                    .or_else(|| formats.first())
            });
            let url = best
                .and_then(|format| format.get("url"))
                .filter(|value| js_bool(value))
                .cloned()
                .or_else(|| Some(item_url.clone()))
                .unwrap_or(Value::Null);
            let thumb = item
                .get("thumbnail_url")
                .filter(|value| js_bool(value))
                .cloned()
                .unwrap_or(Value::String(String::new()));
            let mut entry = Map::new();
            entry.insert("url".to_string(), url);
            entry.insert("kind".to_string(), Value::String("video".to_string()));
            entry.insert("thumb".to_string(), thumb);
            if let Some(width) = item.get("width") {
                entry.insert("width".to_string(), width.clone());
            }
            if let Some(height) = item.get("height") {
                entry.insert("height".to_string(), height.clone());
            }
            entry.insert("alt".to_string(), Value::String(String::new()));
            entries.push(Value::Object(entry));
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut all: Vec<Value> = Vec::new();
    for entry in entries {
        let key = js_to_string(entry.get("url").unwrap_or(&Value::Null));
        if seen.insert(key) {
            all.push(entry);
        }
    }
    let handle = payload
        .get("author")
        .and_then(|author| author.get("screen_name"))
        .filter(|value| js_bool(value))
        .cloned()
        .unwrap_or_else(|| {
            if !tweet.handle.is_empty() {
                Value::String(tweet.handle.clone())
            } else {
                Value::String(String::new())
            }
        });
    let author_name = payload
        .get("author")
        .and_then(|author| author.get("name"))
        .filter(|value| js_bool(value))
        .cloned()
        .unwrap_or(Value::String(String::new()));
    let text = js_to_string(
        payload
            .get("text")
            .filter(|value| js_bool(value))
            .unwrap_or(&Value::Null),
    );
    let posted_at = payload
        .get("created_at")
        .filter(|value| js_bool(value))
        .cloned()
        .unwrap_or(Value::String(String::new()));
    LinkInfo {
        platform: Value::String("twitter".to_string()),
        source_url: Value::String(tweet.canonical.clone()),
        handle,
        author_name,
        text,
        posted_at,
        images: all,
        resolver: Value::String("fxtwitter".to_string()),
    }
}

/// `/\.(png|jpe?g|gif|webp|bmp|avif)(?:[?#]|$)/i` against pathname + search
/// (server.js L1205).
fn has_direct_image_extension(url: &Url) -> bool {
    let mut combined = url.path().to_string();
    let whole = url.as_str();
    if let Some(query_start) = whole.find('?') {
        let tail = &whole[query_start..];
        let search = match tail.find('#') {
            Some(hash) => &tail[..hash],
            None => tail,
        };
        combined.push_str(search);
    }
    let lower = combined.to_ascii_lowercase();
    for extension in ["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif"] {
        let needle = format!(".{}", extension);
        let mut start = 0usize;
        while let Some(offset) = lower[start..].find(&needle) {
            let index = start + offset;
            let after = index + needle.len();
            if after >= lower.len() || matches!(lower.as_bytes()[after], b'?' | b'#') {
                return true;
            }
            start = index + 1;
        }
    }
    false
}

const EXT_BY_MIME: [(&str, &str); 10] = [
    ("image/jpeg", ".jpg"),
    ("image/png", ".png"),
    ("image/gif", ".gif"),
    ("image/webp", ".webp"),
    ("image/avif", ".avif"),
    ("image/bmp", ".bmp"),
    ("video/mp4", ".mp4"),
    ("video/webm", ".webm"),
    ("video/quicktime", ".mov"),
    ("video/x-matroska", ".mkv"),
];

/// fileNameForRemote from server.js L1215-1227.
fn file_name_for_remote(image: &Value) -> String {
    let is_video = image.get("kind").and_then(Value::as_str) == Some("video");
    let mut name = if is_video { "video" } else { "image" }.to_string();
    if let Ok(parsed) = Url::parse(&js_string_value(image.get("url").unwrap_or(&Value::Null))) {
        let last = parsed
            .path()
            .rsplit('/')
            .find(|segment| !segment.is_empty())
            .unwrap_or("");
        let last = decode_uri_component(last);
        if !last.is_empty() {
            name = last;
        }
        let format = parsed
            .query_pairs()
            .find(|(key, _)| key == "format")
            .map(|(_, value)| value.into_owned());
        if let Some(format) = format {
            if !format.is_empty() && js_extname(&name).is_empty() {
                let cleaned: String = format
                    .to_lowercase()
                    .chars()
                    .filter(|ch| ch.is_ascii_alphanumeric())
                    .collect();
                name.push('.');
                name.push_str(&cleaned);
            }
        }
    }
    if js_extname(&name).is_empty() {
        let mime = match image.get("mime") {
            Some(value) if js_bool(value) => js_to_string(value),
            _ => String::new(),
        };
        let extension = EXT_BY_MIME
            .iter()
            .find(|(candidate, _)| *candidate == mime)
            .map(|(_, ext)| *ext)
            .unwrap_or(if is_video { ".mp4" } else { ".jpg" });
        name.push_str(extension);
    }
    if utf16_len(&name) > 80 {
        name = js_tail_slice(&name, 80).to_string();
    }
    safe_segment(&name, if is_video { "video.mp4" } else { "image.jpg" })
}

fn utf16_len(s: &str) -> usize {
    s.chars().map(|ch| if ch as u32 > 0xFFFF { 2 } else { 1 }).sum()
}

/// `s.slice(-n)` in UTF-16 code units without splitting a surrogate pair
/// (same convention as jsutil::js_slice, which only cuts from the front).
fn js_tail_slice(s: &str, n: usize) -> &str {
    let total: usize = s.chars().map(|ch| if ch as u32 > 0xFFFF { 2 } else { 1 }).sum();
    if total <= n {
        return s;
    }
    let mut units_before = 0usize;
    for (idx, ch) in s.char_indices() {
        if total - units_before <= n {
            return &s[idx..];
        }
        units_before += if ch as u32 > 0xFFFF { 2 } else { 1 };
    }
    s
}

/* ------------------------------------------------------------------ */
/* Native link helpers                                                 */
/* ------------------------------------------------------------------ */

/// Resolve a URL for the native window through the same pipeline the browser
/// dashboard used (`POST /api/link/preview`), without going through HTTP.
pub(crate) async fn resolve_link_url(url: &str) -> Result<LinkInfo, String> {
    resolve_link(&Value::String(url.to_string()))
        .await
        .map_err(|error| app_error_message(&error))
}

/// Download one selected image from a resolved link and suggest a filename
/// (same public-URL guard, size limits and naming as `/api/link-import`).
pub(crate) async fn fetch_link_image(url: &str) -> Result<(Vec<u8>, String), String> {
    let url_value = Value::String(url.to_string());
    assert_public_url(&url_value).map_err(|error| app_error_message(&error))?;
    let remote = fetch_remote_buffer(url)
        .await
        .map_err(|error| app_error_message(&error))?;
    let mut image = Map::new();
    image.insert("url".to_string(), url_value);
    image.insert("mime".to_string(), Value::String(remote.mime));
    let filename = file_name_for_remote(&Value::Object(image));
    Ok((remote.buffer, filename))
}

/* ------------------------------------------------------------------ */
/* SauceNAO reverse search                                             */
/* ------------------------------------------------------------------ */

/// Reverse-image search for the native window: the same SauceNAO request the
/// browser dashboard used, returning the raw upstream JSON to shape in the UI.
pub(crate) async fn saucenao_lookup(
    file: &Path,
    filename: &str,
    mime: &str,
    api_key: &str,
) -> Result<Value, String> {
    let bytes = std::fs::read(file).map_err(|error| error.to_string())?;
    let boundary = format!("----MOBILIS{}", rand_hex(8));
    let mut parts: Vec<MultipartPart> = vec![
        MultipartPart::File {
            name: "file".to_string(),
            filename: filename.to_string(),
            mime: if mime.is_empty() {
                "image/jpeg".to_string()
            } else {
                mime.to_string()
            },
            bytes,
        },
        MultipartPart::Text {
            name: "output_type".to_string(),
            value: "2".to_string(),
        },
        MultipartPart::Text {
            name: "numres".to_string(),
            value: "6".to_string(),
        },
    ];
    if !api_key.is_empty() {
        parts.push(MultipartPart::Text {
            name: "api_key".to_string(),
            value: api_key.to_string(),
        });
    }
    let payload = build_multipart(&boundary, &parts);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .post("https://saucenao.com/search.php")
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(payload)
        .send()
        .await
        .map_err(|error| app_error_message(&saucenao_error(&error)))?;
    let upstream_ok = response.status().is_success();
    let upstream_status = response.status().as_u16();
    let text = response
        .text()
        .await
        .map_err(|error| app_error_message(&saucenao_error(&error)))?;
    serde_json::from_str(&text).map_err(|_| {
        if upstream_ok {
            "SauceNAO returned an unexpected response.".to_string()
        } else {
            format!("SauceNAO request failed (HTTP {upstream_status}).")
        }
    })
}

/// Node maps AbortController timeouts to "SauceNAO did not respond within 30
/// seconds."; other fetch failures surface as undici's "fetch failed".
fn saucenao_error(error: &reqwest::Error) -> AppError {
    if error.is_timeout() {
        AppError::Msg("SauceNAO did not respond within 30 seconds.".to_string())
    } else {
        AppError::Msg("fetch failed".to_string())
    }
}

enum MultipartPart {
    Text { name: String, value: String },
    File { name: String, filename: String, mime: String, bytes: Vec<u8> },
}

/// Hand-rolled multipart/form-data: reqwest is built without the multipart
/// feature, and undici's FormData writes text fields without a Content-Type
/// header while file parts carry one (from the Blob type) — this mirrors that
/// layout exactly.
fn build_multipart(boundary: &str, parts: &[MultipartPart]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    for part in parts {
        body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
        match part {
            MultipartPart::Text { name, value } => {
                body.extend_from_slice(
                    format!("Content-Disposition: form-data; name=\"{}\"\r\n\r\n", name).as_bytes(),
                );
                body.extend_from_slice(value.as_bytes());
                body.extend_from_slice(b"\r\n");
            }
            MultipartPart::File {
                name,
                filename,
                mime,
                bytes,
            } => {
                body.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\n",
                        name, filename
                    )
                    .as_bytes(),
                );
                body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", mime).as_bytes());
                body.extend_from_slice(bytes);
                body.extend_from_slice(b"\r\n");
            }
        }
    }
    body.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    body
}