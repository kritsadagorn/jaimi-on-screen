//! `jaimi --snap <dir>`: draw the windows with sample content into PNGs without showing anything. For checking
//! the look from a build machine; the pictures are composited over a plain "wallpaper".
//!
//! `JAIMI_LANG=th` draws the Thai interface, `JAIMI_LIGHT=1` the light look, `JAIMI_SNAP_SCALE=1.5` a scaled
//! display.

use crate::app::{Act, DEFAULT_DIAL, answer_parts, dial_rows, dither};
use crate::geo::{self, Edge, Metrics};
use crate::i18n::{self, Lang};
use crate::icons;
use crate::os::Rect;
use crate::sprite::{self, Atlas};
use crate::tr;
use crate::{AlarmRow, Bubble, ChatLine, NoteRow, Panel, Stage, ThemeDot, Zen};
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    ComponentHandle, Image, LogicalPosition, ModelRc, PhysicalSize, PlatformError, Rgba8Pixel, SharedPixelBuffer,
    VecModel,
};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

thread_local! {
    static LAST: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

pub(crate) struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        LAST.with(|l| *l.borrow_mut() = Some(w.clone()));
        Ok(w)
    }
}

/// A picture: width, height, premultiplied RGBA.
struct Pic {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Pic {
    fn wallpaper(w: usize, h: usize) -> Pic {
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let t = (x + y) as f32 / (w + h) as f32;
                let c = |a: f32, b: f32| (a + (b - a) * t) as u8;
                px.push([c(96.0, 150.0), c(118.0, 160.0), c(140.0, 150.0), 255]);
            }
        }
        Pic { w, h, px }
    }

    fn over(&mut self, top: &Pic, at: (i32, i32)) {
        for y in 0..top.h {
            for x in 0..top.w {
                let (dx, dy) = (at.0 + x as i32, at.1 + y as i32);
                if dx < 0 || dy < 0 || dx as usize >= self.w || dy as usize >= self.h {
                    continue;
                }
                let s = top.px[y * top.w + x];
                let d = &mut self.px[dy as usize * self.w + dx as usize];
                let ia = 255 - s[3] as u32;
                for i in 0..3 {
                    d[i] = (s[i] as u32 + d[i] as u32 * ia / 255).min(255) as u8;
                }
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let mut e = png::Encoder::new(std::fs::File::create(path)?, self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let data: Vec<u8> = self.px.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        e.write_header()?.write_image_data(&data)?;
        Ok(())
    }
}

/// Draw the window the last created component lives in.
fn grab(scale: f32, w: f32, h: f32) -> Pic {
    let win = LAST.with(|l| l.borrow().clone()).expect("a window");
    win.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    let size = PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32);
    win.set_size(size);
    slint::platform::update_timers_and_animations();
    let (pw, ph) = (size.width as usize, size.height as usize);
    let mut buf = vec![PremultipliedRgbaColor::default(); pw * ph];
    win.request_redraw();
    win.draw_if_needed(|r| {
        r.render(&mut buf, pw);
    });
    Pic { w: pw, h: ph, px: buf.iter().map(|p| [p.red, p.green, p.blue, p.alpha]).collect() }
}

fn framed(p: &Pic, pad: usize) -> Pic {
    let mut bg = Pic::wallpaper(p.w + 2 * pad, p.h + 2 * pad);
    bg.over(p, (pad as i32, pad as i32));
    bg
}

fn image(px: &[u8], n: u32) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(px, n, n))
}

/// Let the animations run to their end (they follow real time).
fn settle() {
    std::thread::sleep(std::time::Duration::from_millis(700));
    slint::platform::update_timers_and_animations();
}

/// Put Jaimi (already turned) at `sprite` in a window covering `win`, as the app does.
fn place(st: &Stage, win: Rect, sprite: (i32, i32), m: Metrics) {
    let s = m.s();
    st.set_view_w((win.right - win.left) as f32);
    st.set_view_h((win.bottom - win.top) as f32);
    st.set_img_x((sprite.0 - win.left) as f32);
    st.set_img_y((sprite.1 - win.top) as f32);
    st.set_img_size(s as f32);
    st.set_cx((sprite.0 + s / 2 - win.left) as f32);
    st.set_cy((sprite.1 + s / 2 - win.top) as f32);
    st.set_u(m.u);
}

fn screen(w: usize, h: usize, wa: Rect) -> Pic {
    let mut p = Pic::wallpaper(w, h);
    // the taskbar: at the top, as on the machine this was made on
    for y in 0..wa.top.max(0) as usize {
        for x in 0..w {
            p.px[y * w + x] = [32, 34, 40, 255];
        }
    }
    p
}

