//! `notes.md` – every slide with the text spoken until the next slide – and the numbers of a
//! video (words per minute, standing time …). No AI: the numbers of the remake prompt are
//! counted here, never estimated by a model.

use crate::slides::SlideInfo;
use crate::time::clock;
use crate::transcript::{Segment, Transcript, heading_text};
use serde::Serialize;

/// The pieces a text is dealt out in: every word that has its own time, else the segment.
fn pieces(segments: &[Segment]) -> Vec<(u64, &str)> {
    let mut out = Vec::new();
    for s in segments {
        if s.words.is_empty() {
            out.push((s.start_ms, s.text.as_str()));
        } else {
            out.extend(s.words.iter().map(|w| (w.start_ms, w.text.as_str())));
        }
    }
    out
}

/// The text of the pieces that start in `[from, to)` seconds.
fn text_between(pieces: &[(u64, &str)], from: f64, to: f64) -> String {
    pieces
        .iter()
        .filter(|(start_ms, _)| {
            let start = *start_ms as f64 / 1000.0;
            start >= from && start < to
        })
        .map(|(_, text)| *text)
        .collect::<Vec<_>>()
        .join(" ")
}

/// For every slide the text spoken while its page stands (until the next slide appears);
/// the first entry is the text before the first slide. A segment that knows the time of its
/// words is dealt out word by word – a sentence spoken across a page change is split there.
pub fn texts_per_slide(slides: &[SlideInfo], segments: &[Segment]) -> (String, Vec<String>) {
    let pieces = pieces(segments);
    let segments = &pieces[..];
    let first = slides.first().map_or(f64::INFINITY, |s| s.time);
    let before = text_between(segments, 0.0, first);
    let texts = slides
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let next = slides.get(i + 1).map_or(f64::INFINITY, |n| n.time);
            text_between(segments, s.time, next)
        })
        .collect();
    (before, texts)
}

/// `notes.md`: the picture of each slide (relative path) and its text.
pub fn notes_markdown(
    title: &str,
    slides: &[SlideInfo],
    transcript: Option<&Transcript>,
) -> String {
    let segments: &[Segment] = transcript.map_or(&[], |t| &t.segments);
    let (before, texts) = texts_per_slide(slides, segments);
    let mut out = format!("# {}\n", heading_text(title));
    if !before.is_empty() {
        out.push_str(&format!("\n## 00:00\n\n{before}\n"));
    }
    for (slide, text) in slides.iter().zip(&texts) {
        out.push_str(&format!(
            "\n## {} · {}\n\n![{}](slides/{})\n",
            clock(slide.time),
            slide.n,
            slide.n,
            slide.file
        ));
        if !text.is_empty() {
            out.push_str(&format!("\n{text}\n"));
        }
    }
    out
}

/// The format of a video in numbers. Keep in sync with `Numbers` in
/// `src/app/core/results/results.models.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Numbers {
    pub duration_seconds: f64,
    pub words: usize,
    /// Rounded to one decimal; 0 without a duration.
    pub words_per_minute: f64,
    pub slides: usize,
    /// Rounded to one decimal; 0 without slides.
    pub mean_stand_seconds: f64,
    pub language: Option<String>,
    pub width: u32,
    pub height: u32,
}

fn round1(v: f64) -> f64 {
    if v.is_finite() {
        (v * 10.0).round() / 10.0
    } else {
        0.0
    }
}

