//! URLs for yt-dlp: parsed (never a regex), only http/https, no credentials, bounded in
//! length and number. What goes on is the parser's own form of the URL – it always starts
//! with `http://` or `https://`, so it can never be read as an option, whatever was typed.
//! Taken from Files and Folders (`url_download/urls.rs`, design 078).

use serde::Serialize;
use url::Url;

pub const MAX_URL_BYTES: usize = 2048;
/// Rows of the list, and lines taken from the clipboard at once.
pub const MAX_URLS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UrlReason {
    Empty,
    /// Not a URL at all (also: blanks or control characters inside).
    Invalid,
    /// Another scheme than http/https.
    Scheme,
    NoHost,
    /// `https://user:password@…` – a secret would end up in a manifest.
    Credentials,
    TooLong,
    /// A file the user picked is gone, or no plain video file any more (`sources.rs`).
    FileMissing,
}

/// One URL as typed → its normalised form.
pub fn check_one(raw: &str) -> Result<String, UrlReason> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(UrlReason::Empty);
    }
    if raw.len() > MAX_URL_BYTES {
        return Err(UrlReason::TooLong);
    }
    // the parser would silently drop tabs and line breaks
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(UrlReason::Invalid);
    }
    let url = Url::parse(raw).map_err(|_| UrlReason::Invalid)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(UrlReason::Scheme);
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(UrlReason::NoHost);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(UrlReason::Credentials);
    }
    let out = url.as_str();
    if out.len() > MAX_URL_BYTES {
        return Err(UrlReason::TooLong);
    }
    debug_assert!(out.starts_with("http://") || out.starts_with("https://"));
    Ok(out.to_string())
}

/// What "paste from the clipboard" takes over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlLines {
    /// The valid URLs, normalised, without duplicates, in the order of the text.
    pub urls: Vec<String>,
    /// Lines with text that were not taken (no valid URL, a repeat, or beyond the limit).
    pub skipped: usize,
}

/// Every line of `text` that is a valid URL becomes an entry; everything else is only counted.
pub fn parse_lines(text: &str) -> UrlLines {
    let mut out = UrlLines::default();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match check_one(line) {
            Ok(url) if !out.urls.contains(&url) && out.urls.len() < MAX_URLS => out.urls.push(url),
            _ => out.skipped = out.skipped.saturating_add(1),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_parsed_never_matched() {
        for (raw, want) in [
            (
                "https://www.youtube.com/watch?v=nxG2eBmGImE",
                Ok("https://www.youtube.com/watch?v=nxG2eBmGImE"),
            ),
            ("  https://youtu.be/abc  ", Ok("https://youtu.be/abc")),
            ("HTTP://Example.COM", Ok("http://example.com/")),
            (
                "https://bücher.example/ä",
                Ok("https://xn--bcher-kva.example/%C3%A4"),
            ),
            ("", Err(UrlReason::Empty)),
            ("   ", Err(UrlReason::Empty)),
            ("htps://kaputt", Err(UrlReason::Scheme)),
            ("ftp://example.com/x", Err(UrlReason::Scheme)),
            ("file:///etc/passwd", Err(UrlReason::Scheme)),
            ("javascript:alert(1)", Err(UrlReason::Scheme)),
            ("--exec=rm -rf", Err(UrlReason::Invalid)),
            ("--exec=x", Err(UrlReason::Invalid)),
            ("-o /tmp/x", Err(UrlReason::Invalid)),
            ("https://a b.example/", Err(UrlReason::Invalid)),
            ("https://example.com/\u{0007}", Err(UrlReason::Invalid)),
            ("https://", Err(UrlReason::Invalid)),
            ("https://user:pw@example.com/", Err(UrlReason::Credentials)),
            ("https://user@example.com/", Err(UrlReason::Credentials)),
        ] {
            assert_eq!(check_one(raw).as_deref().map_err(|e| *e), want, "{raw:?}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_BYTES));
        assert_eq!(check_one(&long), Err(UrlReason::TooLong));
    }

    #[test]
    fn what_goes_to_the_program_never_starts_like_an_option() {
        for raw in ["https://example.com/--exec", "http://-x.example/"] {
            if let Ok(url) = check_one(raw) {
                assert!(url.starts_with("http://") || url.starts_with("https://"));
            }
        }
    }

    #[test]
    fn lines_from_the_clipboard() {
        let text = "Liste:\r\nhttps://a.example/1\n\n  https://b.example/2 \nhttps://a.example/1\nftp://x/y\n";
        let l = parse_lines(text);
        assert_eq!(l.urls, ["https://a.example/1", "https://b.example/2"]);
        assert_eq!(l.skipped, 3);
        let many: String = (0..MAX_URLS + 5)
            .map(|i| format!("https://e.example/{i}\n"))
            .collect();
        let l = parse_lines(&many);
        assert_eq!(l.urls.len(), MAX_URLS);
        assert_eq!(l.skipped, 5);
        assert_eq!(parse_lines(""), UrlLines::default());
    }
}
