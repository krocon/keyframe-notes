//! URLs for yt-dlp: parsed (never a regex), only http/https, no credentials, bounded in
//! length and number. What goes on is the parser's own form of the URL – it always starts
//! with `http://` or `https://`, so it can never be read as an option, whatever was typed.
//! Taken from Files and Folders (`url_download/urls.rs`, design 078).

use crate::{target, text};
use serde::{Deserialize, Serialize};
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
    take(text.lines())
}

fn take<'a>(lines: impl Iterator<Item = &'a str>) -> UrlLines {
    let mut out = UrlLines::default();
    for line in lines.map(str::trim).filter(|l| !l.is_empty()) {
        match check_one(line) {
            Ok(url) if !out.urls.contains(&url) && out.urls.len() < MAX_URLS => out.urls.push(url),
            _ => out.skipped = out.skipped.saturating_add(1),
        }
    }
    out
}

/// What a drop on the window may weigh, all parts together (design 007).
pub const MAX_DROP_BYTES: usize = 256 * 1024;
/// Links one drop becomes at most – more than anyone drags by hand, far less than the list
/// holds: the page a link is dragged from decides how many lines the drag carries.
pub const MAX_DROP_LINKS: usize = 20;
/// Addresses with a title that the window may send along with one drop.
pub const MAX_NAMED: usize = 50;
/// A title taken from a drag, in characters.
const MAX_TITLE_CHARS: usize = 300;

/// What a drag from a browser carried, as the window read it. Every part is text from some
/// web page: nothing in here is trusted, and nothing in here ever names a file.
/// Keep in sync: `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DropInput {
    /// `text/uri-list` as it came.
    pub uri_list: String,
    /// `text/plain` as it came.
    pub plain: String,
    /// Addresses the window found with a title next to them (`text/x-moz-url`, the anchors
    /// of `text/html`).
    pub named: Vec<NamedLink>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NamedLink {
    pub url: String,
    pub title: String,
}

/// One link of a drop: the URL in the parser's form, and what could be guessed about it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedLink {
    pub url: String,
    /// The title the drag carried for this URL, as one harmless line; empty when none held up.
    pub title: String,
    /// A target name from the title; empty when there is no title.
    pub suggested_name: String,
}

/// What a drop becomes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedLinks {
    /// The valid URLs, normalised, without duplicates, in the order of the drag.
    pub links: Vec<DroppedLink>,
    /// Lines that were not taken (no valid URL, a repeat, or beyond the limit).
    pub skipped: usize,
}

/// The links of a drop, without the network and without the disk. `None` when the drop is
/// more than anyone drags by hand (`MAX_DROP_BYTES`, `MAX_NAMED`).
pub fn parse_dropped(input: &DropInput) -> Option<DroppedLinks> {
    let named_bytes: usize = input
        .named
        .iter()
        .map(|n| n.url.len().saturating_add(n.title.len()))
        .fold(0, usize::saturating_add);
    let bytes = input
        .uri_list
        .len()
        .saturating_add(input.plain.len())
        .saturating_add(named_bytes);
    if bytes > MAX_DROP_BYTES || input.named.len() > MAX_NAMED {
        return None;
    }
    // RFC 2483: one URL per line, a line that starts with `#` is a comment
    let list = take(
        input
            .uri_list
            .lines()
            .filter(|l| !l.trim_start().starts_with('#')),
    );
    let mut found = if list.urls.is_empty() {
        // a URL somebody marked and dragged as text. What the list refused was the same
        // thing under another type: it is counted once
        let plain = parse_lines(&input.plain);
        UrlLines {
            urls: plain.urls,
            skipped: if list.skipped > 0 {
                list.skipped
            } else {
                plain.skipped
            },
        }
    } else {
        list
    };
    if found.urls.len() > MAX_DROP_LINKS {
        found.skipped = found
            .skipped
            .saturating_add(found.urls.len() - MAX_DROP_LINKS);
        found.urls.truncate(MAX_DROP_LINKS);
    }
    let titles: Vec<(String, String, String)> = input
        .named
        .iter()
        .filter_map(|n| {
            let url = check_one(&n.url).ok()?;
            let (title, name) = drop_title(&n.title)?;
            Some((url, title, name))
        })
        .collect();
    let links = found
        .urls
        .into_iter()
        .map(|url| {
            let (title, suggested_name) = titles
                .iter()
                .find(|(of, _, _)| *of == url)
                .map(|(_, title, name)| (title.clone(), name.clone()))
                .unwrap_or_default();
            DroppedLink {
                url,
                title,
                suggested_name,
            }
        })
        .collect();
    Some(DroppedLinks {
        links,
        skipped: found.skipped,
    })
}

