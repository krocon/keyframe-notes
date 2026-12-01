//! Finding the slides of a video (design 001 E3) – the pure part, no ffmpeg here.
//!
//! ffmpeg hands over small grey frames ([`WIDTH`] × [`HEIGHT`], a few per second). A
//! [`Detector`] turns them into **calm sections**: runs in which every frame differs little
//! from the one before. Of each section the frame shortly **before its end** is the picture:
//! pages build up, so the last frame before a change shows the finished page.
//! [`select`] then walks through the sections in order: a page that only grew replaces its
//! earlier state, a page that comes back later is dropped.
//!
//! Measured on a video with animated pages and a moving speaker in the corner: the
//! difference of frames separates "stands" from "changes" better than the distance of
//! their hashes; the hash is used to recognise a page that returns.

pub mod phash;

use serde::{Deserialize, Serialize};

pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 90;
pub const FRAME_BYTES: usize = WIDTH * HEIGHT;
/// Frames per second ffmpeg is asked for.
pub const SAMPLE_FPS: u32 = 2;
/// The upper fifth of a frame: where the heading of a page is.
const HEADER_ROWS: usize = 18;
/// A pixel of the header "changed" when it differs by more than this …
const HEADER_TOLERANCE: u8 = 20;
/// … and the header is "the same" while fewer than this share of its pixels changed.
const HEADER_LIMIT: f64 = 0.06;

/// The settings `slides.*`. Keep in sync with `SlideSettings` in
/// `src/app/core/settings/settings.models.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SlideParams {
    /// Mean difference to the frame before (0–255) up to which a frame counts as calm.
    pub change_threshold: f64,
    /// A section must stand at least this long.
    pub min_dwell_seconds: f64,
    /// Hash distance (0–64) up to which two pictures are the same page.
    pub same_threshold: u32,
    /// Treat a page whose heading stays as one page that grew.
    pub merge_growing: bool,
    /// At most this many slides.
    pub max: usize,
}

impl Default for SlideParams {
    fn default() -> Self {
        SlideParams {
            change_threshold: 10.0,
            min_dwell_seconds: 2.0,
            same_threshold: 10,
            merge_growing: true,
            max: 200,
        }
    }
}

impl SlideParams {
    /// Values a settings file may hold: everything is pulled into its range.
    pub fn sanitized(self) -> Self {
        let d = SlideParams::default();
        let num =
            |v: f64, lo: f64, hi: f64, def: f64| if v.is_finite() { v.clamp(lo, hi) } else { def };
        SlideParams {
            change_threshold: num(self.change_threshold, 1.0, 60.0, d.change_threshold),
            min_dwell_seconds: num(self.min_dwell_seconds, 1.0, 60.0, d.min_dwell_seconds),
            same_threshold: self.same_threshold.min(32),
            merge_growing: self.merge_growing,
            max: self.max.clamp(1, 1000),
        }
    }

    pub fn min_dwell_frames(&self) -> usize {
        ((self.min_dwell_seconds * f64::from(SAMPLE_FPS)).round() as usize).max(1)
    }
}

/// Mean absolute difference of two frames (0–255).
pub fn difference(a: &[u8], b: &[u8]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    if a.is_empty() {
        return 0.0;
    }
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    sum as f64 / a.len() as f64
}

