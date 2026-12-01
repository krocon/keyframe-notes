//! Foreign text (titles, error lines, answers) made harmless for files and for the window:
//! no control characters, no characters that reorder text, bounded length. And the random
//! marker that protocol lines of external programs must start with.

/// Characters that change the direction of text (a file name or title could look like
/// something else with them).
pub fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// One line: control characters become blanks, direction marks vanish, runs of blanks
/// shrink to one, and at most `max` characters stay (with `…` when cut).
pub fn clean_line(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut blank = true;
    let mut count = 0;
    for c in s.chars() {
        if is_bidi_control(c) {
            continue;
        }
        let c = if c.is_control() || c.is_whitespace() {
            ' '
        } else {
            c
        };
        if c == ' ' {
            if blank {
                continue;
            }
            blank = true;
        } else {
            blank = false;
        }
        if count == max {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push('…');
            return out;
        }
        out.push(c);
        count += 1;
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

/// A longer text (Markdown from an AI, production rules): line breaks and tabs stay, other
/// control characters and direction marks vanish, `\r\n` becomes `\n`. `None` when it is
/// longer than `max_bytes` afterwards.
pub fn clean_block(s: &str, max_bytes: usize) -> Option<String> {
    let out: String = s
        .replace("\r\n", "\n")
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !(c.is_control() || is_bidi_control(c)))
        .collect();
    (out.len() <= max_bytes).then_some(out)
}

/// A marker nobody can guess: random per call, 32 hex digits behind `KN`. A web page cannot
/// fake a protocol line through a title or an error text.
pub fn new_marker() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let part = |salt: u32| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        h.write_u32(std::process::id());
        h.write_u32(salt);
        h.write_u32(COUNT.fetch_add(1, Ordering::Relaxed));
        h.finish()
    };
    format!("KN{:016x}{:016x}", part(1), part(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cleaned_and_bounded() {
        assert_eq!(clean_line("  Hallo\t\r\n Welt  ", 50), "Hallo Welt");
        assert_eq!(clean_line("a\u{202E}b\u{0000}c", 50), "ab c");
        assert_eq!(clean_line("äöü 👍 x", 5), "äöü 👍…");
        assert_eq!(clean_line("abc def", 4), "abc…");
        assert_eq!(clean_line("", 5), "");
        assert_eq!(clean_line("\u{1b}[31mrot", 50), "[31mrot");
    }

    #[test]
    fn a_block_keeps_its_lines() {
        assert_eq!(
            clean_block("a\r\nb\tc\u{0007}\u{2066}d", 100).as_deref(),
            Some("a\nb\tcd")
        );
        assert_eq!(clean_block("12345", 4), None);
    }

    #[test]
    fn markers_differ_and_need_no_quoting() {
        let (a, b) = (new_marker(), new_marker());
        assert_ne!(a, b);
        assert_eq!(a.len(), 34);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
