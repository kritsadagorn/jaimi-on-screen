//! Playing sound Jaimi makes itself (its own voices), through the classic waveOut API: 16-bit mono at any rate,
//! queued a piece at a time so speaking can start before the rest is made. Used from one thread, which owns it.

use std::ptr::null_mut;
use windows_sys::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen,
    waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};

const HEADER: u32 = std::mem::size_of::<WAVEHDR>() as u32;

pub struct SoundOut {
    dev: HWAVEOUT,
    /// What Windows is playing or will play, in order; each header and its samples stay put until it's done.
    queued: Vec<(Box<WAVEHDR>, Vec<i16>)>,
}

impl SoundOut {
    /// Open the default speakers for mono sound at `rate` samples a second.
    pub fn open(rate: u32) -> Result<SoundOut, String> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut dev: HWAVEOUT = null_mut();
        // SAFETY: plain call with a valid format; the handle is ours until waveOutClose
        let r = unsafe { waveOutOpen(&mut dev, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if r != 0 {
            return Err(format!("no speakers (waveOutOpen {r})"));
        }
        Ok(SoundOut { dev, queued: vec![] })
    }

    /// Queue `samples` (-1..1) after whatever is playing.
    pub fn play(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        let mut data: Vec<i16> = samples.iter().map(|v| (v.clamp(-1.0, 1.0) * 32_767.0) as i16).collect();
        let mut h = Box::new(WAVEHDR {
            lpData: data.as_mut_ptr().cast(),
            dwBufferLength: (data.len() * 2) as u32,
            ..Default::default()
        });
        // SAFETY: the header and the samples are heap blocks kept in `queued` until Windows is done with them
        unsafe {
            if waveOutPrepareHeader(self.dev, &mut *h, HEADER) != 0 {
                return;
            }
            if waveOutWrite(self.dev, &mut *h, HEADER) != 0 {
                waveOutUnprepareHeader(self.dev, &mut *h, HEADER);
                return;
            }
        }
        self.queued.push((h, data));
    }

    /// Is anything still playing? (Lets go of what has finished.)
    pub fn busy(&mut self) -> bool {
        let dev = self.dev;
        self.queued.retain_mut(|(h, _)| {
            if h.dwFlags & WHDR_DONE == 0 {
                return true;
            }
            // SAFETY: Windows has finished with this header
            unsafe { waveOutUnprepareHeader(dev, &mut **h, HEADER) };
            false
        });
        !self.queued.is_empty()
    }

    /// Stop now, dropping what's queued.
    pub fn stop(&mut self) {
        // SAFETY: reset hands every header back (marked done) before it returns
        unsafe { waveOutReset(self.dev) };
        self.busy();
    }
}

impl Drop for SoundOut {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: nothing is queued any more
        unsafe { waveOutClose(self.dev) };
    }
}