/// The calm sections of a video: `diffs[i]` is the difference of frame `i` to frame `i - 1`
/// (`diffs[0]` is not looked at). A section is a run of frames `(first, last)` in which
/// every frame after the first differs at most `threshold` from the one before, and that is
/// at least `min_len` frames long.
pub fn sections(diffs: &[f64], threshold: f64, min_len: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for i in 1..=diffs.len() {
        let calm = i < diffs.len() && diffs[i] <= threshold;
        match (calm, start) {
            (true, None) => start = Some(i - 1),
            (false, Some(s)) => {
                if i - s >= min_len.max(1) {
                    out.push((s, i - 1));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// The grey frame as the 32 × 32 picture the hash wants: every target pixel is the mean of
/// the source area it covers (areas that are cut by a pixel border count by their share).
pub fn hash_input(frame: &[u8]) -> [u8; phash::SIDE * phash::SIDE] {
    debug_assert_eq!(frame.len(), FRAME_BYTES);
    let side = phash::SIDE;
    // horizontally the factor is whole (160 / 32 = 5); vertically it is 90 / 32
    let fx = WIDTH / side;
    let fy = HEIGHT as f64 / side as f64;
    let mut columns = vec![0.0f64; HEIGHT * side];
    for y in 0..HEIGHT {
        for x in 0..side {
            let from = y * WIDTH + x * fx;
            let sum: u32 = frame[from..from + fx].iter().map(|&p| u32::from(p)).sum();
            columns[y * side + x] = f64::from(sum) / fx as f64;
        }
    }
    let mut out = [0u8; phash::SIDE * phash::SIDE];
    for ty in 0..side {
        let (top, bottom) = (ty as f64 * fy, (ty + 1) as f64 * fy);
        for x in 0..side {
            let mut sum = 0.0;
            let mut y = top.floor() as usize;
            while (y as f64) < bottom && y < HEIGHT {
                let share = (bottom.min((y + 1) as f64) - top.max(y as f64)).max(0.0);
                sum += columns[y * side + x] * share;
                y += 1;
            }
            out[ty * side + x] = (sum / fy).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Whether two frames have the same heading: the same page that grew.
pub fn header_same(a: &[u8], b: &[u8]) -> bool {
    let n = HEADER_ROWS * WIDTH;
    if a.len() < n || b.len() < n {
        return false;
    }
    let changed = a[..n]
        .iter()
        .zip(&b[..n])
        .filter(|(x, y)| x.abs_diff(**y) > HEADER_TOLERANCE)
        .count();
    (changed as f64 / n as f64) < HEADER_LIMIT
}

/// A calm section with its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// First and last frame of the section.
    pub start: usize,
    pub end: usize,
    /// The frame that is the picture: one before the end.
    pub pick: usize,
    pub hash: u64,
    /// The upper rows of the picked frame.
    pub header: Vec<u8>,
}

/// Takes the frames of a video one by one – nothing but the last two is kept.
pub struct Detector {
    threshold: f64,
    min_len: usize,
    count: usize,
    /// The frame before the current one, and the one before that.
    last: Option<Vec<u8>>,
    before_last: Option<Vec<u8>>,
    start: Option<usize>,
    out: Vec<Candidate>,
}

impl Detector {
    pub fn new(params: &SlideParams) -> Self {
        Detector {
            threshold: params.change_threshold,
            min_len: params.min_dwell_frames(),
            count: 0,
            last: None,
            before_last: None,
            start: None,
            out: Vec::new(),
        }
    }

    pub fn frames(&self) -> usize {
        self.count
    }

    /// The section that ends with the frame before the current one.
    fn close(&mut self) {
        let (Some(start), Some(last)) = (self.start.take(), self.last.as_ref()) else {
            return;
        };
        let end = self.count - 1;
        if end + 1 - start < self.min_len {
            return;
        }
        // one frame before the end, when the section has one
        let (pick, frame) = match &self.before_last {
            Some(b) if end > start => (end - 1, b),
            _ => (end, last),
        };
        self.out.push(Candidate {
            start,
            end,
            pick,
            hash: phash::phash_of_grey(&hash_input(frame)),
            header: frame[..HEADER_ROWS * WIDTH].to_vec(),
        });
    }

    /// The next frame ([`FRAME_BYTES`] grey values). A frame of another size is ignored.
    pub fn push(&mut self, frame: &[u8]) {
        if frame.len() != FRAME_BYTES {
            return;
        }
        if let Some(last) = &self.last {
            if difference(last, frame) <= self.threshold {
                self.start.get_or_insert(self.count - 1);
            } else {
                self.close();
            }
        }
        self.before_last = self.last.take();
        self.last = Some(frame.to_vec());
        self.count += 1;
    }

    pub fn finish(mut self) -> Vec<Candidate> {
        self.close();
        self.out
    }
}

/// Whether the upper rows show anything at all. An empty margin is the same on every page –
/// it says nothing about "the same page".
pub fn header_has_content(header: &[u8]) -> bool {
    if header.is_empty() {
        return false;
    }
    let mean = header.iter().map(|&p| u32::from(p)).sum::<u32>() / header.len() as u32;
    let marked = header
        .iter()
        .filter(|&&p| u32::from(p).abs_diff(mean) > u32::from(HEADER_TOLERANCE))
        .count();
    marked * 100 >= header.len()
}

/// A slide: where its page stands and which frame is its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub start: usize,
    pub end: usize,
    pub pick: usize,
    pub hash: u64,
}

/// Walks through the sections in order. The same page as the slide kept last (close hash,
/// or – with `merge_growing` – the same heading): its later state replaces the earlier one,
/// the time of the first appearance stays. The same page as an older slide: it came back
/// and is dropped. At most `max` slides.
pub fn select(candidates: &[Candidate], params: &SlideParams) -> Vec<Pick> {
    let mut kept: Vec<(Pick, &[u8])> = Vec::new();
    for c in candidates {
        let same = |hash: u64| phash::hamming(c.hash, hash) <= params.same_threshold;
        if let Some((last, header)) = kept.last_mut()
            && (same(last.hash)
                || (params.merge_growing
                    && header_has_content(&c.header)
                    && header_same(header, &c.header)))
        {
            last.end = c.end;
            last.pick = c.pick;
            last.hash = c.hash;
            *header = &c.header;
            continue;
        }
        let returned = kept.len() > 1 && kept[..kept.len() - 1].iter().any(|(k, _)| same(k.hash));
        if returned || kept.len() >= params.max {
            continue;
        }
        kept.push((
            Pick {
                start: c.start,
                end: c.end,
                pick: c.pick,
                hash: c.hash,
            },
            &c.header,
        ));
    }
    kept.into_iter().map(|(p, _)| p).collect()
}

/// What a picture of the slide detection shows – judged by an AI (`slideReview`), never by us.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlideKind {
    /// A page with content.
    Slide,
    /// A title or section page.
    Title,
    /// The speaker (or another camera picture) without a page.
    Speaker,
    Other,
}

/// One entry of `slides/slides.json`. Keep in sync with the reader in `result.rs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideInfo {
    /// 1-based number.
    pub n: usize,
    /// Seconds: the page appears.
    pub time: f64,
    /// Seconds: the moment of the picture.
    pub pick_time: f64,
    /// How long the page stands.
    pub stand_seconds: f64,
    /// `0001_00-00-42.jpg` – a file in `slides/`.
    pub file: String,
    /// The hash of the picture, 16 hex digits.
    pub hash: String,
    /// The user sorted this slide out (`edit.rs`): it stays on disk, but is no part of the
    /// notes, the numbers or what goes to an AI. Only written when it is true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub excluded: bool,
    /// What the picture shows, when an AI looked at it. A value we do not know reads as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known_kind"
    )]
    pub kind: Option<SlideKind>,
    /// One of the pages that show best how the video is made. Only written when it is true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub key: bool,
}

/// `slides.json` is a file in a folder that may be shared: a kind we do not know is no error.
fn known_kind<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<SlideKind>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

pub fn file_name(n: usize, time: f64) -> String {
    format!("{n:04}_{}.jpg", crate::time::file_stamp(time))
}

/// The picks as slides with times.
pub fn slide_infos(picks: &[Pick]) -> Vec<SlideInfo> {
    let fps = f64::from(SAMPLE_FPS);
    picks
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let time = p.start as f64 / fps;
            SlideInfo {
                n: i + 1,
                time,
                pick_time: p.pick as f64 / fps,
                stand_seconds: (p.end + 1 - p.start) as f64 / fps,
                file: file_name(i + 1, time),
                hash: format!("{:016x}", p.hash),
                excluded: false,
                kind: None,
                key: false,
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A page: a flat background with a "heading" and `blocks` boxes of "content" below it.
    pub(crate) fn page(heading: u8, blocks: usize) -> Vec<u8> {
        let mut f = vec![40u8; FRAME_BYTES];
        // every heading has its own pattern of bars in the upper rows
        for y in 4..12 {
            for x in 0..WIDTH {
                if (x / 8 + usize::from(heading)) % (2 + usize::from(heading) % 5) == 0 {
                    f[y * WIDTH + x] = 230;
                }
            }
        }
        for b in 0..blocks {
            let (top, left) = (26 + (b / 3) * 20, 10 + (b % 3) * 50);
            for y in top..top + 14 {
                for x in left..left + 40 {
                    f[y * WIDTH + x] = 200 - (heading.wrapping_mul(13) % 60) - (b as u8) * 7;
                }
            }
        }
        f
    }

    /// The same frame with a little noise in the lower right corner (a moving speaker).
    fn moved(frame: &[u8], step: u8) -> Vec<u8> {
        let mut f = frame.to_vec();
        for y in 62..88 {
            for x in 112..156 {
                f[y * WIDTH + x] = 90
                    + ((x as u8)
                        .wrapping_mul(3)
                        .wrapping_add(step.wrapping_mul(29)))
                        % 40;
            }
        }
        f
    }

    fn feed(frames: &[Vec<u8>], params: &SlideParams) -> Vec<Candidate> {
        let mut d = Detector::new(params);
        for f in frames {
            d.push(f);
        }
        assert_eq!(d.frames(), frames.len());
        d.finish()
    }

    pub(crate) fn standing(frame: &[u8], n: usize) -> Vec<Vec<u8>> {
        (0..n).map(|i| moved(frame, i as u8)).collect()
    }

    #[test]
    fn sections_are_calm_runs_of_a_minimum_length() {
        let d = [0.0, 1.0, 1.0, 50.0, 2.0, 60.0, 1.0, 1.0, 1.0];
        assert_eq!(sections(&d, 10.0, 2), [(0, 2), (3, 4), (5, 8)]);
        assert_eq!(sections(&d, 10.0, 3), [(0, 2), (5, 8)]);
        assert_eq!(sections(&d, 10.0, 4), [(5, 8)]);
        assert_eq!(sections(&d, 0.5, 2), Vec::<(usize, usize)>::new());
        // a cross-fade: several frames in a row change – no section in between
        assert_eq!(
            sections(&[0.0, 1.0, 30.0, 30.0, 30.0, 1.0], 10.0, 2),
            [(0, 1), (4, 5)]
        );
        assert_eq!(sections(&[], 10.0, 2), Vec::<(usize, usize)>::new());
        assert_eq!(sections(&[0.0], 10.0, 1), Vec::<(usize, usize)>::new());
        // the first value is never looked at
        assert_eq!(sections(&[99.0, 1.0], 10.0, 2), [(0, 1)]);
    }

    #[test]
    fn the_difference_is_the_mean_of_the_absolute_differences() {
        assert_eq!(difference(&[0, 10, 255], &[10, 0, 255]), 20.0 / 3.0);
        assert_eq!(difference(&[], &[]), 0.0);
        let a = page(1, 3);
        assert_eq!(difference(&a, &a), 0.0);
        assert!(
            difference(&a, &moved(&a, 1)) < 10.0,
            "a moving corner is calm"
        );
        assert!(
            difference(&a, &page(2, 6)) > 10.0,
            "another page is a change"
        );
    }

    #[test]
    fn the_hash_input_is_an_area_mean() {
        assert_eq!(hash_input(&[77; FRAME_BYTES]), [77; 1024]);
        // left half black, right half white: the border falls on a pixel border
        let mut f = vec![0u8; FRAME_BYTES];
        for y in 0..HEIGHT {
            for x in WIDTH / 2..WIDTH {
                f[y * WIDTH + x] = 255;
            }
        }
        let h = hash_input(&f);
        assert!(
            h.chunks(32)
                .all(|row| row[..16] == [0; 16] && row[16..] == [255; 16])
        );
        // upper half black, lower half white: 90 / 32 is no whole number – one row is mixed
        let mut f = vec![0u8; FRAME_BYTES];
        f[45 * WIDTH..].fill(255);
        let h = hash_input(&f);
        assert_eq!(h[15 * 32], 0);
        assert_eq!(h[16 * 32], 255);
        let total: u32 = h.iter().map(|&p| u32::from(p)).sum();
        assert_eq!(total, 16 * 32 * 255);
    }

    #[test]
    fn the_picture_is_the_frame_before_the_end_of_a_section() {
        let params = SlideParams::default();
        let (a, b) = (page(1, 2), page(2, 5));
        let mut frames = standing(&a, 6);
        frames.extend(standing(&b, 5));
        // too short to be a section: three frames at two per second
        frames.extend(standing(&page(3, 1), 3));
        frames.extend(standing(&page(4, 4), 4));
        let c = feed(&frames, &params);
        assert_eq!(
            c.iter()
                .map(|c| (c.start, c.end, c.pick))
                .collect::<Vec<_>>(),
            [(0, 5, 4), (6, 10, 9), (14, 17, 16)]
        );
        assert_eq!(c[0].hash, phash::phash_of_grey(&hash_input(&frames[4])));
        assert_eq!(c[0].header.len(), 18 * WIDTH);
        assert_eq!(feed(&[], &params), Vec::<Candidate>::new());
        assert_eq!(
            feed(std::slice::from_ref(&a), &params),
            Vec::<Candidate>::new()
        );
        // a frame of the wrong size is not counted
        let mut d = Detector::new(&params);
        d.push(&[1, 2, 3]);
        assert_eq!(d.frames(), 0);
    }

    #[test]
    fn a_page_that_grows_keeps_its_last_state_and_its_first_time() {
        let params = SlideParams::default();
        let mut frames = standing(&page(1, 1), 6);
        frames.extend(standing(&page(1, 4), 6));
        frames.extend(standing(&page(1, 9), 6));
        frames.extend(standing(&page(2, 3), 6));
        let c = feed(&frames, &params);
        assert_eq!(c.len(), 4, "every state is a section of its own");
        let p = select(&c, &params);
        assert_eq!(
            p.iter()
                .map(|p| (p.start, p.end, p.pick))
                .collect::<Vec<_>>(),
            [(0, 17, 16), (18, 23, 22)]
        );
        // without the rule the states stay apart (their hashes differ)
        let apart = select(
            &c,
            &SlideParams {
                merge_growing: false,
                ..params
            },
        );
        assert!(apart.len() > 2);
        let infos = slide_infos(&p);
        assert_eq!(
            (
                infos[0].n,
                infos[0].time,
                infos[0].pick_time,
                infos[0].stand_seconds
            ),
            (1, 0.0, 8.0, 9.0)
        );
        assert_eq!(infos[1].file, "0002_00-00-09.jpg");
        assert_eq!(infos[0].hash.len(), 16);
    }

    /// Review 001 #7: pages without a heading (an empty upper margin) are not "one page that grew".
    #[test]
    fn pages_without_a_heading_are_not_merged_by_the_header_rule() {
        let params = SlideParams::default();
        let blank_top = |blocks: usize, shade: u8| {
            let mut f = page(1, blocks);
            f[..26 * WIDTH].fill(40);
            for v in f[26 * WIDTH..].iter_mut().filter(|v| **v != 40) {
                *v = shade;
            }
            f
        };
        let mut frames = standing(&blank_top(2, 220), 6);
        frames.extend(standing(&blank_top(9, 120), 6));
        let c = feed(&frames, &params);
        assert_eq!(c.len(), 2);
        assert!(
            phash::hamming(c[0].hash, c[1].hash) > params.same_threshold,
            "the pages differ"
        );
        assert_eq!(select(&c, &params).len(), 2);
    }

    #[test]
    fn a_page_that_comes_back_is_dropped() {
        let params = SlideParams {
            merge_growing: false,
            ..SlideParams::default()
        };
        let (a, b, c) = (page(1, 3), page(5, 6), page(9, 2));
        let mut frames = Vec::new();
        for f in [&a, &b, &a, &c, &b, &a] {
            frames.extend(standing(f, 5));
        }
        let cands = feed(&frames, &params);
        assert_eq!(cands.len(), 6);
        let p = select(&cands, &params);
        assert_eq!(p.iter().map(|p| p.start).collect::<Vec<_>>(), [0, 5, 15]);
        // at most `max` slides
        let one = select(&cands, &SlideParams { max: 1, ..params });
        assert_eq!(one.len(), 1);
        assert_eq!(select(&[], &params), Vec::<Pick>::new());
    }

    /// The frames of the test video as ffmpeg delivers them (design 001 §2) – not part of
    /// `pnpm check`: `KN_FRAMES=<file> cargo test the_test_video -- --ignored --nocapture`.
    /// The file is made with
    /// `ffmpeg -i video.webm -an -sn -vf fps=2,format=gray,scale=160:90:flags=area -f rawvideo <file>`.
    #[test]
    #[ignore = "needs the grey frames of the test video"]
    fn the_test_video_gives_about_ninety_slides() {
        let file = std::env::var("KN_FRAMES").unwrap_or_else(|_| "../.work/g160.raw".into());
        let bytes = std::fs::read(&file).expect("the frames file");
        let params = SlideParams::default();
        let frames: Vec<Vec<u8>> = bytes
            .as_chunks::<FRAME_BYTES>()
            .0
            .iter()
            .map(|f| f.to_vec())
            .collect();
        let c = feed(&frames, &params);
        let p = select(&c, &params);
        let infos = slide_infos(&p);
        let mean = infos.iter().map(|s| s.stand_seconds).sum::<f64>() / infos.len() as f64;
        println!(
            "frames {} sections {} slides {} mean standing time {mean:.1}s",
            frames.len(),
            c.len(),
            p.len()
        );
        println!(
            "{}",
            infos
                .iter()
                .map(|s| format!("{}", s.pick_time as u64))
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert!((150..=190).contains(&c.len()), "sections: {}", c.len());
        assert!((85..=100).contains(&p.len()), "slides: {}", p.len());
    }

    #[test]
    fn parameters_from_a_file_are_pulled_into_their_ranges() {
        let wild = SlideParams {
            change_threshold: f64::NAN,
            min_dwell_seconds: -5.0,
            same_threshold: 99,
            merge_growing: false,
            max: 0,
        }
        .sanitized();
        assert_eq!(wild.change_threshold, 10.0);
        assert_eq!(wild.min_dwell_seconds, 1.0);
        assert_eq!(wild.same_threshold, 32);
        assert_eq!(wild.max, 1);
        assert_eq!(SlideParams::default().sanitized(), SlideParams::default());
        assert_eq!(SlideParams::default().min_dwell_frames(), 4);
        let json = serde_json::to_value(SlideParams::default()).unwrap();
        assert_eq!(json["changeThreshold"], 10.0);
        assert_eq!(json["mergeGrowing"], true);
    }
}
