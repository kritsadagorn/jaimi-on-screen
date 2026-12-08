//! Music: what plays in any app (Spotify, a YouTube tab, any player Windows' media controls know), Jaimi's
//! headphones while it plays, and the music arc outside the dial's with previous, play/pause (the cover) and next.
//! The song is only shown, never kept or sent anywhere.

use super::*;

impl App {
    /// Start or stop watching what plays (Settings, "Show what's playing").
    pub(super) fn watch_music(&self) {
        os::watch_music(self.cfg.borrow().music);
    }

    pub(super) fn on_music(&self, now: Option<os::NowPlaying>) {
        let had = self.music.borrow().is_some();
        let st = &self.stage;
        if let Some(n) = &now {
            st.set_song(n.title.clone().into());
            st.set_singer(singer_line(n).into());
            st.set_song_playing(n.playing);
            let cover = n.cover.as_deref().filter(|c| c.len() == (os::COVER * os::COVER * 4) as usize);
            st.set_has_cover(cover.is_some());
            if let Some(c) = cover {
                let px = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixel_cover(c), ART, ART);
                st.set_song_cover(Image::from_rgba8(px));
            }
        }
        *self.music.borrow_mut() = now;
        let has = self.music.borrow().is_some();
        if had != has && self.flags.dial_open.get() {
            self.apply_view();
            self.stage.set_card_open(has);
        }
        self.refresh_state();
    }

    /// Something is playing (and Jaimi may show it).
    pub(super) fn music_playing(&self) -> bool {
        self.cfg.borrow().music && self.music.borrow().as_ref().is_some_and(|n| n.playing)
    }

    /// The music arc opens with the dial: there's a song to show.
    pub(super) fn has_song(&self) -> bool {
        self.cfg.borrow().music && self.music.borrow().is_some()
    }

    /// The wheel on the music ring: the computer's volume, 4 % a notch (up is louder).
    pub(super) fn music_wheel(&self, delta: f32) {
        self.dial_seen.set(Instant::now());
        let acc = self.volume_wheel.get() + delta;
        let notches = (acc / 48.0).trunc();
        self.volume_wheel.set(acc - notches * 48.0);
        if notches != 0.0 {
            os::music_volume(notches * 0.04);
        }
    }

    /// The new volume: shown on the ring for a moment, in the song's place.
    pub(super) fn on_volume(&self, percent: u8) {
        self.stage.set_volume(percent as f32 / 100.0);
        self.stage.set_volume_shown(true);
        let w = self.weak();
        self.volume_timer.start(TimerMode::SingleShot, Duration::from_millis(1400), move || {
            if let Some(a) = w.upgrade() {
                a.stage.set_volume_shown(false);
            }
        });
    }

    /// A button on the music arc.
    pub(super) fn music_button(&self, id: &str) {
        let m = match id {
            "prev" => Media::Previous,
            "next" => Media::Next,
            _ => Media::PlayPause,
        };
        self.press_media(m);
        self.dial_seen.set(Instant::now());
        // show the change at once; the app's own word follows in a moment
        if m == Media::PlayPause {
            let playing = {
                let mut music = self.music.borrow_mut();
                let Some(n) = music.as_mut() else { return };
                n.playing = !n.playing;
                n.playing
            };
            self.stage.set_song_playing(playing);
            self.refresh_state();
        }
    }

    /// Previous, play/pause or next in the app that plays; the media key when no app says it plays. False when
    /// neither works on this computer.
    pub(super) fn press_media(&self, m: Media) -> bool {
        os::music_press(m) || os::media_key(m)
    }
}

/// The cover in pixels like Jaimi's: this many across, drawn pixelated.
pub(crate) const ART: u32 = 16;

/// A cover (`os::COVER` square, RGBA) as a round pixel-art disc, `ART` across: each pixel the average of its block,
/// and the corners outside the circle clear.
pub(crate) fn pixel_cover(c: &[u8]) -> Vec<u8> {
    let (k, a) = (os::COVER as usize, ART as usize);
    let block = k / a;
    let mut out = vec![0u8; a * a * 4];
    for y in 0..a {
        for x in 0..a {
            let (dx, dy) = (x as f32 + 0.5 - a as f32 / 2.0, y as f32 + 0.5 - a as f32 / 2.0);
            if dx.hypot(dy) > a as f32 / 2.0 {
                continue;
            }
            let mut sum = [0u32; 4];
            for by in 0..block {
                for bx in 0..block {
                    let i = ((y * block + by) * k + x * block + bx) * 4;
                    for (s, v) in sum.iter_mut().zip(&c[i..i + 4]) {
                        *s += u32::from(*v);
                    }
                }
            }
            let n = (block * block) as u32;
            let o = (y * a + x) * 4;
            out[o..o + 3].copy_from_slice(&[(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8]);
            out[o + 3] = 255;
        }
    }
    out
}

/// "Artist · App", or whichever of them there is.
fn singer_line(n: &os::NowPlaying) -> String {
    match (n.artist.trim(), n.app.trim()) {
        ("", app) => app.to_string(),
        (who, "") => who.to_string(),
        (who, app) => format!("{who} · {app}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cover_as_a_pixel_disc() {
        let k = os::COVER as usize;
        // left half red, right half blue
        let mut c = vec![0u8; k * k * 4];
        for (i, p) in c.chunks_mut(4).enumerate() {
            p.copy_from_slice(if i % k < k / 2 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
        }
        let d = pixel_cover(&c);
        let a = ART as usize;
        assert_eq!(d.len(), a * a * 4);
        let at = |x: usize, y: usize| &d[(y * a + x) * 4..][..4];
        assert_eq!(at(0, 0)[3], 0, "the corners are clear");
        assert_eq!(at(a - 1, a - 1)[3], 0);
        assert_eq!(at(2, a / 2), [255, 0, 0, 255]);
        assert_eq!(at(a - 3, a / 2), [0, 0, 255, 255]);
        assert_eq!(at(a / 2, 0)[3], 255, "the circle reaches the edge");
    }

    #[test]
    fn who_sings_and_where() {
        let n = |artist: &str, app: &str| os::NowPlaying {
            title: "Song".into(),
            artist: artist.into(),
            app: app.into(),
            ..Default::default()
        };
        assert_eq!(singer_line(&n("Phum Viphurit", "Spotify")), "Phum Viphurit · Spotify");
        assert_eq!(singer_line(&n("", "Chrome")), "Chrome");
        assert_eq!(singer_line(&n("Someone", "")), "Someone");
    }
}
