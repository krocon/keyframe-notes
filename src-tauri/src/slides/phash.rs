//! Perceptual hash – pure, no I/O. Taken from Files and Folders (`duplicates/phash.rs`,
//! design 042 E6) without the grouping.
//!
//! pHash: grey values scaled to 32 × 32, 2-D DCT, the 8 × 8 lowest frequencies; a bit is
//! set where the coefficient is above their median (the DC term left out of the median).
//! Two images are "similar" when few bits differ (Hamming distance).

use std::cmp::Ordering;
use std::sync::OnceLock;

/// Side of the grey image the DCT runs on.
pub const SIDE: usize = 32;
/// Side of the low-frequency block that makes the 64 bits.
const LOW: usize = 8;

fn cos_table() -> &'static [[f64; SIDE]; SIDE] {
    static TABLE: OnceLock<[[f64; SIDE]; SIDE]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [[0.0; SIDE]; SIDE];
        for (k, row) in t.iter_mut().enumerate() {
            for (n, v) in row.iter_mut().enumerate() {
                *v = (std::f64::consts::PI / SIDE as f64 * (n as f64 + 0.5) * k as f64).cos();
            }
        }
        t
    })
}

/// DCT-II of one line; only the first [`LOW`] coefficients are needed.
fn dct_low(input: &[f64; SIDE]) -> [f64; LOW] {
    let t = cos_table();
    let mut out = [0.0; LOW];
    for (k, o) in out.iter_mut().enumerate() {
        *o = input.iter().zip(t[k].iter()).map(|(x, c)| x * c).sum();
    }
    out
}

/// The 64-bit pHash of a [`SIDE`] × [`SIDE`] grey image (row by row).
pub fn phash_of_grey(px: &[u8]) -> u64 {
    assert_eq!(px.len(), SIDE * SIDE, "a {SIDE}×{SIDE} grey image");
    // rows: SIDE lines → LOW coefficients each
    let mut rows = [[0.0f64; LOW]; SIDE];
    for (y, row) in rows.iter_mut().enumerate() {
        let mut line = [0.0; SIDE];
        for (x, v) in line.iter_mut().enumerate() {
            *v = f64::from(px[y * SIDE + x]);
        }
        *row = dct_low(&line);
    }
    // columns of the row result: LOW × LOW block
    let mut block = [0.0f64; LOW * LOW];
    for u in 0..LOW {
        let mut col = [0.0; SIDE];
        for (y, v) in col.iter_mut().enumerate() {
            *v = rows[y][u];
        }
        let c = dct_low(&col);
        for v in 0..LOW {
            block[v * LOW + u] = c[v];
        }
    }
    let mut ac: Vec<f64> = block[1..].to_vec();
    ac.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let median = (ac[ac.len() / 2 - 1] + ac[ac.len() / 2]) / 2.0;
    block
        .iter()
        .enumerate()
        .fold(0u64, |h, (i, &v)| if v > median { h | (1 << i) } else { h })
}

/// Number of different bits.
pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(cx: f64, cy: f64, seed: u8) -> Vec<u8> {
        let mut v = Vec::with_capacity(SIDE * SIDE);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (fx, fy) = (x as f64, y as f64);
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                let disc = if d < 8.0 { 120.0 } else { 0.0 };
                let g = fx * 2.0 + fy * f64::from(seed) / 8.0 + disc;
                v.push(g.clamp(0.0, 255.0) as u8);
            }
        }
        v
    }

    #[test]
    fn same_picture_same_hash_noise_close_other_far() {
        let a = picture(10.0, 12.0, 3);
        let ha = phash_of_grey(&a);
        assert_eq!(ha, phash_of_grey(&a));
        // a little noise (recompression): only a few bits change
        let noisy: Vec<u8> = a
            .iter()
            .enumerate()
            .map(|(i, &p)| p.saturating_add((i % 7) as u8 / 3))
            .collect();
        assert!(hamming(ha, phash_of_grey(&noisy)) <= 4);
        // another picture: far away
        let b = picture(24.0, 20.0, 30);
        assert!(
            hamming(ha, phash_of_grey(&b)) > 12,
            "{}",
            hamming(ha, phash_of_grey(&b))
        );
        // mirrored: not the same picture
        let mut m = a.clone();
        for row in m.chunks_mut(SIDE) {
            row.reverse();
        }
        assert!(hamming(ha, phash_of_grey(&m)) > 8);
    }

    #[test]
    fn a_flat_image_has_a_hash() {
        // all coefficients 0 except DC: nothing above the median – a stable value
        assert_eq!(
            phash_of_grey(&[128; SIDE * SIDE]),
            phash_of_grey(&[128; SIDE * SIDE])
        );
    }
}
