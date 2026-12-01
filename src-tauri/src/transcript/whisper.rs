//! The second source of a transcript: whisper.cpp (`whisper-cli`) on this machine, with a
//! model file the user chose. Nothing here touches the network – the program and the model
//! are found, never loaded.
//!
//! Facts about the program are read from its source (whisper.cpp 1.9.6, `examples/cli/cli.cpp`;
//! design 002): a value is always its own argument (no `--opt=value`, no `--`), an unknown
//! argument ends with exit code 0, and the JSON file escapes only `"` and `\`. So: success is
//! a JSON file we can read – and that file is foreign text.

use super::{Segment, Word};
use crate::text::clean_line;
use serde::Deserialize;
use std::path::Path;

pub const MAX_JSON_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_WORDS: usize = 200_000;
pub const MAX_WORD_CHARS: usize = 200;
/// A pause this long between two words starts a new segment.
pub const PAUSE_MS: u64 = 800;
/// A sentence end starts a new segment once the segment has this many words.
pub const MIN_SENTENCE_WORDS: usize = 3;
pub const MAX_SEGMENT_WORDS: usize = 40;
/// A note in brackets (`[ Musik spielt ]`) is at most this many words long; an opening
/// bracket that is never closed must not swallow the rest.
const MAX_NOTE_WORDS: usize = 8;
/// No time in a file is later than this (100 hours).
const MAX_MS: f64 = 360_000_000.0;
/// A line of stdout longer than this is not looked at.
pub const MAX_LINE: usize = 4096;
/// What the program prints for `--version`.
pub const VERSION_PREFIX: &str = "whisper.cpp version:";
/// The file the program writes: `--output-file` + `.json`.
pub const OUTPUT_BASE: &str = ".tmp/whisper";
pub const OUTPUT_FILE: &str = ".tmp/whisper.json";
pub const AUDIO_FILE: &str = ".tmp/audio.wav";

/// The language to ask for: the primary part of the video's language (`de` of `de-DE`) when
/// it is two or three lower-case letters, else `auto` (the program finds out itself).
pub fn language_arg(video_language: Option<&str>) -> String {
    let primary = video_language
        .and_then(|l| l.split(['-', '_']).next())
        .unwrap_or("");
    if (2..=3).contains(&primary.len()) && primary.bytes().all(|b| b.is_ascii_lowercase()) {
        primary.to_string()
    } else {
        "auto".to_string()
    }
}

/// A model file may be used: an absolute path to a file that is not empty. (The user chose
/// it; whether it *is* a model, the program says.)
pub fn valid_model(path: &Path) -> bool {
    path.is_absolute() && std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// The name of the model for the manifest – the file name, never the path.
pub fn model_name(path: &Path) -> String {
    clean_line(
        &path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        100,
    )
}

/// The arguments of one recognition. `None` when the model path could be read as something
/// else than a file (not absolute). One word per "segment" (`--max-len 1 --split-on-word`),
/// the result as JSON into [`OUTPUT_FILE`].
pub fn args(model: &Path, language: &str) -> Option<Vec<String>> {
    if !model.is_absolute() {
        return None;
    }
    let language = if language == "auto" || language_arg(Some(language)) == language {
        language
    } else {
        "auto"
    };
    Some(vec![
        "--model".into(),
        model.to_string_lossy().into_owned(),
        "--file".into(),
        AUDIO_FILE.into(),
        "--language".into(),
        language.into(),
        "--output-json".into(),
        "--output-file".into(),
        OUTPUT_BASE.into(),
        "--max-len".into(),
        "1".into(),
        "--split-on-word".into(),
        "--no-prints".into(),
    ])
}

/// The end time (seconds) of a line the program prints while it works:
/// `[00:00:01.000 --> 00:00:01.400]   Wort`. Only the time is read.
pub fn progress_seconds(line: &str) -> Option<f64> {
    let rest = line.trim_start().strip_prefix('[')?;
    let (times, _) = rest.split_once(']')?;
    let (_, end) = times.split_once("-->")?;
    let mut parts = end.trim().split(':');
    let (h, m, s) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    let s: f64 = s.replace(',', ".").parse().ok()?;
    (m < 60 && (0.0..60.0).contains(&s)).then(|| f64::from(h) * 3600.0 + f64::from(m) * 60.0 + s)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhisperError {
    TooLarge,
    /// No JSON, or not the shape the program writes.
    Broken,
}

/// What the program recognised.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recognised {
    /// The language it used or detected (`de`), when it names a valid one.
    pub language: Option<String>,
    pub words: Vec<Word>,
}

#[derive(Deserialize, Default)]
struct Offsets {
    #[serde(default)]
    from: f64,
    #[serde(default)]
    to: f64,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    offsets: Offsets,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize, Default)]
