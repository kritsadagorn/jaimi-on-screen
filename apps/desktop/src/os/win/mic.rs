//! The microphone, for voice typing: 16 kHz mono through the classic waveIn API (Windows converts from whatever the
//! device records). Sound goes to a callback on a capture thread and nowhere else; nothing is saved. The microphone
//! is open only between `Mic::start` and `stop` (Windows shows its microphone icon in the taskbar meanwhile).

use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Media::Audio::{
    CALLBACK_EVENT, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveInAddBuffer,
    waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const RATE: u32 = 16_000;
/// A tenth of a second per buffer, four buffers queued.
const CHUNK: usize = RATE as usize / 10;
const BUFFERS: usize = 4;

pub struct Mic {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Mic {
    /// Open the default microphone. `on_sound` gets each tenth of a second (mono, -1..1) on the capture thread and
    /// returns false to stop. Fails when there is no microphone.
    pub fn start(mut on_sound: impl FnMut(&[f32]) -> bool + Send + 'static) -> Result<Mic, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("jaimi-mic".into())
            .spawn(move || {
                // SAFETY: the device, its event and the buffers live on this thread from open to close; the buffers
                // and headers stay put (boxed slices) while Windows fills them.
                unsafe { capture(&flag, &tx, &mut on_sound) }
            })
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(())) => Ok(Mic { stop, thread: Some(thread) }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err("the microphone thread ended".into()),
        }
    }

    /// Close the microphone (waits for the capture thread, a fraction of a second at most).
    pub fn stop(mut self) {
        self.close();
    }

    fn close(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.close();
    }
}

unsafe fn capture(
    stop: &AtomicBool,
    ready: &mpsc::Sender<Result<(), String>>,
    on_sound: &mut dyn FnMut(&[f32]) -> bool,
) {
    unsafe {
        let event: HANDLE = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
        if event.is_null() {
            let _ = ready.send(Err("no event".into()));
            return;
        }
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut dev: HWAVEIN = null_mut();
        let r = waveInOpen(&mut dev, WAVE_MAPPER, &format, event as usize, 0, CALLBACK_EVENT);
        if r != 0 {
            CloseHandle(event);
            let _ = ready.send(Err(format!("no microphone (waveInOpen {r})")));
            return;
        }
        let mut data: Box<[[i16; CHUNK]]> = vec![[0i16; CHUNK]; BUFFERS].into_boxed_slice();
        let mut headers: Box<[WAVEHDR]> = vec![WAVEHDR::default(); BUFFERS].into_boxed_slice();
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        for (h, d) in headers.iter_mut().zip(data.iter_mut()) {
            h.lpData = d.as_mut_ptr().cast();
            h.dwBufferLength = (CHUNK * 2) as u32;
            waveInPrepareHeader(dev, h, size);
            waveInAddBuffer(dev, h, size);
        }
        waveInStart(dev);
        let _ = ready.send(Ok(()));

        // buffers come back in the order they were queued
        let mut next = 0;
        let mut samples = Vec::with_capacity(CHUNK);
        'run: while !stop.load(Ordering::Relaxed) {
            WaitForSingleObject(event, 200);
            loop {
                let h = &mut headers[next];
                if h.dwFlags & WHDR_DONE == 0 {
                    break;
                }
                let n = (h.dwBytesRecorded as usize / 2).min(CHUNK);
                samples.clear();
                samples.extend(data[next][..n].iter().map(|&s| f32::from(s) / 32_768.0));
                let more = n == 0 || on_sound(&samples);
                if !more || stop.load(Ordering::Relaxed) {
                    break 'run;
                }
                h.dwFlags &= !WHDR_DONE;
                waveInAddBuffer(dev, h, size);
                next = (next + 1) % BUFFERS;
            }
        }
        // hand back every buffer, then let go of the device
        waveInReset(dev);
        for h in headers.iter_mut() {
            waveInUnprepareHeader(dev, h, size);
        }
        waveInClose(dev);
        CloseHandle(event);
    }
}
