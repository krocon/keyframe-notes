//! The spoken text of a video: segments with times, where they came from, and the files
//! made from them (`transcript.json`, `transcript.md`).
//!
//! A [`TranscriptSource`] either finds a transcript or says why there is none. The stage
//! asks its sources in order; today there is one (YouTube's subtitles), a local speech
//! recogniser becomes the second without touching the pipeline (prompt 002).

pub mod track;
pub mod vtt;
pub mod whisper;

use crate::error::AppError;
use crate::time::clock;
use serde::{Deserialize, Serialize};

/// One word with its own times – only a speech recogniser knows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// One stretch of speech. Times are milliseconds from the start of the video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    /// The words of `text` with their times; empty when the source only knows the segment.
    pub words: Vec<Word>,
}

impl Segment {
    pub fn new(start_ms: u64, end_ms: u64, text: impl Into<String>) -> Segment {
        Segment {
            start_ms,
            end_ms,
            text: text.into(),
            words: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    /// Subtitles the author uploaded.
    YoutubeManual,
    /// Subtitles YouTube recognised itself.
    YoutubeAuto,
    /// Recognised on this machine from the sound of the video (whisper.cpp).
    Whisper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub source: SourceKind,
    /// The track it was read from (`de-DE`, `de-orig`); for Whisper the language (`de`).
    pub track: String,
    pub segments: Vec<Segment>,
}

/// What a source answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Found(Transcript),
    /// There is nothing to read – a code such as `no_subtitles`.
    Missing(&'static str),
}

/// Somewhere a transcript can come from. `Ctx` is what the pipeline hands over (folder,
/// programs, cancel token) – this module does not know it.
pub trait TranscriptSource<Ctx> {
    fn id(&self) -> &'static str;
    fn fetch(&self, ctx: &Ctx) -> Result<Outcome, AppError>;
}

/// Asks the sources in order; the first transcript wins, the last reason stays.
pub fn first_found<Ctx>(
    sources: &[&dyn TranscriptSource<Ctx>],
    ctx: &Ctx,
) -> Result<Outcome, AppError> {
    let mut reason = "no_source";
    for s in sources {
        match s.fetch(ctx)? {
            found @ Outcome::Found(_) => return Ok(found),
            Outcome::Missing(r) => reason = r,
        }
    }
    Ok(Outcome::Missing(reason))
}

/// A word in `transcript.json`: seconds with milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordJson {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// A segment in `transcript.json`: seconds with milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SegmentJson {
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<WordJson>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptJson {
    pub source: SourceKind,
    pub track: String,
    pub segments: Vec<SegmentJson>,
}

impl Transcript {
    pub fn words(&self) -> usize {
        self.segments
            .iter()
            .map(|s| s.text.split_whitespace().count())
            .sum()
    }

    pub fn to_json(&self) -> TranscriptJson {
        TranscriptJson {
            source: self.source,
            track: self.track.clone(),
            segments: self
                .segments
                .iter()
                .map(|s| SegmentJson {
                    start: s.start_ms as f64 / 1000.0,
                    end: s.end_ms as f64 / 1000.0,
                    text: s.text.clone(),
                    words: s
                        .words
                        .iter()
                        .map(|w| WordJson {
                            start: w.start_ms as f64 / 1000.0,
                            end: w.end_ms as f64 / 1000.0,
                            text: w.text.clone(),
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    pub fn from_json(json: TranscriptJson) -> Transcript {
        let ms = |s: f64| {
            if s.is_finite() && s > 0.0 {
                (s * 1000.0).round() as u64
            } else {
                0
            }
        };
        Transcript {
            source: json.source,
            track: json.track,
            segments: json
                .segments
                .into_iter()
                .map(|s| Segment {
                    start_ms: ms(s.start),
                    end_ms: ms(s.end),
                    text: s.text,
                    words: s
                        .words
                        .into_iter()
                        .map(|w| Word {
                            start_ms: ms(w.start),
                            end_ms: ms(w.end),
                            text: w.text,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    /// The segments as paragraphs: a new one after a pause of [`PAUSE_MS`], or once a
    /// paragraph has [`SOFT_WORDS`] words and a sentence ended (at the latest at
    /// [`HARD_WORDS`]). Each paragraph: start in milliseconds and its text.
    pub fn paragraphs(&self) -> Vec<(u64, String)> {
        let mut out: Vec<(u64, String)> = Vec::new();
        let mut words = 0;
        let mut last_end = 0;
        for s in &self.segments {
            let n = s.text.split_whitespace().count();
            if n == 0 {
                continue;
            }
            let sentence_ended = out
                .last()
                .is_some_and(|(_, t)| t.ends_with(['.', '!', '?', '…', '"', '“']));
            let fresh = out.is_empty()
                || s.start_ms.saturating_sub(last_end) >= PAUSE_MS
                || (words >= SOFT_WORDS && sentence_ended)
                || words >= HARD_WORDS;
            if fresh {
                out.push((s.start_ms, s.text.clone()));
                words = n;
            } else if let Some((_, t)) = out.last_mut() {
                t.push(' ');
                t.push_str(&s.text);
                words += n;
            }
            last_end = s.end_ms;
        }
        out
    }

    /// `transcript.md`: the title and the paragraphs, each with its time.
    pub fn to_markdown(&self, title: &str) -> String {
        let mut out = format!("# {}\n", heading_text(title));
        for (start, text) in self.paragraphs() {
            out.push_str(&format!(
                "\n**[{}]** {}\n",
                clock(start as f64 / 1000.0),
                text
            ));
        }
        out
    }

    /// The text for an AI request: one line per paragraph, `[mm:ss] text`.
    pub fn timed_lines(&self) -> String {
        self.paragraphs()
            .iter()
            .map(|(start, text)| format!("[{}] {}", clock(*start as f64 / 1000.0), text))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub const PAUSE_MS: u64 = 2000;
pub const SOFT_WORDS: usize = 80;
pub const HARD_WORDS: usize = 160;

/// A foreign title as the text of a Markdown heading: one line, no leading `#`.
pub fn heading_text(title: &str) -> String {
    let t = crate::text::clean_line(title, 300);
    let t = t.trim_start_matches('#').trim();
    if t.is_empty() {
        "Video".to_string()
    } else {
        t.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: u64, end: u64, text: &str) -> Segment {
        Segment::new(start, end, text)
    }

    fn transcript(segments: Vec<Segment>) -> Transcript {
        Transcript {
            source: SourceKind::YoutubeManual,
            track: "de-DE".into(),
            segments,
        }
    }

    #[test]
    fn paragraphs_follow_pauses_and_length() {
        let t = transcript(vec![
            seg(16_540, 20_980, "Und jetzt geht es los,"),
            seg(21_020, 24_160, "wirklich."),
            // a pause of more than two seconds
            seg(30_000, 31_000, "Neuer Gedanke."),
            seg(31_000, 32_000, ""),
        ]);
        assert_eq!(t.words(), 8);
        assert_eq!(
            t.paragraphs(),
            [
                (16_540, "Und jetzt geht es los, wirklich.".to_string()),
                (30_000, "Neuer Gedanke.".to_string())
            ]
        );
        assert_eq!(
            t.to_markdown("# Mein\nTitel"),
            "# Mein Titel\n\n**[00:16]** Und jetzt geht es los, wirklich.\n\n**[00:30]** Neuer Gedanke.\n"
        );
        assert_eq!(
            t.timed_lines(),
            "[00:16] Und jetzt geht es los, wirklich.\n[00:30] Neuer Gedanke."
        );
        // long speech without a pause: a break at the end of a sentence, at the latest hard
        let long: Vec<Segment> = (0..40)
            .map(|i| {
                seg(
                    i * 1000,
                    i * 1000 + 1000,
                    "eins zwei drei vier fünf sechs sieben acht neun zehn.",
                )
            })
            .collect();
        let p = transcript(long).paragraphs();
        assert_eq!(p.len(), 5);
        assert!(
            p.iter()
                .all(|(_, t)| t.split_whitespace().count() == SOFT_WORDS)
        );
        let endless: Vec<Segment> = (0..40)
            .map(|i| {
                seg(
                    i * 1000,
                    i * 1000 + 1000,
                    "eins zwei drei vier fünf sechs sieben acht neun zehn",
                )
            })
            .collect();
        assert_eq!(transcript(endless).paragraphs().len(), 3);
        assert_eq!(transcript(vec![]).to_markdown(""), "# Video\n");
    }

    #[test]
    fn json_keeps_seconds_with_milliseconds() {
        let t = transcript(vec![seg(16_540, 20_980, "a b")]);
        let json = serde_json::to_value(t.to_json()).unwrap();
        assert_eq!(json["source"], "youtubeManual");
        assert_eq!(json["segments"][0]["start"], 16.54);
        assert_eq!(json["segments"][0]["end"], 20.98);
        assert_eq!(Transcript::from_json(t.to_json()), t);
        let odd = TranscriptJson {
            source: SourceKind::YoutubeAuto,
            track: "x".into(),
            segments: vec![SegmentJson {
                start: f64::NAN,
                end: -1.0,
                text: "t".into(),
                words: Vec::new(),
            }],
        };
        assert_eq!(Transcript::from_json(odd).segments[0].start_ms, 0);
        // a recogniser knows the time of every word; subtitles do not, and say nothing of it
        assert!(json["segments"][0].get("words").is_none());
        let mut spoken = seg(1_000, 1_900, "a b");
        spoken.words = vec![
            Word {
                start_ms: 1_000,
                end_ms: 1_400,
                text: "a".into(),
            },
            Word {
                start_ms: 1_500,
                end_ms: 1_900,
                text: "b".into(),
            },
        ];
        let t = Transcript {
            source: SourceKind::Whisper,
            track: "de".into(),
            segments: vec![spoken],
        };
        let json = serde_json::to_value(t.to_json()).unwrap();
        assert_eq!(json["source"], "whisper");
        assert_eq!(
            json["segments"][0]["words"][1],
            serde_json::json!({ "start": 1.5, "end": 1.9, "text": "b" })
        );
        assert_eq!(Transcript::from_json(t.to_json()), t);
        // a file written before words existed
        let old: TranscriptJson = serde_json::from_str(
            r#"{"source":"youtubeAuto","track":"de-orig","segments":[{"start":1,"end":2,"text":"x"}]}"#,
        )
        .unwrap();
        assert!(Transcript::from_json(old).segments[0].words.is_empty());
    }

    struct Fixed(Option<&'static str>);
    impl TranscriptSource<()> for Fixed {
        fn id(&self) -> &'static str {
            "fixed"
        }
        fn fetch(&self, _: &()) -> Result<Outcome, AppError> {
            Ok(match self.0 {
                Some(text) => Outcome::Found(transcript(vec![seg(0, 1, text)])),
                None => Outcome::Missing("no_subtitles"),
            })
        }
    }

    #[test]
    fn a_second_source_takes_over_when_the_first_has_nothing() {
        let (none, some, other) = (Fixed(None), Fixed(Some("zweite")), Fixed(Some("dritte")));
        let Outcome::Found(t) = first_found(&[&none, &some, &other], &()).unwrap() else {
            panic!("expected a transcript");
        };
        assert_eq!(t.segments[0].text, "zweite");
        assert_eq!(
            first_found(&[&none], &()).unwrap(),
            Outcome::Missing("no_subtitles")
        );
        assert_eq!(
            first_found::<()>(&[], &()).unwrap(),
            Outcome::Missing("no_source")
        );
        assert_eq!(none.id(), "fixed");
    }
}