struct ResultPart {
    #[serde(default)]
    language: String,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    result: ResultPart,
    #[serde(default)]
    transcription: Vec<Item>,
}

/// The closing mark of a note that starts with `c`.
fn closing(c: char) -> Option<char> {
    match c {
        '[' => Some(']'),
        '(' => Some(')'),
        '*' => Some('*'),
        _ => None,
    }
}

fn ends_note(word: &str, close: char) -> bool {
    word.trim_end_matches(['.', ',', '!', '?', ';', ':'])
        .ends_with(close)
}

/// Reads the JSON file of `whisper-cli`: bounded, raw control characters taken out, every
/// word cleaned, notes in brackets dropped.
pub fn parse(bytes: &[u8]) -> Result<Recognised, WhisperError> {
    if bytes.len() as u64 > MAX_JSON_BYTES {
        return Err(WhisperError::TooLarge);
    }
    // the program does not escape control characters; between the values they are white space
    let text: String = String::from_utf8_lossy(bytes)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let file: File = serde_json::from_str(&text).map_err(|_| WhisperError::Broken)?;
    if file.transcription.len() > MAX_WORDS {
        return Err(WhisperError::TooLarge);
    }
    let ms = |v: f64| {
        if v.is_finite() && v > 0.0 {
            v.round().min(MAX_MS) as u64
        } else {
            0
        }
    };
    let mut words = Vec::new();
    // inside a note: its closing mark and how many words it may still take
    let mut note: Option<(char, usize)> = None;
    for item in file.transcription {
        let text = clean_line(&item.text, MAX_WORD_CHARS);
        if text.is_empty() {
            continue;
        }
        if let Some((close, left)) = note {
            note = (!ends_note(&text, close) && left > 1).then_some((close, left - 1));
            continue;
        }
        let mut chars = text.chars();
        if let Some(close) = chars.next().and_then(closing) {
            if !ends_note(chars.as_str(), close) {
                note = Some((close, MAX_NOTE_WORDS));
            }
            continue;
        }
        if !text.chars().any(char::is_alphanumeric) && text.chars().any(|c| c == '♪' || c == '♫')
        {
            continue;
        }
        let start_ms = ms(item.offsets.from);
        words.push(Word {
            start_ms,
            end_ms: ms(item.offsets.to).max(start_ms),
            text,
        });
    }
    let language = Some(file.result.language).filter(|l| super::track::valid_name(l));
    Ok(Recognised { language, words })
}

