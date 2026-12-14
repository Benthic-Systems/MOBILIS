//! Query-string parsing with Node's `URLSearchParams` semantics.
//!
//! Keys and values are percent-decoded, `+` decodes to a space, and `get()`
//! returns the *first* value for a key. The ordered `Vec` (rather than a
//! `HashMap`) is what preserves that first-value guarantee.

/// A parsed query string, kept as an ordered list of `(key, value)` pairs.
#[derive(Debug, Clone, Default)]
pub struct Query(Vec<(String, String)>);

impl Query {
    pub fn parse(query: Option<&str>) -> Self {
        let mut out = Vec::new();
        if let Some(q) = query {
            for pair in q.split('&') {
                if pair.is_empty() {
                    continue;
                }
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                out.push((percent_decode(k), percent_decode(v)));
            }
        }
        Query(out)
    }

    /// First value for `key`, mirroring `URLSearchParams.get()`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// `get(key) ?? ''`.
    pub fn get_str(&self, key: &str) -> String {
        self.get(key).map(str::to_string).unwrap_or_default()
    }

    /// `searchParams.has(key)`. Part of the query API exercised by unit tests,
    /// but not called by the binary itself.
    #[allow(dead_code)]
    pub fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    /// All `(key, value)` pairs in order. Kept for the unit-test query API.
    #[allow(dead_code)]
    pub fn pairs(&self) -> &[(String, String)] {
        &self.0
    }
}

/// Percent-decode with `+` -> space, mirroring `URLSearchParams` / form decoding.
/// A `%` not followed by two hex digits is left as a literal `%`.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => match hex_pair(&bytes[i + 1..i + 3]) {
                Some(b) => {
                    out.push(b);
                    i += 3;
                }
                None => {
                    out.push(b'%');
                    i += 1;
                }
            },
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_pair(bytes: &[u8]) -> Option<u8> {
    if bytes.len() != 2 {
        return None;
    }
    let hi = (bytes[0] as char).to_digit(16)?;
    let lo = (bytes[1] as char).to_digit(16)?;
    Some((hi * 16 + lo) as u8)
}