pub fn run(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    slint::platform::set_platform(Box::new(Headless))?;
    let lang = Lang::from_code(&std::env::var("JAIMI_LANG").unwrap_or_default());
    // translations need a window to exist first
    let first = Stage::new()?;
    i18n::set(lang);
    drop(first);
    // sample content (not app text, so not in the catalogs)
    let t = |en: &'static str, th: &'static str| if lang == Lang::Th { th } else { en };
    let atlas = Atlas::load()?;
    let scale: f32 = std::env::var("JAIMI_SNAP_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let light = std::env::var("JAIMI_LIGHT").is_ok();
    let n = atlas.meta.cell[0];
    let frames = atlas.frames("pink");
    let pal = &atlas.meta.themes["pink"];
    let accent = |i: usize| {
        let [r, g, b] = sprite::rgb(&pal.body[i]).unwrap_or([200, 200, 200]);
        slint::Color::from_rgb_u8(r, g, b)
    };
    let cell = |state: &str| atlas.meta.states[state].frames[0];
    let turned = |state: &str, turns: u8| sprite::rotate(&frames[cell(state)], n as usize, turns);
    let theme = |z: Zen<'_>| {
        z.set_accent(accent(2));
        z.set_accent_deep(accent(0));
        z.set_dark(!light);
    };
    let m = Metrics::for_scale(scale);
    let s = m.s();

    // Jaimi tucked into every edge, and out on the screen with the pointer on it
    let (sw, sh) = (720, 440);
    let wa = Rect { left: 0, top: 30, right: sw as i32, bottom: sh as i32 };
    let mut scr = screen(sw, sh, wa);
    type Shot = (Option<Edge>, i32, bool, &'static str);
    let shots: [Shot; 7] = [
        (None, 0, false, "idle"),
        (None, 1, true, "listen"),
        (Some(Edge::Bottom), 300, false, "idle"),
        (Some(Edge::Bottom), 470, true, "listen"),
        (Some(Edge::Right), 120, false, "idle"),
        (Some(Edge::Left), 260, true, "listen"),
        (Some(Edge::Top), 420, false, "idle"),
    ];
    for (edge, at, lit, state) in shots {
        let st = Stage::new()?;
        icons::install!(st);
        theme(st.global::<Zen>());
        st.show()?;
        let (win, sprite, turns) = match edge {
            None => {
                let pos = (150 + at * 140, 170);
                (geo::float_rect(pos, m), pos, 0)
            }
            Some(e) => {
                let u = if lit { m.u_peek() } else { m.u_tucked() };
                (geo::lane(e, at, wa, m), geo::sprite_at(e, at, wa, s, u), e.turns())
            }
        };
        let px = turned(state, turns);
        st.set_frame(image(&px, n));
        st.set_outline(image(&icons::outline(&px, n as usize), n));
        place(&st, win, sprite, m);
        st.set_lit(lit);
        let _ = grab(1.0, (win.right - win.left) as f32, (win.bottom - win.top) as f32);
        settle();
        let p = grab(1.0, (win.right - win.left) as f32, (win.bottom - win.top) as f32);
        scr.over(&p, (win.left, win.top));
    }
    scr.save(&dir.join("stage-edges.png"))?;

    // saying hello: half dissolved, then the sparks halfway out
    {
        let (hw, hh) = (300usize, 150usize);
        let mut scr = Pic::wallpaper(hw, hh);
        let px = turned("idle", 0);
        for (i, level) in [(0, crate::app::intro_steps() / 2), (1, crate::app::intro_steps())].into_iter().enumerate() {
            let st = Stage::new()?;
            icons::install!(st);
            theme(st.global::<Zen>());
            st.show()?;
            let pos = (40 + i as i32 * 150, 40);
            let win = geo::float_rect(pos, m);
            st.set_frame(image(&dither(&px, n as usize, level.1), n));
            place(&st, win, pos, m);
            let (w, h) = ((win.right - win.left) as f32, (win.bottom - win.top) as f32);
            let _ = grab(1.0, w, h);
            if level.0 == 1 {
                st.set_burst(true);
                let _ = grab(1.0, w, h);
                std::thread::sleep(std::time::Duration::from_millis(140));
            }
            let p = grab(1.0, w, h);
            scr.over(&p, (win.left, win.top));
        }
        scr.save(&dir.join("stage-hello.png"))?;
    }

    // the dial: in the open, and in a corner, with the pointer on a button; and turned by the wheel
    let (dw, dh) = (560, 440);
    let dwa = Rect { left: 0, top: 30, right: dw as i32, bottom: dh as i32 };
    for (name, c, hot, scroll) in [
        ("stage-dial", (dw as i32 / 2, dh as i32 / 2 + 15), 3usize, 0),
        ("stage-dial-corner", (dw as i32 - s / 2 - 14, dh as i32 - s / 2 - 14), 2, 0),
        // the name of the button at a fan's end by an edge and in a corner: kept on the screen
        ("stage-dial-left-tools", (s / 2 + 14, dh as i32 / 2 + 15), 6, 0),
        ("stage-dial-corner-tools", (dw as i32 - s / 2 - 14, dh as i32 - s / 2 - 14), 4, 0),
        // turned three notches: memory, settings and tucking in have come round
        ("stage-dial-turned", (dw as i32 / 2, dh as i32 / 2 + 15), 9, 3),
    ] {
        let st = Stage::new()?;
        icons::install!(st);
        theme(st.global::<Zen>());
        st.show()?;
        let d = geo::dial(c, dwa, m, DEFAULT_DIAL.len());
        let slots = d.slots(scroll);
        st.set_items(ModelRc::new(VecModel::from(dial_rows(&DEFAULT_DIAL, &slots))));
        st.set_ring(d.radius);
        st.set_ring_from(d.from);
        st.set_ring_span(d.span);
        let px = turned("listen", 0);
        st.set_frame(image(&px, n));
        st.set_outline(image(&icons::outline(&px, n as usize), n));
        let sprite = (c.0 - s / 2, c.1 - s / 2);
        place(&st, d.win, sprite, m);
        let (l, t, r, b) = geo::visible(d.win, dwa);
        crate::app::set_seen(&st, (l, t, r, b));
        st.set_lit(true);
        st.set_dial_open(true);
        let (w, h) = ((d.win.right - d.win.left) as f32, (d.win.bottom - d.win.top) as f32);
        let _ = grab(1.0, w, h);
        settle();
        // the pointer on one button: it grows and shows its name
        let (bx, by) = (slots[hot].dx, slots[hot].dy);
        let at = LogicalPosition::new(c.0 as f32 + bx - d.win.left as f32, c.1 as f32 + by - d.win.top as f32);
        let win = LAST.with(|l| l.borrow().clone()).expect("a window");
        win.dispatch_event(WindowEvent::PointerMoved { position: at });
        let _ = grab(1.0, w, h);
        settle();
        let p = grab(1.0, w, h);
        let mut scr = screen(dw, dh, dwa);
        scr.over(&p, (d.win.left, d.win.top));
        scr.save(&dir.join(format!("{name}.png")))?;
        let _ = PointerEventButton::Left;
    }

    // music: an arc outside the dial's, under a whole ring (a made-up cover), by an edge, and in a corner (no cover,
    // paused)
    let (dw, dh) = (560, 560);
    let dwa = Rect { left: 0, top: 30, right: dw as i32, bottom: dh as i32 };
    for (name, c, cover, playing) in [
        ("stage-dial-music", (dw as i32 / 2, 220), true, true),
        ("stage-dial-music-edge", (dw as i32 - s / 2 - 14, dh as i32 / 2), true, true),
        ("stage-dial-music-corner", (dw as i32 - s / 2 - 14, dh as i32 - s / 2 - 14), false, false),
    ] {
        let st = Stage::new()?;
        icons::install!(st);
        theme(st.global::<Zen>());
        st.show()?;
        let d = geo::dial(c, dwa, m, DEFAULT_DIAL.len());
        st.set_items(ModelRc::new(VecModel::from(dial_rows(&DEFAULT_DIAL, &d.slots(0)))));
        st.set_ring(d.radius);
        st.set_ring_from(d.from);
        st.set_ring_span(d.span);
        let px = turned("music", 0);
        st.set_frame(image(&px, n));
        st.set_outline(image(&icons::outline(&px, n as usize), n));
        let arc = geo::music_arc(c, &d, dwa, m);
        let win = geo::union(d.win, arc.bounds);
        let sprite = (c.0 - s / 2, c.1 - s / 2);
        place(&st, win, sprite, m);
        let (l, t, r, b) = geo::visible(win, dwa);
        crate::app::set_seen(&st, (l, t, r, b));
        st.set_music_dir(arc.dir);
        st.set_music_step(arc.step);
        st.set_music_ring(arc.radius);
        st.set_song(if cover { "ลาลาลอย".into() } else { "Lofi beats to relax and study to".into() });
        st.set_singer(if cover { "The TOYS · Spotify".into() } else { "Chrome".into() });
        st.set_song_playing(playing);
        // by the edge: the wheel has just turned the volume to 62 %
        st.set_volume(0.62);
        st.set_volume_shown(name == "stage-dial-music-edge");
        if cover {
            // a soft two-color square in place of a real cover
            let k = crate::os::COVER as usize;
            let mut px = vec![0u8; k * k * 4];
            for y in 0..k {
                for x in 0..k {
                    let t = (x + y) as f32 / (2 * k) as f32;
                    let mix = |a: f32, b: f32| (a + (b - a) * t) as u8;
                    px[(y * k + x) * 4..][..4].copy_from_slice(&[
                        mix(246.0, 120.0),
                        mix(190.0, 150.0),
                        mix(120.0, 210.0),
                        255,
                    ]);
                }
            }
            st.set_song_cover(image(&crate::app::music::pixel_cover(&px), crate::app::music::ART));
            st.set_has_cover(true);
        }
        st.set_lit(true);
        st.set_dial_open(true);
        st.set_card_open(true);
        let (w, h) = ((win.right - win.left) as f32, (win.bottom - win.top) as f32);
        let _ = grab(1.0, w, h);
        settle();
        let p = grab(1.0, w, h);
        let mut scr = screen(dw, dh, dwa);
        scr.over(&p, (win.left, win.top));
        scr.save(&dir.join(format!("{name}.png")))?;
    }

    let bubble = Bubble::new()?;
    icons::install!(bubble);
    theme(bubble.global::<Zen>());
    bubble.show()?;
    let acts = |a: Act, b: Option<Act>| {
        bubble.set_act0(a.label().into());
        bubble.set_icon0(a.icon().into());
        bubble.set_act1(b.map_or("", |b| b.label()).into());
        bubble.set_icon1(b.map_or("", |b| b.icon()).into());
    };
    bubble.set_mark("dict".into());
    bubble.set_heading("book".into());
    bubble.set_body("หนังสือ  (n.)\nสมุด  (n.)\nจอง  (v.)".into());
    bubble.set_foot(tr!("VOLUBILIS by Belisan (CC BY-SA 4.0)").into());
    acts(Act::Listen, Some(Act::OpenPanel));
    // the size the app reads before the first frame must already be right
    let (w0, h0) = (bubble.get_want_w(), bubble.get_want_h());
    let _ = grab(scale, w0, h0);
    if (w0, h0) != (bubble.get_want_w(), bubble.get_want_h()) {
        return Err(format!(
            "bubble size changed after drawing: {w0}x{h0} then {}x{}",
            bubble.get_want_w(),
            bubble.get_want_h()
        )
        .into());
    }
    bubble.set_shown(true);
    let _ = grab(scale, bubble.get_want_w(), bubble.get_want_h());
    settle();
    let b = grab(scale, bubble.get_want_w(), bubble.get_want_h());
    framed(&b, 16).save(&dir.join("bubble-word.png"))?;
    bubble.set_mark("bell".into());
    bubble.set_heading(tr!("Don't forget").into());
    bubble.set_body(t("Take medicine", "กินยา").into());
    bubble.set_foot("".into());
    acts(Act::Snooze, Some(Act::Dismiss));
    let b = grab(scale, bubble.get_want_w(), bubble.get_want_h());
    framed(&b, 16).save(&dir.join("bubble-alarm.png"))?;
    bubble.set_mark("heart".into());
    bubble.set_heading(tr!("Hi, I'm Jaimi").into());
    bubble.set_body(
        tr!("I'll wait at the edge of your screen. Point at me for shortcuts, click me to ask. Open me when Windows starts?").into(),
    );
    acts(Act::OpenAtStartup, Some(Act::NotNow));
    let b = grab(scale, bubble.get_want_w(), bubble.get_want_h());
    framed(&b, 16).save(&dir.join("bubble-welcome.png"))?;

    // the speech bubble, next to Jaimi on a "desktop" with something behind it (so the frosting shows)
    let (sw, sh) = (620usize, 520usize);
    let swa = Rect { left: 0, top: 30, right: sw as i32, bottom: sh as i32 };
    let desk = |jaimi: (i32, i32)| -> Pic {
        let mut p = screen(sw, sh, swa);
        // a window of some other app, to see through the glass
        for y in 90..300 {
            for x in 40..330 {
                let edge = y < 118;
                p.px[y * sw + x] = if edge {
                    [58, 64, 82, 255]
                } else if (x / 14 + y / 14) % 2 == 0 {
                    [214, 220, 228, 255]
                } else {
                    [196, 205, 216, 255]
                };
            }
        }
        for y in 150..160 {
            for x in 60..300 {
                p.px[y * sw + x] = [230, 120, 110, 255];
            }
        }
        // Jaimi, out on the screen
        let px = turned("idle", 0);
        let mut j = Pic { w: n as usize * 2, h: n as usize * 2, px: vec![[0; 4]; (n * n * 4) as usize] };
        for y in 0..(2 * n) as usize {
            for x in 0..(2 * n) as usize {
                let o = ((y / 2) * n as usize + x / 2) * 4;
                let a = px[o + 3] as u32;
                j.px[y * j.w + x] = [
                    (px[o] as u32 * a / 255) as u8,
                    (px[o + 1] as u32 * a / 255) as u8,
                    (px[o + 2] as u32 * a / 255) as u8,
                    px[o + 3],
                ];
            }
        }
        p.over(&j, jaimi);
        p
    };
    let crop = |p: &Pic, r: Rect| -> Vec<u8> {
        let mut v = Vec::with_capacity(((r.right - r.left) * (r.bottom - r.top) * 4) as usize);
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                let inside = x >= 0 && y >= 0 && (x as usize) < p.w && (y as usize) < p.h;
                let c = if inside { p.px[y as usize * p.w + x as usize] } else { [0, 0, 0, 255] };
                v.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        v
    };

    let panel = Panel::new()?;
    icons::install!(panel);
    theme(panel.global::<Zen>());
    panel.show()?;
    panel.set_avatar(image(&frames[cell("listen")], n));
    let (pw, ph) = (panel.get_want_w(), panel.get_want_h());
    // a word from the dictionary, then two everyday tools, answered for real
    let tool = |q: &str| -> Vec<ChatLine> {
        let mut random = || 7u64;
        let mut ctx = jaimi_tools::Ctx {
            lang: if lang == Lang::Th { jaimi_tools::Lang::Th } else { jaimi_tools::Lang::En },
            now: 1_796_439_600,
            offset: 25_200,
            random: &mut random,
            known: &jaimi_tools::Known::default(),
        };
        let a = jaimi_tools::run(q, &mut ctx).unwrap_or_else(|| jaimi_tools::Answer::new("(no answer)", q, ""));
        let swatch = a.swatch.map(|c| slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8));
        vec![
            ChatLine { mine: true, body: q.into(), ..Default::default() },
            ChatLine {
                title: a.title.into(),
                parts: ModelRc::new(VecModel::from(answer_parts(&a.body))),
                body: a.body.into(),
                has_swatch: swatch.is_some(),
                swatch: swatch.unwrap_or_default(),
                ..Default::default()
            },
        ]
    };
    let mut lines = vec![
        ChatLine {
            mine: true, body: t("define cat", "แมว แปลว่าอะไร").into(), ..Default::default()
        },
        ChatLine {
            title: t("cat", "แมว  maēo").into(),
            body: t("แมว  (n.)", "n. cat ; domestic cat ; house cat ; pussycat (inf.)").into(),
            note: tr!("VOLUBILIS by Belisan (CC BY-SA 4.0)").into(),
            speakable: true,
            ..Default::default()
        },
    ];
    lines.extend(tool(t("split 1,250 by 4 with 10% service", "หาร 1,250 4 คน")));
    lines.extend(tool("#f5bec8"));
    // Jaimi picks up an allergy and a birthday in passing, and offers a reminder every year
    let remembered = vec![
        ChatLine {
            mine: true, body: t("by the way, I'm allergic to shrimp", "ฉันแพ้กุ้งนะ").into(), ..Default::default()
        },
        ChatLine {
            body: tr!("I'll remember: {}.", t("allergic to shrimp", "แพ้กุ้ง")).into(),
            note: tr!("Only on this computer. The Memory page has everything.").into(),
            link: "undo-notice:1".into(),
            link_label: tr!("Don't remember").into(),
            ..Default::default()
        },
        ChatLine {
            mine: true, body: t("what should I eat?", "กินอะไรดี").into(), ..Default::default()
        },
        ChatLine {
            title: t("Khao man gai", "ข้าวมันไก่").into(),
            body: t(
                "Nothing you're allergic to or don't eat · ask again for another idea",
                "ไม่มีของที่คุณแพ้หรือไม่กิน · ถามอีกครั้งเพื่อสุ่มเมนูใหม่",
            )
            .into(),
            note: tr!("With what you told me").into(),
            ..Default::default()
        },
        ChatLine {
            mine: true, body: t("mom's birthday is 12 August", "วันเกิดแม่ 12 สิงหา").into(), ..Default::default()
        },
        ChatLine {
            body: tr!("I'll remember: {}.", t("mom's birthday is 12 Aug", "วันเกิดแม่ 12 ส.ค.")).into(),
            note: tr!("Only on this computer. The Memory page has everything.").into(),
            link: "undo-notice:2".into(),
            link_label: tr!("Don't remember").into(),
            ..Default::default()
        },
        ChatLine {
            body: tr!("Want me to remind you a day before, every year?").into(),
            link: "yearly:x".into(),
            link_label: tr!("Remind me every year").into(),
            ..Default::default()
        },
    ];
    // a tax sum both ways, with the offer to keep it as a skill
    let mut keep = tool(t("vat 5000 wht 3%", "vat 5000 หัก 3%"));
    if let Some(l) = keep.last_mut() {
        l.link = "skill-keep".into();
        l.link_label = tr!("Keep as a skill").into();
    }
    panel.set_alarms(ModelRc::new(VecModel::from(vec![
        AlarmRow {
            id: 1,
            time: "20:30".into(),
            what: format!("{} · {}", t("Take medicine", "กินยา"), tr!("every day")).into(),
        },
        AlarmRow { id: 2, time: "21:05".into(), what: tr!("Timer, {}", tr!("{} min", 25)).into() },
    ])));
    let strings =
        |v: &[&str]| ModelRc::new(VecModel::from(v.iter().map(|x| slint::SharedString::from(*x)).collect::<Vec<_>>()));
    panel.set_shopping(if i18n::current() == Lang::Th {
        strings(&["นม", "ไข่ไก่"])
    } else {
        strings(&["milk", "eggs"])
    });
    panel.set_todo(strings(&[t("Send the report", "ส่งรายงาน")]));
    panel.set_notes(ModelRc::new(VecModel::from(vec![NoteRow {
        day: "4/12".into(),
        text: t("Buy milk on the way home", "ซื้อนมก่อนกลับบ้าน").into(),
    }])));
    panel.set_fav_text(t("books ++\ncoffee +\nhorror movies -", "หนังสือ ++\nกาแฟ +\nหนังสยองขวัญ -").into());
    panel.set_note_text(
        t(
            "Call you Sam\nAllergic to shrimp\nYour mom's birthday is 12 Aug\nYour partner is Mint\nYour partner is allergic to crab",
            "เรียกคุณว่า แซม\nแพ้กุ้ง\nวันเกิดแม่ 12 ส.ค.\nแฟนชื่อ ขนุน\nแฟนแพ้ปู",
        )
        .into(),
    );
    panel.set_words_count(12);
    panel.set_learn(true);
    panel.set_share_memory(true);
    panel.set_notice(true);
    panel.set_auto_tuck(true);
    panel.set_fps(2);
    let themes: Vec<ThemeDot> = sprite::THEMES
        .iter()
        .map(|t| {
            let [r, g, b] = atlas.meta.themes.get(*t).and_then(|p| sprite::rgb(&p.body[2])).unwrap_or([200, 200, 200]);
            ThemeDot { name: (*t).into(), color: slint::Color::from_rgb_u8(r, g, b) }
        })
        .collect();
    panel.set_themes(ModelRc::new(VecModel::from(themes)));
    panel.set_theme("pink".into());
    // the AI on this computer, chosen and downloaded
    panel.set_provider(1);
    let models: Vec<slint::SharedString> =
        ["Typhoon 2.5 4B, 2.5 GB", "Qwen3.5 2B, 1.3 GB", "Qwen3.5 0.8B, 533 MB"].into_iter().map(Into::into).collect();
    panel.set_local_models(ModelRc::new(VecModel::from(models)));
    panel.set_local_model(0);
    panel.set_local_state(2);
    panel.set_local_status(
        format!(
            "{} {}",
            tr!("Best at Thai."),
            tr!("Ready. Answers are written on this computer; nothing you ask leaves it. Small AIs can get facts wrong, so check what matters.")
        )
        .into(),
    );
    panel.set_key_status(tr!("Key saved in Windows Credential Manager, never in a file.").into());
    panel.set_model_hint(tr!("Model (empty = claude-opus-5-5)").into());
    panel.set_dict_status(tr!("Dictionary: {} (VOLUBILIS Thai-English, CC BY-SA 4.0)", "volubilis.jdict").into());
    panel.set_typing_state(0);
    panel.set_typing_status(
        tr!(
            "Speak instead of typing (Thai for now). Needs a one-time download of {} MB; then it works offline.",
            jaimi_voice::THAI.download_size() / 1_000_000
        )
        .into(),
    );
    panel.set_hotkeys(
        [
            ("Ctrl+Alt+J", tr!("Ask Jaimi")),
            ("Ctrl+Alt+D", tr!("Look up the selected word")),
            ("Ctrl+Alt+S", tr!("Read the selected text aloud (again to stop)")),
            ("Ctrl+Alt+K", tr!("Fix text typed with the wrong keyboard language")),
            ("Ctrl+Alt+Space", tr!("Speak instead of typing (again to stop)")),
        ]
        .iter()
        .map(|(k, v)| format!("{k}  {v}"))
        .collect::<Vec<_>>()
        .join("\n")
        .into(),
    );
    panel.set_talks_to(tr!("Nobody. Everything runs on this computer.").into());
    panel.set_language(if lang == Lang::Th { 1 } else { 0 });
    panel.set_autostart(true);
    panel.set_start_sound(true);
    panel.set_version(tr!("Jaimi {}, open source", env!("CARGO_PKG_VERSION")).into());
    // skills a user made
    let skill = |name: &str, call: &str| crate::SkillRow { name: name.into(), call: call.into(), about: "".into() };
    panel.set_skills(ModelRc::new(VecModel::from(if lang == Lang::Th {
        vec![
            skill("ค่าคอมประกัน", "ค่าคอม 5000 สุขภาพ"),
            skill("ค่าโอที", "โอที 25000 3 วันหยุด"),
            skill("หารค่าอาหาร", "หารบิล 1200 4"),
        ]
    } else {
        vec![
            skill("Insurance commission", "commission 5000 health"),
            skill("Overtime pay", "overtime 25000 3 holiday"),
            skill("Split the bill", "split bill 1200 4"),
        ]
    })));

    // (name, page, with chat lines, Jaimi's top-left on the desktop)
    let shots: [(&str, i32, bool, (i32, i32)); 19] = [
        ("panel-start", 0, false, (520, 400)),
        ("panel-listening", 0, false, (520, 400)),
        ("panel-ask", 0, true, (520, 400)),
        ("panel-tools", 4, false, (520, 400)),
        ("panel-skills", 4, false, (520, 400)),
        ("panel-reminders", 1, false, (520, 400)),
        ("panel-memory", 2, false, (520, 400)),
        ("panel-settings", 3, false, (520, 400)),
        ("panel-settings-look", 3, false, (520, 400)),
        ("panel-settings-voice", 3, false, (520, 400)),
        ("panel-settings-voices", 3, false, (520, 400)),
        ("panel-settings-own-voices", 3, false, (520, 400)),
        ("panel-settings-ai", 3, false, (520, 400)),
        ("panel-settings-ai-models", 3, false, (520, 400)),
        ("panel-settings-about", 3, false, (520, 400)),
        ("panel-start-topleft", 0, false, (36, 60)),
        ("panel-long-message", 0, true, (520, 400)),
        ("panel-remembered", 0, true, (520, 400)),
        ("panel-keep-skill", 0, true, (520, 400)),
    ];
    let px1 = |v: f32| (v * scale).round() as i32;
    for (name, page, chat, jaimi) in shots {
        panel.set_shown(false);
        panel.set_page(page);
        let shown = match (chat, name) {
            (_, "panel-remembered") => remembered.clone(),
            (_, "panel-keep-skill") => keep.clone(),
            (true, _) => lines.clone(),
            _ => vec![],
        };
        panel.set_lines(ModelRc::new(VecModel::from(shown)));
        panel.set_listening(name == "panel-listening");
        // a long message wraps in the box (voice typing writes whole sentences)
        panel.set_draft(match name {
            "panel-long-message" => tr!("remind me to call the dentist about moving my appointment to next Friday afternoon, and to bring the insurance card and the old x-ray").into(),
            _ => "".into(),
        });
        panel.set_open_select(match name {
            "panel-settings-voices" | "panel-settings-own-voices" => 1,
            "panel-settings-ai-models" => 3,
            _ => -1,
        });
        panel.set_settings_tab(match name {
            "panel-settings-look" => 1,
            "panel-settings-voice" | "panel-settings-voices" | "panel-settings-own-voices" => 2,
            "panel-settings-ai" | "panel-settings-ai-models" => 3,
            "panel-settings-about" => 4,
            _ => 0,
        });
        panel.set_mic_level(if name == "panel-listening" { 0.6 } else { 0.0 });
        panel.set_tool_tab(if name == "panel-skills" { 0 } else { 1 });
        own_voices(&panel, matches!(name, "panel-settings-voices" | "panel-settings-own-voices"));
        let mut scr = desk(jaimi);
        let r = Rect { left: jaimi.0, top: jaimi.1, right: jaimi.0 + 2 * n as i32, bottom: jaimi.1 + 2 * n as i32 };
        let d = geo::SpeechDims {
            win_h: px1(ph),
            tip_left: px1(panel.get_side()),
            tip_right: px1(panel.get_card_x() + panel.get_card_w() + panel.get_tail_w()),
            card_top: px1(panel.get_card_top()),
            max_h: px1(panel.get_max_h()),
            gap: px1(8.0),
            anchor: px1(26.0),
        };
        let sp = geo::speech(r, swa, &d);
        panel.set_tail_left(sp.tail_left);
        panel.set_grow_up(sp.grow_up);
        panel.set_tail_y(sp.tail_y as f32 / scale);
        let area = Rect {
            left: sp.x + px1(panel.get_card_x()),
            top: sp.y + px1(panel.get_card_top()),
            right: sp.x + px1(panel.get_card_x() + panel.get_card_w()),
            bottom: sp.y + px1(panel.get_card_top() + panel.get_max_h()),
        };
        let (aw, ah) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
        let glass = crate::frost::frosted(&crop(&scr, area), aw as usize, ah as usize, 0.0);
        panel.global::<Zen>().set_blur(true);
        panel.set_backdrop(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&glass, aw, ah)));
        let _ = grab(scale, pw, ph);
        panel.set_shown(true);
        let _ = grab(scale, pw, ph);
        settle();
        let _ = grab(scale, pw, ph);
        if name == "panel-settings-voices" {
            panel.invoke_settings_end(0.0);
        }
        if name == "panel-remembered" {
            panel.invoke_scroll_end();
        }
        if name == "panel-settings-own-voices" {
            panel.invoke_settings_end(10_000.0); // back at the top
        }
        settle();
        let p = grab(scale, pw, ph);
        scr.over(&p, (sp.x, sp.y));
        scr.save(&dir.join(format!("{name}.png")))?;
    }
    Ok(())
}