/// Words → segments: a new one after a pause, after the end of a sentence, and at the latest
/// after [`MAX_SEGMENT_WORDS`] words.
pub fn segments(words: Vec<Word>) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for w in words {
        let fresh = out.last().is_none_or(|s| {
            let n = s.words.len();
            w.start_ms.saturating_sub(s.end_ms) >= PAUSE_MS
                || n >= MAX_SEGMENT_WORDS
                || (n >= MIN_SENTENCE_WORDS && s.text.ends_with(['.', '!', '?', '…']))
        });
        if fresh {
            out.push(Segment {
                start_ms: w.start_ms,
                end_ms: w.end_ms,
                text: w.text.clone(),
                words: vec![w],
            });
        } else if let Some(s) = out.last_mut() {
            s.text.push(' ');
            s.text.push_str(&w.text);
            s.end_ms = s.end_ms.max(w.end_ms);
            s.words.push(w);
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A JSON file as `whisper-cli --output-json --max-len 1 --split-on-word` writes it.
    pub(crate) fn json(language: &str, words: &[(u64, u64, &str)]) -> String {
        let items: Vec<String> = words
            .iter()
            .map(|(from, to, text)| {
                format!(
                    "\t\t{{\n\t\t\t\"timestamps\": {{ \"from\": \"00:00:00,000\", \"to\": \"00:00:00,000\" }},\n\
                     \t\t\t\"offsets\": {{ \"from\": {from}, \"to\": {to} }},\n\t\t\t\"text\": \"{text}\"\n\t\t}}"
                )
            })
            .collect();
        format!(
            "{{\n\t\"systeminfo\": \"x\",\n\t\"model\": {{ \"type\": \"base\" }},\n\
             \t\"params\": {{ \"model\": \"m.bin\", \"language\": \"auto\", \"translate\": false }},\n\
             \t\"result\": {{ \"language\": \"{language}\" }},\n\t\"transcription\": [\n{}\n\t]\n}}\n",
            items.join(",\n")
        )
    }

    fn texts(words: &[Word]) -> Vec<&str> {
        words.iter().map(|w| w.text.as_str()).collect()
    }

    #[test]
    fn the_language_asked_for() {
        assert_eq!(language_arg(Some("de")), "de");
        assert_eq!(language_arg(Some("de-DE")), "de");
        assert_eq!(language_arg(Some("yue")), "yue");
        assert_eq!(language_arg(Some("pt_BR")), "pt");
        for odd in [
            None,
            Some(""),
            Some("DE"),
            Some("deutsch"),
            Some("d"),
            Some("--model"),
        ] {
            assert_eq!(language_arg(odd), "auto", "{odd:?}");
        }
    }

    #[test]
    fn the_arguments() {
        let a = args(Path::new("/m odelle/ggml-base ü.bin"), "de").unwrap();
        assert_eq!(
            a,
            [
                "--model",
                "/m odelle/ggml-base ü.bin",
                "--file",
                ".tmp/audio.wav",
                "--language",
                "de",
                "--output-json",
                "--output-file",
                ".tmp/whisper",
                "--max-len",
                "1",
                "--split-on-word",
                "--no-prints"
            ]
        );
        // every value is its own argument – the program knows no `--opt=value` and no `--`
        assert!(a.iter().all(|x| !x.contains('=')));
        // nothing the program could read as a file, an option or a response file
        assert!(args(Path::new("modell.bin"), "de").is_none());
        assert!(args(Path::new("@antworten"), "de").is_none());
        assert!(args(Path::new("-m"), "de").is_none());
        let a = args(Path::new("/m.bin"), "--translate").unwrap();
        assert_eq!(a[5], "auto");
        assert_eq!(args(Path::new("/m.bin"), "auto").unwrap()[5], "auto");
    }

    #[test]
    fn a_model_is_an_absolute_path_to_a_file_with_something_in_it() {
        let tmp = tempfile::tempdir().unwrap();
        let model = tmp.path().join("ggml-tiny ü.bin");
        assert!(!valid_model(&model));
        std::fs::write(&model, b"").unwrap();
        assert!(!valid_model(&model));
        std::fs::write(&model, b"lmgg").unwrap();
        assert!(valid_model(&model));
        assert!(!valid_model(tmp.path()));
        assert!(!valid_model(&PathBuf::from("ggml-tiny.bin")));
        assert_eq!(model_name(&model), "ggml-tiny ü.bin");
        assert_eq!(model_name(Path::new("/x/a\u{202e}b\n.bin")), "ab .bin");
    }

    #[test]
    fn progress_is_the_end_time_of_a_printed_word() {
        assert_eq!(
            progress_seconds("[00:00:01.000 --> 00:00:01.400]   Hallo"),
            Some(1.4)
        );
        assert_eq!(
            progress_seconds("[01:02:03.500 --> 01:02:04.250]  ]] --> [x"),
            Some(3724.25)
        );
        for odd in [
            "",
            "Hallo",
            "[00:00:01.000]",
            "[a --> b]",
            "[00:00:01.000 --> 00:61:00.000]",
            "[00:00:01.000 --> 1:2:3:4]",
            "[00:00:01.000 --> 00:00:nan]",
        ] {
            assert_eq!(progress_seconds(odd), None, "{odd}");
        }
    }

    #[test]
    fn the_json_file_becomes_words() {
        let r = parse(
            json(
                "de",
                &[
                    (500, 900, " Willkommen"),
                    (900, 1200, " zu"),
                    (1200, 1900, " diesem,"),
                ],
            )
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(r.language.as_deref(), Some("de"));
        assert_eq!(texts(&r.words), ["Willkommen", "zu", "diesem,"]);
        assert_eq!((r.words[0].start_ms, r.words[0].end_ms), (500, 900));
        // nothing recognised
        let r = parse(json("en", &[]).as_bytes()).unwrap();
        assert!(r.words.is_empty());
    }

    #[test]
    fn notes_in_brackets_are_no_speech() {
        let r = parse(
            json(
                "de",
                &[
                    (0, 1, " [BLANK_AUDIO]"),
                    (1, 2, " Hallo"),
                    (2, 3, " [Musik"),
                    (3, 4, " spielt]."),
                    (4, 5, " (lacht)"),
                    (5, 6, " *seufzt*"),
                    (6, 7, " ♪"),
                    (7, 8, " zusammen"),
                    (8, 9, " ("),
                    (9, 10, " leise"),
                    (10, 11, " )"),
                    (11, 12, " Ende."),
                ],
            )
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(texts(&r.words), ["Hallo", "zusammen", "Ende."]);
        // a bracket that is never closed does not swallow the rest
        let mut words = vec![(0, 1, " [Musik")];
        let rest: Vec<String> = (0..20).map(|i| format!(" w{i}")).collect();
        words.extend(rest.iter().map(|w| (1, 2, w.as_str())));
        let r = parse(json("de", &words).as_bytes()).unwrap();
        assert_eq!(r.words.len(), 20 - MAX_NOTE_WORDS);
    }

    #[test]
    fn hostile_files_are_bounded_and_cleaned() {
        assert_eq!(parse(b"").unwrap_err(), WhisperError::Broken);
        assert_eq!(parse(b"[1, 2]").unwrap_err(), WhisperError::Broken);
        assert_eq!(
            parse(br#"{"transcription": "nope"}"#).unwrap_err(),
            WhisperError::Broken
        );
        // raw control characters inside a text (the program does not escape them), a text
        // that is too long, times that are no times, a language that is none
        let long = "x".repeat(MAX_WORD_CHARS + 50);
        let raw = format!(
            "{{\"result\": {{\"language\": \"--exec\"}}, \"transcription\": [\
             {{\"offsets\": {{\"from\": -5, \"to\": 1e300}}, \"text\": \" a\tb\u{1}c\u{202e}\"}},\
             {{\"offsets\": {{\"from\": 900, \"to\": 100}}, \"text\": \"{long}\"}},\
             {{\"text\": \"   \"}},\
             {{\"offsets\": {{}}, \"text\": \"ohne\"}}]}}"
        );
        let r = parse(raw.as_bytes()).unwrap();
        assert_eq!(r.language, None);
        assert_eq!(texts(&r.words)[0], "a b c");
        assert_eq!((r.words[0].start_ms, r.words[0].end_ms), (0, 360_000_000));
        assert_eq!(r.words[1].text.chars().count(), MAX_WORD_CHARS + 1);
        assert_eq!((r.words[1].start_ms, r.words[1].end_ms), (900, 900));
        assert_eq!(r.words[2].text, "ohne");
        assert_eq!(r.words.len(), 3);
        // bytes that are no UTF-8 (a character cut in two)
        let mut bytes = json("de", &[(0, 1, " gr")]).into_bytes();
        let at = bytes.windows(2).position(|w| w == b"gr").unwrap();
        bytes.insert(at + 2, 0xC3);
        assert_eq!(parse(&bytes).unwrap().words.len(), 1);
        // too many words
        let many: Vec<(u64, u64, &str)> = (0..=MAX_WORDS).map(|_| (0, 1, "w")).collect();
        assert_eq!(
            parse(json("de", &many).as_bytes()).unwrap_err(),
            WhisperError::TooLarge
        );
    }

    fn word(start: u64, end: u64, text: &str) -> Word {
        Word {
            start_ms: start,
            end_ms: end,
            text: text.into(),
        }
    }

    #[test]
    fn words_become_segments() {
        let s = segments(vec![
            word(0, 300, "Das"),
            word(300, 600, "ist"),
            word(600, 900, "eins."),
            word(900, 1200, "Und"),
            word(1200, 1500, "zwei."),
            // a short "sentence" does not end a segment
            word(1500, 1800, "Drei"),
            // a pause does
            word(2700, 3000, "Nach"),
            word(3000, 3300, "der"),
            word(3300, 3600, "Pause"),
        ]);
        let got: Vec<(u64, u64, &str, usize)> = s
            .iter()
            .map(|s| (s.start_ms, s.end_ms, s.text.as_str(), s.words.len()))
            .collect();
        assert_eq!(
            got,
            [
                (0, 900, "Das ist eins.", 3),
                (900, 1800, "Und zwei. Drei", 3),
                (2700, 3600, "Nach der Pause", 3)
            ]
        );
        // a speaker who never pauses
        let many: Vec<Word> = (0..100u64)
            .map(|i| word(i * 100, i * 100 + 100, "w"))
            .collect();
        let s = segments(many);
        assert_eq!(
            s.iter().map(|s| s.words.len()).collect::<Vec<_>>(),
            [MAX_SEGMENT_WORDS, MAX_SEGMENT_WORDS, 20]
        );
        assert!(segments(Vec::new()).is_empty());
    }
}