pub fn numbers(
    duration_seconds: f64,
    language: Option<&str>,
    size: (u32, u32),
    transcript: Option<&Transcript>,
    slides: &[SlideInfo],
) -> Numbers {
    let duration = if duration_seconds.is_finite() && duration_seconds > 0.0 {
        duration_seconds
    } else {
        0.0
    };
    let words = transcript.map_or(0, Transcript::words);
    let stand: f64 = slides.iter().map(|s| s.stand_seconds).sum();
    Numbers {
        duration_seconds: duration,
        words,
        words_per_minute: if duration > 0.0 {
            round1(words as f64 / (duration / 60.0))
        } else {
            0.0
        },
        slides: slides.len(),
        mean_stand_seconds: if slides.is_empty() {
            0.0
        } else {
            round1(stand / slides.len() as f64)
        },
        language: language.map(str::to_string),
        width: size.0,
        height: size.1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::SourceKind;

    fn slide(n: usize, time: f64, stand: f64) -> SlideInfo {
        SlideInfo {
            n,
            time,
            pick_time: time + stand - 0.5,
            stand_seconds: stand,
            file: crate::slides::file_name(n, time),
            hash: "0".repeat(16),
            excluded: false,
            kind: None,
            key: false,
        }
    }

    fn transcript(parts: &[(u64, &str)]) -> Transcript {
        Transcript {
            source: SourceKind::YoutubeManual,
            track: "de".into(),
            segments: parts
                .iter()
                .map(|(start, text)| Segment::new(*start, start + 900, *text))
                .collect(),
        }
    }

    #[test]
    fn every_slide_gets_the_text_until_the_next_one() {
        let t = transcript(&[
            (1_000, "Vorweg."),
            (10_000, "Zur ersten Seite"),
            (15_000, "noch mehr."),
            (20_000, "Genau beim Wechsel."),
            (99_000, "Zum Schluss."),
        ]);
        let slides = [
            slide(1, 10.0, 8.0),
            slide(2, 20.0, 5.0),
            slide(3, 40.0, 4.0),
        ];
        let (before, texts) = texts_per_slide(&slides, &t.segments);
        assert_eq!(before, "Vorweg.");
        assert_eq!(
            texts,
            [
                "Zur ersten Seite noch mehr.",
                "Genau beim Wechsel.",
                "Zum Schluss."
            ]
        );
        let md = notes_markdown("Titel", &slides, Some(&t));
        assert_eq!(
            md,
            "# Titel\n\n## 00:00\n\nVorweg.\n\n## 00:10 · 1\n\n![1](slides/0001_00-00-10.jpg)\n\nZur ersten Seite noch mehr.\n\n\
## 00:20 · 2\n\n![2](slides/0002_00-00-20.jpg)\n\nGenau beim Wechsel.\n\n## 00:40 · 3\n\n![3](slides/0003_00-00-40.jpg)\n\nZum Schluss.\n"
        );
    }

    #[test]
    fn words_with_their_own_time_are_dealt_out_one_by_one() {
        use crate::transcript::Word;
        let word = |start: u64, text: &str| Word {
            start_ms: start,
            end_ms: start + 400,
            text: text.into(),
        };
        let mut spoken = Segment::new(8_000, 12_000, "Das war eins, jetzt kommt zwei.");
        spoken.words = vec![
            word(8_000, "Das"),
            word(8_500, "war"),
            word(9_000, "eins,"),
            word(10_000, "jetzt"),
            word(10_500, "kommt"),
            word(11_000, "zwei."),
        ];
        let slides = [slide(1, 5.0, 4.0), slide(2, 10.0, 4.0)];
        let (before, texts) = texts_per_slide(&slides, &[spoken.clone()]);
        assert_eq!(before, "");
        assert_eq!(texts, ["Das war eins,", "jetzt kommt zwei."]);
        // without the words the whole segment belongs to the slide it starts on
        spoken.words.clear();
        let (_, texts) = texts_per_slide(&slides, &[spoken]);
        assert_eq!(texts, ["Das war eins, jetzt kommt zwei.", ""]);
    }

    #[test]
    fn slides_without_text_and_text_without_slides() {
        let slides = [slide(1, 0.0, 3.0), slide(2, 5.0, 3.0)];
        let md = notes_markdown("T", &slides, None);
        assert_eq!(
            md,
            "# T\n\n## 00:00 · 1\n\n![1](slides/0001_00-00-00.jpg)\n\n## 00:05 · 2\n\n![2](slides/0002_00-00-05.jpg)\n"
        );
        let t = transcript(&[(1_000, "Nur Text.")]);
        assert_eq!(
            notes_markdown("T", &[], Some(&t)),
            "# T\n\n## 00:00\n\nNur Text.\n"
        );
        assert_eq!(notes_markdown("", &[], None), "# Video\n");
    }

    #[test]
    fn the_numbers_are_counted() {
        let t = transcript(&[(0, "eins zwei drei"), (1000, "vier fünf sechs sieben")]);
        let slides = [slide(1, 0.0, 9.5), slide(2, 10.0, 12.0)];
        let n = numbers(120.0, Some("de"), (1920, 1080), Some(&t), &slides);
        assert_eq!(n.words, 7);
        assert_eq!(n.words_per_minute, 3.5);
        assert_eq!(n.slides, 2);
        assert_eq!(n.mean_stand_seconds, 10.8);
        // the test video: 3521 words in 1468 s
        let big = Transcript {
            source: SourceKind::YoutubeManual,
            track: "de-DE".into(),
            segments: vec![Segment::new(0, 1, "w ".repeat(3521))],
        };
        assert_eq!(
            numbers(1468.0, None, (0, 0), Some(&big), &[]).words_per_minute,
            143.9
        );
        let empty = numbers(f64::NAN, None, (0, 0), None, &[]);
        assert_eq!(
            (
                empty.words,
                empty.words_per_minute,
                empty.mean_stand_seconds
            ),
            (0, 0.0, 0.0)
        );
        let json = serde_json::to_value(&n).unwrap();
        assert_eq!(json["wordsPerMinute"], 3.5);
        assert_eq!(json["meanStandSeconds"], 10.8);
    }
}