/// Jaimi's own voices in the settings: not downloaded yet (nothing to pick), or on the computer (Paradee and Serena
/// chosen).
fn own_voices(panel: &Panel, ready: bool) {
    let (own_th, own_en) = if ready { crate::app::own_voice::voices() } else { (vec![], vec![]) };
    let list = |own: Vec<(String, String)>| {
        let names: Vec<slint::SharedString> = if own.is_empty() {
            vec![]
        } else {
            std::iter::once(tr!("Automatic").to_string())
                .chain(own.into_iter().map(|(_, l)| l))
                .map(Into::into)
                .collect()
        };
        ModelRc::new(VecModel::from(names))
    };
    panel.set_thai_voices(list(own_th));
    panel.set_english_voices(list(own_en));
    panel.set_thai_voice(if ready { 1 } else { 0 });
    panel.set_english_voice(if ready { 1 } else { 0 });
    panel.set_own_voice_state(if ready { 2 } else { 0 });
    panel.set_own_voice_status(
        if ready {
            tr!("Ready. The sound is made on this computer; nothing is sent anywhere.").to_string()
        } else {
            tr!(
                "Cute voices that read Thai and English on this computer. A one-time download of {} MB.",
                crate::app::own_voice::download_mb()
            )
        }
        .into(),
    );
    panel.set_voice_status(
        if ready {
            tr!("English inside Thai text is read with the English voice.")
        } else {
            tr!("Jaimi reads aloud with its own voices, a one-time download below.")
        }
        .into(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::SharedString;
    use slint::platform::Key;

    /// Up and Down in the chat box reach the app before the text box moves its cursor; the cursor then sits after
    /// the message put there. When the app says no (nothing to step to), the text box gets the key as usual.
    #[test]
    fn chat_box_up_and_down_ask_the_app() {
        let _ = slint::platform::set_platform(Box::new(Headless));
        let p = Panel::new().unwrap();
        p.show().unwrap();
        let win = LAST.with(|l| l.borrow().clone()).unwrap();
        win.set_size(PhysicalSize::new(420, 560));
        let asked = Rc::new(RefCell::new(vec![]));
        let (a, pw) = (asked.clone(), p.as_weak());
        p.on_recall(move |back| {
            a.borrow_mut().push(back);
            if back {
                pw.unwrap().set_draft("timer 5 min".into());
            }
            back
        });
        p.set_draft("half".into());
        p.invoke_focus_ask();
        let key = |text: SharedString| {
            win.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            win.dispatch_event(WindowEvent::KeyReleased { text });
        };
        key(Key::UpArrow.into());
        assert_eq!(p.get_draft(), "timer 5 min");
        // typing goes on at the end
        key("s".into());
        assert_eq!(p.get_draft(), "timer 5 mins");
        key(Key::DownArrow.into());
        assert_eq!(*asked.borrow(), [true, false]);
        assert_eq!(p.get_draft(), "timer 5 mins");
    }

    /// Enter sends what is in the box; Shift+Enter starts a new line in it instead.
    #[test]
    fn chat_box_enter_sends_and_shift_enter_breaks_the_line() {
        let _ = slint::platform::set_platform(Box::new(Headless));
        let p = Panel::new().unwrap();
        p.show().unwrap();
        let win = LAST.with(|l| l.borrow().clone()).unwrap();
        win.set_size(PhysicalSize::new(420, 560));
        let sent = Rc::new(RefCell::new(vec![]));
        let s = sent.clone();
        p.on_submit(move |t| s.borrow_mut().push(t.to_string()));
        p.set_draft("buy".into());
        p.invoke_focus_ask();
        let press = |text: SharedString| win.dispatch_event(WindowEvent::KeyPressed { text });
        let release = |text: SharedString| win.dispatch_event(WindowEvent::KeyReleased { text });
        press(Key::Shift.into());
        press(Key::Return.into());
        release(Key::Return.into());
        release(Key::Shift.into());
        assert!(sent.borrow().is_empty());
        assert_eq!(p.get_draft(), "buy\n");
        press("x".into());
        release("x".into());
        press(Key::Return.into());
        release(Key::Return.into());
        assert_eq!(*sent.borrow(), ["buy\nx"]);
    }
}
