//! Jaimi's sounds, made here instead of shipped as files: a short, soft chime for opening. Three rising notes on a
//! triangle wave (the voice of old handheld consoles, to go with the pixel art), each fading out in about a third
//! of a second.

use std::sync::OnceLock;

const RATE: u32 = 22_050;

/// The startup chime as a WAV file (16-bit mono PCM), made the first time it's needed.
pub fn startup() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| wav(&chime()))
}

/// G5, C6 and E6, 70 ms apart.
fn chime() -> Vec<i16> {
    const NOTES: [(f32, f32); 3] = [(783.99, 0.0), (1046.50, 0.07), (1318.51, 0.14)];
    const VOLUME: f32 = 0.16;
    let rate = RATE as f32;
    let mut out = vec![0f32; (rate * 0.62) as usize];
    for (freq, start) in NOTES {
        let s0 = (start * rate) as usize;
        for (i, v) in out.iter_mut().enumerate().skip(s0) {
            let t = (i - s0) as f32 / rate;
            let phase = (t * freq).fract();
            let triangle = 4.0 * (phase - 0.5).abs() - 1.0;
            let attack = (t / 0.006).min(1.0);
            let decay = (-t / 0.11).exp();
            *v += triangle * attack * decay * VOLUME;
        }
    }
    // the last 20 ms fade to nothing, so the end can't click
    let n = out.len();
    for (i, v) in out.iter_mut().enumerate() {
        *v *= ((n - i) as f32 / (rate * 0.02)).min(1.0);
    }
    out.iter().map(|v| (v.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).collect()
}

/// A canonical 44-byte WAV header and the samples.
fn wav(samples: &[i16]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes()); // size of this chunk
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&RATE.to_le_bytes());
    w.extend_from_slice(&(RATE * 2).to_le_bytes()); // bytes per second
    w.extend_from_slice(&2u16.to_le_bytes()); // bytes per sample, all channels
    w.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_a_short_quiet_wav() {
        let w = startup();
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        let data = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
        assert_eq!(w.len(), 44 + data);
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
        let samples: Vec<i16> = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        let secs = samples.len() as f32 / RATE as f32;
        assert!((0.5..0.8).contains(&secs), "{secs}");
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
        // soft: well under full scale, but audible
        assert!(peak > 4_000 && peak < 16_000, "{peak}");
        assert_eq!(*samples.last().unwrap(), 0, "ends in silence");
    }
}