/// What a drag calls the title of a link → the title as one harmless line and a target name
/// from it. `None` for what is no title: nothing, an address as its own link text, the
/// duration on a thumbnail (no letter in it), or a text no target name can be made of.
fn drop_title(raw: &str) -> Option<(String, String)> {
    let title = text::clean_line(raw, MAX_TITLE_CHARS);
    if title.is_empty() || is_address(&title) || !title.chars().any(char::is_alphabetic) {
        return None;
    }
    let name = target::suggest_name(&title);
    (!name.is_empty()).then_some((title, name))
}

/// The text is an address, with or without its scheme (`youtube.com/watch?v=…`).
fn is_address(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = text.to_lowercase();
    if lower.contains("://") || lower.starts_with("www.") {
        return true;
    }
    lower.contains('/')
        && Url::parse(&format!("https://{lower}"))
            .ok()
            .and_then(|u| u.host_str().map(|h| h.contains('.')))
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drop_of(uri_list: &str, plain: &str, named: &[(&str, &str)]) -> DropInput {
        DropInput {
            uri_list: uri_list.to_string(),
            plain: plain.to_string(),
            named: named
                .iter()
                .map(|(url, title)| NamedLink {
                    url: (*url).to_string(),
                    title: (*title).to_string(),
                })
                .collect(),
        }
    }

    fn link(url: &str, title: &str, name: &str) -> DroppedLink {
        DroppedLink {
            url: url.to_string(),
            title: title.to_string(),
            suggested_name: name.to_string(),
        }
    }

    #[test]
    fn a_link_dragged_from_a_browser_becomes_a_row_with_a_guessed_name() {
        // Safari, the title link of a video (measured, design 007 M3)
        let url = "https://www.youtube.com/watch?v=abc&list=WL&index=1&t=12s&pp=iAQB";
        let d = parse_dropped(&drop_of(
            url,
            url,
            &[(
                url,
                "Unser Haus in 3D - erstellt mit Claude Code (bessere Fassung)",
            )],
        ))
        .unwrap();
        assert_eq!(
            d.links,
            [link(
                url,
                "Unser Haus in 3D - erstellt mit Claude Code (bessere Fassung)",
                "unser-haus-in-3d-erstellt-mit-claude-code-bessere-fassung"
            )]
        );
        assert_eq!(d.skipped, 0);
        // Safari, the address bar: the URL and nothing else
        let d = parse_dropped(&drop_of(url, url, &[])).unwrap();
        assert_eq!(d.links, [link(url, "", "")]);
    }

    #[test]
    fn the_uri_list_is_read_like_a_uri_list() {
        let list = "# Lesezeichen\r\nhttps://a.example/1\r\n#https://not.example/\r\n  https://b.example/2 \r\n\r\nhttps://a.example/1\r\nkein link\r\n";
        let d = parse_dropped(&drop_of(list, "https://plain.example/", &[])).unwrap();
        assert_eq!(
            d.links,
            [
                link("https://a.example/1", "", ""),
                link("https://b.example/2", "", "")
            ]
        );
        // a repeat and a line that is no URL; comments do not count
        assert_eq!(d.skipped, 2);
    }

    #[test]
    fn one_drop_cannot_fill_the_list() {
        // a page decides how many lines the drag of one link carries (review 007 #1)
        let many: String = (0..MAX_DROP_LINKS + 3)
            .map(|i| format!("https://e.example/{i}\r\n"))
            .collect();
        for input in [drop_of(&many, "", &[]), drop_of("", &many, &[])] {
            let d = parse_dropped(&input).unwrap();
            assert_eq!(d.links.len(), MAX_DROP_LINKS);
            assert_eq!(
                d.links[MAX_DROP_LINKS - 1].url,
                format!("https://e.example/{}", MAX_DROP_LINKS - 1)
            );
            assert_eq!(d.skipped, 3);
        }
        // the clipboard is a text the user chose: it keeps its limit
        assert_eq!(parse_lines(&many).urls.len(), MAX_DROP_LINKS + 3);
    }

    #[test]
    fn plain_text_only_stands_in_when_the_uri_list_gave_nothing() {
        // a URL somebody marked and dragged as text
        let d = parse_dropped(&drop_of("", "  https://a.example/x \n", &[])).unwrap();
        assert_eq!(d.links, [link("https://a.example/x", "", "")]);
        // text that only mentions a URL is not a link
        let d = parse_dropped(&drop_of("", "siehe https://a.example/x\nund mehr", &[])).unwrap();
        assert_eq!(d.links, []);
        assert_eq!(d.skipped, 2);
        // the list wins, the text is not read on top of it
        let d = parse_dropped(&drop_of("https://a.example/", "https://b.example/", &[])).unwrap();
        assert_eq!(d.links, [link("https://a.example/", "", "")]);
        // what the list refused is counted once, not once per type
        let d = parse_dropped(&drop_of("javascript:alert(1)", "javascript:alert(1)", &[])).unwrap();
        assert_eq!((d.links.len(), d.skipped), (0, 1));
        assert_eq!(
            parse_dropped(&DropInput::default()),
            Some(DroppedLinks::default())
        );
    }

    #[test]
    fn a_drop_never_names_a_file_a_script_or_a_secret() {
        for raw in [
            "file:///Users/someone/video.mp4",
            "/Users/someone/video.mp4",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "ftp://example.com/video.mp4",
            "https://user:pw@example.com/",
            "https://a b.example/",
            "https://example.com/\u{0007}",
            "--exec=x",
        ] {
            for input in [
                drop_of(raw, "", &[]),
                drop_of("", raw, &[]),
                drop_of(raw, raw, &[(raw, "Ein Titel")]),
            ] {
                let d = parse_dropped(&input).unwrap();
                assert_eq!(d.links, [], "{raw:?}");
                assert_eq!(d.skipped, 1, "{raw:?}");
            }
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_BYTES));
        assert_eq!(parse_dropped(&drop_of(&long, "", &[])).unwrap().links, []);
    }

    #[test]
    fn a_title_belongs_to_exactly_its_url() {
        let d = parse_dropped(&drop_of(
            "https://a.example/watch?v=1\nhttps://b.example/2",
            "",
            &[
                ("https://other.example/", "Ein fremder Titel"),
                ("/watch?v=1", "Relativ zählt nicht"),
                // the same URL as the parser writes it
                ("HTTPS://A.example/watch?v=1", "Der erste"),
                ("https://a.example/watch?v=1", "Der zweite"),
            ],
        ))
        .unwrap();
        assert_eq!(
            d.links,
            [
                link("https://a.example/watch?v=1", "Der erste", "der-erste"),
                link("https://b.example/2", "", "")
            ]
        );
        // a title that does not hold up gives way to the next one for the same URL
        let d = parse_dropped(&drop_of(
            "https://a.example/",
            "",
            &[
                ("https://a.example/", "12:34"),
                ("https://a.example/", "Vortrag"),
            ],
        ))
        .unwrap();
        assert_eq!(d.links, [link("https://a.example/", "Vortrag", "vortrag")]);
    }

    #[test]
    fn a_guess_that_is_no_title_is_no_name() {
        let url = "https://www.youtube.com/watch?v=abc";
        for (title, want) in [
            (
                "Mein Vortrag: Ärger mit Größe 👍",
                Some((
                    "Mein Vortrag: Ärger mit Größe 👍",
                    "mein-vortrag-ärger-mit-größe",
                )),
            ),
            (
                "  Zwei\tZeilen\r\n hier  ",
                Some(("Zwei Zeilen hier", "zwei-zeilen-hier")),
            ),
            (
                "Titel\u{202e}gedreht\u{0000}",
                Some(("Titelgedreht", "titelgedreht")),
            ),
            ("", None),
            ("   ", None),
            // the duration that lies on a thumbnail, a counter, punctuation
            ("12:34", None),
            ("1.234.567", None),
            ("… – !!!", None),
            ("👍👍", None),
            // the address as its own link text
            (url, None),
            ("HTTPS://www.youtube.com/watch?v=abc", None),
            ("www.youtube.com/watch?v=abc", None),
            ("youtube.com/watch?v=abc", None),
        ] {
            let d = parse_dropped(&drop_of(url, "", &[(url, title)])).unwrap();
            let got = &d.links[0];
            match want {
                Some((t, n)) => assert_eq!(
                    (got.title.as_str(), got.suggested_name.as_str()),
                    (t, n),
                    "{title:?}"
                ),
                None => assert_eq!(
                    (got.title.as_str(), got.suggested_name.as_str()),
                    ("", ""),
                    "{title:?}"
                ),
            }
            assert_eq!(got.url, url);
        }
        // a very long title is cut, and the name stays a valid target name
        let long = "wort ".repeat(4000);
        let d = parse_dropped(&drop_of(url, "", &[(url, &long)])).unwrap();
        assert!(d.links[0].title.chars().count() <= MAX_TITLE_CHARS + 1);
        assert!(target::check_name(&d.links[0].suggested_name).is_ok());
    }

    #[test]
    fn a_drop_that_is_too_much_is_not_looked_at() {
        let url = "https://a.example/";
        let big = "x".repeat(MAX_DROP_BYTES);
        assert_eq!(
            parse_dropped(&drop_of(&format!("{url}\n{big}"), "", &[])),
            None
        );
        assert_eq!(parse_dropped(&drop_of(url, &big, &[])), None);
        assert_eq!(parse_dropped(&drop_of(url, "", &[(url, &big)])), None);
        assert_eq!(parse_dropped(&drop_of(url, "", &[(&big, "Titel")])), None);
        let pairs = vec![(url, "Titel"); MAX_NAMED + 1];
        assert_eq!(parse_dropped(&drop_of(url, "", &pairs)), None);
        let pairs = vec![(url, "Titel"); MAX_NAMED];
        assert!(parse_dropped(&drop_of(url, "", &pairs)).is_some());
        // exactly at the limit is still a drop
        let fits = "x".repeat(MAX_DROP_BYTES - url.len() - 1);
        assert!(parse_dropped(&drop_of(&format!("{url}\n{fits}"), "", &[])).is_some());
    }

    #[test]
    fn the_window_cannot_send_anything_else_with_a_drop() {
        let ok: DropInput = serde_json::from_str(
            r#"{"uriList":"https://a.example/","plain":"","named":[{"url":"https://a.example/","title":"T"}]}"#,
        )
        .unwrap();
        assert_eq!(ok.named.len(), 1);
        for bad in [
            r#"{"uriList":"","plain":"","named":[],"path":"/etc/passwd"}"#,
            r#"{"uriList":"","plain":"","named":[{"url":"","title":"","file":"x"}]}"#,
            r#"{"uriList":"","plain":""}"#,
        ] {
            assert!(serde_json::from_str::<DropInput>(bad).is_err(), "{bad}");
        }
    }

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
