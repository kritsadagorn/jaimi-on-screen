//! Sound: making a voice higher (and so younger and cuter) without making it faster, fades, and WAV.

use std::f32::consts::PI;

/// The voices' sample rate.
pub const RATE: u32 = 24_000;

/// Raise the pitch by `k` (1.12 is about two semitones), keeping the length: the caller has the voice speak `k`
/// times slower, and this plays it `k` times faster. That raises the voice's resonances too, which is what makes
/// it sound smaller and younger rather than just higher. A windowed-sinc resampler, filtered below the new
/// Nyquist frequency so nothing folds back.
pub fn raise(x: &[f32], k: f32) -> Vec<f32> {
    if (k - 1.0).abs() < 1e-3 || x.is_empty() {
        return x.to_vec();
    }
    const TAPS: i32 = 12;
    let cutoff = (1.0 / k).min(1.0) * 0.95;
    let n = (x.len() as f32 / k).floor() as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 * k;
        let center = t.floor() as i32;
        let mut acc = 0.0;
        let mut norm = 0.0;
        for j in center - TAPS + 1..=center + TAPS {
            let d = t - j as f32;
            let w = sinc(d * cutoff) * lanczos(d, TAPS as f32);
            norm += w;
            if j >= 0 && (j as usize) < x.len() {
                acc += x[j as usize] * w;
            }
        }
        out.push(if norm.abs() > 1e-6 { acc / norm } else { 0.0 });
    }
    out
}

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

fn lanczos(x: f32, a: f32) -> f32 {
    if x.abs() >= a { 0.0 } else { sinc(x / a) }
}

/// Fade the first and last `n` samples in and out, so a clip doesn't start or end with a click.
pub fn fade(x: &mut [f32], n: usize) {
    let n = n.min(x.len() / 2);
    let len = x.len();
    for i in 0..n {
        let g = i as f32 / n as f32;
        x[i] *= g;
        x[len - 1 - i] *= g;
    }
}

/// 16-bit samples.
pub fn pcm16(x: &[f32]) -> Vec<i16> {
    x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect()
}

/// A mono 16-bit WAV file.
pub fn wav(x: &[f32], rate: u32) -> Vec<u8> {
    let data = (x.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + x.len() * 2);
    w.extend(b"RIFF");
    w.extend((36 + data).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes()); // PCM
    w.extend(1u16.to_le_bytes()); // mono
    w.extend(rate.to_le_bytes());
    w.extend((rate * 2).to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(data.to_le_bytes());
    for s in pcm16(x) {
        w.extend(s.to_le_bytes());
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The strongest frequency, by counting upward zero crossings.
    fn frequency(x: &[f32], rate: f32) -> f32 {
        let ups = x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        ups as f32 * rate / x.len() as f32
    }

    #[test]
    fn raising_shortens_by_k_and_raises_the_frequency() {
        let x: Vec<f32> = (0..24_000).map(|i| (2.0 * PI * 200.0 * i as f32 / 24_000.0).sin() * 0.5).collect();
        let y = raise(&x, 1.25);
        assert_eq!(y.len(), 19_200);
        let f = frequency(&y, 24_000.0);
        assert!((f - 250.0).abs() < 3.0, "{f}");
        let peak = y.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.5).abs() < 0.02, "{peak}");
        assert_eq!(raise(&x, 1.0), x);
    }

    #[test]
    fn wav_header_and_fades() {
        let mut x = vec![1.0; 100];
        fade(&mut x, 10);
        assert_eq!(x[0], 0.0);
        assert_eq!(x[99], 0.0);
        assert_eq!(x[50], 1.0);
        let w = wav(&x, RATE);
        assert_eq!(w.len(), 44 + 200);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([w[24], w[25], w[26], w[27]]), 24_000);
    }
}
