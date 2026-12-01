//! WebVTT subtitles → segments. Pure, and hostile towards its input: bounded in size,
//! number of cues and line length; tags and entities become plain text.
//!
//! Recognised subtitles of YouTube **roll**: a long cue shows the previous line and below
//! it the new one (with word times as tags), then a cue of 10 ms repeats the finished line.
//! Taken as they are, every line would appear twice. The rule: a line that equals the line
//! given out last is a repeat when its cue is that short, or when it is the upper line of a
//! cue with more lines. A line that is only a note in brackets (`[Musik]`) is dropped.

use super::Segment;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_CUES: usize = 20_000;
pub const MAX_LINE_CHARS: usize = 2000;
/// A cue this short carries no new text in rolling subtitles.
const REPEAT_CUE_MS: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VttError {
    TooLarge,
    /// Does not start with `WEBVTT`.
    NotVtt,
    TooManyCues,
}

/// `hh:mm:ss.mmm` or `mm:ss.mmm` → milliseconds.
fn timestamp(s: &str) -> Option<u64> {
    let (clock, millis) = s.split_once('.')?;
    if millis.len() != 3 || !millis.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parts: Vec<&str> = clock.split(':').collect();
    if !(2..=3).contains(&parts.len())
        || parts
            .iter()
            .any(|p| p.is_empty() || p.len() > 4 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let mut total: u64 = 0;
    for p in &parts {
        total = total * 60 + p.parse::<u64>().ok()?;
    }
    Some(total * 1000 + millis.parse::<u64>().ok()?)
}

/// A timing line (`00:00:17.000 --> 00:00:19.290 align:start position:0%`).
fn timing(line: &str) -> Option<(u64, u64)> {
    let (left, right) = line.split_once("-->")?;
    let start = timestamp(left.trim())?;
    let end = timestamp(right.split_whitespace().next()?)?;
    Some((start, end.max(start)))
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        // direction marks are dropped by the cleaning anyway
        "lrm" | "rlm" => ' ',
        _ => {
            let n = name.strip_prefix('#')?;
            let code = match n.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

/// A payload line as plain text: tags (`<c>`, `<00:00:17.100>`, `<v Name>`) removed,
/// entities decoded, cleaned and bounded.
pub fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(i) = rest.find(['<', '&']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with('<') {
            match tail.find('>') {
                Some(end) => rest = &tail[end + 1..],
                // an unclosed tag: the rest is not text
                None => {
                    rest = "";
                    break;
                }
            }
        } else {
            let decoded = tail[1..]
                .find(';')
                .filter(|&end| end <= 10)
                .and_then(|end| entity(&tail[1..=end]).map(|c| (c, end + 2)));
            match decoded {
                Some((c, used)) => {
                    out.push(c);
                    rest = &tail[used..];
                }
                None => {
                    out.push('&');
                    rest = &tail[1..];
                }
            }
        }
    }
    out.push_str(rest);
    crate::text::clean_line(&out, MAX_LINE_CHARS)
}

/// `[Musik]`, `[Applaus]` – a note, not speech.
fn is_note(line: &str) -> bool {
    line.len() >= 2 && line.starts_with('[') && line.ends_with(']') && !line[1..].contains('[')
}

/// The segments of a WebVTT file.
pub fn parse(bytes: &[u8]) -> Result<Vec<Segment>, VttError> {
    if bytes.len() > MAX_BYTES {
        return Err(VttError::TooLarge);
    }
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if !text.starts_with("WEBVTT") {
        return Err(VttError::NotVtt);
    }
    let mut segments: Vec<Segment> = Vec::new();
    let mut last_line: Option<String> = None;
    let mut cues = 0;
    let mut lines = text.lines().map(|l| l.strip_suffix('\r').unwrap_or(l));
    while let Some(line) = lines.next() {
        let Some((start, end)) = timing(line) else {
            continue;
        };
        cues += 1;
        if cues > MAX_CUES {
            return Err(VttError::TooManyCues);
        }
        // the payload: every line up to the next empty one
        let payload: Vec<String> = lines
            .by_ref()
            .take_while(|l| !l.is_empty())
            .map(plain)
            .filter(|l| !l.is_empty())
            .collect();
        let short = end - start <= REPEAT_CUE_MS;
        let mut said: Vec<&str> = Vec::new();
        for (i, l) in payload.iter().enumerate() {
            let repeat = last_line.as_deref() == Some(l.as_str())
                && (short || (i == 0 && payload.len() > 1));
            if repeat || is_note(l) {
                continue;
            }
            said.push(l);
        }
        if let Some(l) = said.last() {
            last_line = Some((*l).to_string());
        }
        if !said.is_empty() {
            segments.push(Segment {
                start_ms: start,
                end_ms: end,
                text: said.join(" "),
            });
        }
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of a track the author uploaded (test video, 2026-12-01) – the sentences are
    /// our own (design 001 E10).
    const MANUAL: &str = "WEBVTT\nKind: captions\nLanguage: de-DE\n\n\
00:00:16.540 --> 00:00:20.980\nDas ist der erste Satz,\nüber zwei Zeilen verteilt,\n\n\
00:00:21.020 --> 00:00:24.160\nund das der zweite. Ja.\n\n\
00:00:24.200 --> 00:00:28.490\nJa.\n";

    /// The shape of a recognised track: a long cue with the line before and the new line
    /// (word times as tags), then a cue of 10 ms that repeats the finished line.
    const ROLLING: &str = "WEBVTT\nKind: captions\nLanguage: de\n\n\
00:00:00.654 --> 00:00:07.195 align:start position:0%\n \n[musik]\n\n\
00:00:07.195 --> 00:00:07.205 align:start position:0%\n \n \n\n\
00:00:17.000 --> 00:00:19.290 align:start position:0%\n \nErst<00:00:17.100><c> kommt</c><00:00:17.400><c> das</c>\n\n\
00:00:19.290 --> 00:00:19.300 align:start position:0%\nErst kommt das\n \n\n\
00:00:19.300 --> 00:00:20.990 align:start position:0%\nErst kommt das\nund<00:00:19.700><c> dann</c><00:00:20.000><c> jenes.</c>\n\n\
00:00:20.990 --> 00:00:21.000 align:start position:0%\nund dann jenes.\n \n\n\
00:00:21.000 --> 00:00:23.090 align:start position:0%\nund dann jenes.\nUnd<00:00:21.400><c> Schluss.</c>\n";

    fn texts(segments: &[Segment]) -> Vec<&str> {
        segments.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn an_uploaded_track_becomes_one_segment_per_cue() {
        let s = parse(MANUAL.as_bytes()).unwrap();
        assert_eq!(
            texts(&s),
            [
                "Das ist der erste Satz, über zwei Zeilen verteilt,",
                "und das der zweite. Ja.",
                "Ja."
            ],
            "a line said twice in two normal cues stays"
        );
        assert_eq!((s[0].start_ms, s[0].end_ms), (16_540, 20_980));
        assert_eq!(s[2].start_ms, 24_200);
    }

    #[test]
    fn rolling_repeats_are_dropped() {
        let s = parse(ROLLING.as_bytes()).unwrap();
        assert_eq!(
            texts(&s),
            ["Erst kommt das", "und dann jenes.", "Und Schluss."]
        );
        assert_eq!(
            s.iter().map(|x| (x.start_ms, x.end_ms)).collect::<Vec<_>>(),
            [(17_000, 19_290), (19_300, 20_990), (21_000, 23_090)]
        );
    }

    #[test]
    fn line_ends_tags_entities_and_blocks() {
        let vtt = "\u{feff}WEBVTT - Titel\r\n\r\nNOTE ein Kommentar\r\nüber zwei Zeilen\r\n\r\nSTYLE\r\n::cue { color: red }\r\n\r\n\
cue-1\r\n01:02:03.004 --> 01:02:05.000 line:0\r\n<v Anna>Tom &amp; Jerry &lt;3 &#8364;&#x20AC; &nbsp;gut&unbekannt; A&B</v>\r\n\r\n\
00:05.000 --> 00:06.000\r\n<i>kursiv</i> und <b>fett\r\n";
        let s = parse(vtt.as_bytes()).unwrap();
        assert_eq!(
            texts(&s),
            ["Tom & Jerry <3 €€ gut&unbekannt; A&B", "kursiv und fett"]
        );
        assert_eq!(s[0].start_ms, 3_723_004);
        assert_eq!(s[1].start_ms, 5_000);
        assert_eq!(plain("offen <c nie zu"), "offen");
        assert_eq!(plain("a\u{202E}b <00:00:01.000>c"), "ab c");
    }

    #[test]
    fn hostile_input_is_bounded() {
        assert_eq!(parse(b"<html>"), Err(VttError::NotVtt));
        assert_eq!(parse(b""), Err(VttError::NotVtt));
        assert_eq!(parse(&vec![b'W'; MAX_BYTES + 1]), Err(VttError::TooLarge));
        let mut many = String::from("WEBVTT\n\n");
        for i in 0..=MAX_CUES {
            many.push_str(&format!(
                "00:00:{:02}.000 --> 00:00:{:02}.500\nx{i}\n\n",
                i % 60,
                i % 60
            ));
        }
        assert_eq!(parse(many.as_bytes()), Err(VttError::TooManyCues));
        // nonsense times are no cues, a cue that ends before it starts is repaired
        let odd = "WEBVTT\n\n99:99 --> x\nkein Cue\n\n00:00:05.000 --> 00:00:01.000\nText\n\n1:2:3:4.000 --> 00:00:01.000\nnein\n";
        let s = parse(odd.as_bytes()).unwrap();
        assert_eq!(texts(&s), ["Text"]);
        assert_eq!((s[0].start_ms, s[0].end_ms), (5000, 5000));
        let long = format!(
            "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n{}\n",
            "ä".repeat(5000)
        );
        assert_eq!(
            parse(long.as_bytes()).unwrap()[0].text.chars().count(),
            MAX_LINE_CHARS + 1
        );
        // not UTF-8: read with replacement characters, never a panic
        let mut bytes = b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nab".to_vec();
        bytes.extend([0xff, 0xfe, b'\n']);
        assert_eq!(parse(&bytes).unwrap().len(), 1);
    }

    #[test]
    fn notes_in_brackets_are_no_speech() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n[Musik]\n\n00:00:03.000 --> 00:00:04.000\n[Applaus] Danke [alle]\n";
        assert_eq!(
            texts(&parse(vtt.as_bytes()).unwrap()),
            ["[Applaus] Danke [alle]"]
        );
    }
}
