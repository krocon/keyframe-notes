//! Which subtitle track is the speech of the video. YouTube offers the tracks an author
//! uploaded, one recognised track in the original language (`<lang>-orig`) and hundreds of
//! machine translations of both. Only the first two are the text that was spoken.
//!
//! Track names come from the network: only a plain language tag ([`valid_name`]) ever
//! reaches an argument or a file name.

use super::SourceKind;

pub const MAX_TRACKS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub name: String,
    pub kind: SourceKind,
}

/// A language tag: words of letters and digits joined by single hyphens (`de`, `de-DE`,
/// `zh-Hans`, `de-orig`) – so it never starts like an option.
pub fn valid_name(name: &str) -> bool {
    (1..=35).contains(&name.len())
        // a word of yt-dlp's own: `--sub-langs=all` would fetch every track
        && !name.eq_ignore_ascii_case("all")
        && name
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// yt-dlp's `%(subtitles|)l`: the keys as a comma-separated list. Anything that is no track
/// name is dropped.
pub fn parse_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| valid_name(s))
        .take(MAX_TRACKS)
        .map(str::to_string)
        .collect()
}

fn primary(tag: &str) -> String {
    tag.split('-').next().unwrap_or("").to_ascii_lowercase()
}

/// The track to read: (1) an uploaded one in the language of the video, (2) the recognised
/// original `<lang>-orig`, (3) the recognised `<lang>`. Without a known language: the only
/// uploaded track, else the first `*-orig`. Never a translation.
pub fn choose(language: Option<&str>, manual: &[String], auto: &[String]) -> Option<Track> {
    let manual: Vec<&String> = manual.iter().filter(|n| valid_name(n)).collect();
    let auto: Vec<&String> = auto.iter().filter(|n| valid_name(n)).collect();
    let track = |name: &String, kind| Track {
        name: name.clone(),
        kind,
    };
    let lang = language.map(str::trim).filter(|l| valid_name(l));
    let Some(lang) = lang else {
        if let [only] = manual.as_slice() {
            return Some(track(only, SourceKind::YoutubeManual));
        }
        return auto
            .iter()
            .find(|n| n.to_ascii_lowercase().ends_with("-orig"))
            .map(|n| track(n, SourceKind::YoutubeAuto));
    };
    let lang_lc = lang.to_ascii_lowercase();
    let base = primary(lang);
    // uploaded: the exact language, else the same language of another region
    if let Some(n) = manual
        .iter()
        .find(|n| n.to_ascii_lowercase() == lang_lc)
        .or_else(|| manual.iter().find(|n| primary(n) == base))
    {
        return Some(track(n, SourceKind::YoutubeManual));
    }
    let wanted = [
        format!("{lang_lc}-orig"),
        format!("{base}-orig"),
        lang_lc,
        base,
    ];
    wanted
        .iter()
        .find_map(|w| auto.iter().find(|n| n.to_ascii_lowercase() == *w))
        .map(|n| track(n, SourceKind::YoutubeAuto))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_list_of_yt_dlp_is_read_defensively() {
        assert_eq!(
            parse_list("de-DE, ab, aa, zh-Hans"),
            ["de-DE", "ab", "aa", "zh-Hans"]
        );
        assert_eq!(parse_list(""), Vec::<String>::new());
        assert_eq!(parse_list("NA"), ["NA"]);
        assert_eq!(
            parse_list("de, --exec=x, a b, ../x, ok-1, , x.y, 日本"),
            ["de", "ok-1"]
        );
        assert!(!valid_name(&"a".repeat(36)));
        assert!(!valid_name(""));
        // "all" is a word of yt-dlp's own, not a language
        for bad in ["--exec", "-x", "x-", "a--b", "-", "all", "ALL"] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_spoken_text_wins_over_translations() {
        // the test video (2026-12-01): one uploaded track, 314 recognised/translated ones
        let manual = list(&["de-DE"]);
        let auto = list(&["de-DE", "ab", "en", "de-orig", "de", "en-de-DE", "de-de-DE"]);
        let t = choose(Some("de"), &manual, &auto).unwrap();
        assert_eq!(
            (t.name.as_str(), t.kind),
            ("de-DE", SourceKind::YoutubeManual)
        );
        // no uploaded track: the recognised original, not the translation "de"
        let t = choose(Some("de"), &[], &auto).unwrap();
        assert_eq!(
            (t.name.as_str(), t.kind),
            ("de-orig", SourceKind::YoutubeAuto)
        );
        // an uploaded track in another language is a translation by the author
        let t = choose(Some("de"), &list(&["en"]), &auto).unwrap();
        assert_eq!(t.name, "de-orig");
        // the exact language before another region
        let t = choose(Some("en-GB"), &list(&["en-US", "en-GB"]), &[]).unwrap();
        assert_eq!(t.name, "en-GB");
        let t = choose(Some("en-GB"), &list(&["en-US"]), &[]).unwrap();
        assert_eq!(t.name, "en-US");
        // recognised without "-orig" (older videos)
        let t = choose(Some("en"), &[], &list(&["fr", "en"])).unwrap();
        assert_eq!((t.name.as_str(), t.kind), ("en", SourceKind::YoutubeAuto));
        assert_eq!(choose(Some("de"), &[], &list(&["en", "fr"])), None);
        assert_eq!(choose(Some("de"), &[], &[]), None);
    }

    #[test]
    fn without_a_language_only_the_unambiguous_is_taken() {
        let t = choose(None, &list(&["fr"]), &list(&["en-orig"])).unwrap();
        assert_eq!((t.name.as_str(), t.kind), ("fr", SourceKind::YoutubeManual));
        let t = choose(None, &list(&["fr", "en"]), &list(&["de", "en-orig"])).unwrap();
        assert_eq!(t.name, "en-orig");
        assert_eq!(choose(None, &list(&["fr", "en"]), &list(&["de"])), None);
        // a hostile language or track name never gets through
        let t = choose(Some("de; rm -rf"), &list(&["de"]), &[]).unwrap();
        assert_eq!(
            t.name, "de",
            "treated as: language unknown, one uploaded track"
        );
        assert_eq!(choose(Some("de"), &list(&["de --exec"]), &[]), None);
    }
}
