// SPDX-License-Identifier: MIT
//! Live analyser. A time column contains the player's existing 24 logarithmic bands, never audio samples.
//! The 3DS sees one 128 × 32 RGB565 texture, updated at most 16 times per second while playing.
use crate::{
    art::{self, records},
    build,
    model::{Now, Playing},
    skin::Pen,
};
use alloc::vec::Vec;
use ft_draw::{Align, Blend, Fill, Font, List, Rect, Rgba, Sprite, Tex, Upload};

const TIME: Tex = Tex(20); // 19 is CD+G, 32 and above are album sleeves.
const WIDTH: usize = 128;
const RATE: u64 = 16;

#[derive(Default)]
pub struct History {
    ring: Vec<[u8; 24]>,
    tail: usize,
    last: Option<(u32, u64)>,
    dirty: bool,
    uploaded: Option<u16>,
}
impl History {
    /// Advance by *playback* time. Do not smear a previous song across a skip, a backwards seek or an intermission.
    pub fn step(&mut self, now: Now<'_>, bands: [u8; 24]) -> bool {
        if self.ring.is_empty() {
            if self.ring.try_reserve_exact(WIDTH).is_err() {
                return false;
            }
            self.ring.resize(WIDTH, [0; 24]);
            self.dirty = true;
        }
        let tick = u64::from(now.ms) * RATE / 1000;
        let gap = self.last.and_then(|(id, t)| (id == now.id).then_some(t)).and_then(|t| tick.checked_sub(t));
        // Audio can finish a block after the last displayed frame. Pause and
        // the brief loading state on resume must preserve the same continuous
        // interval as playback. Keep the last *heard* tick as anchor, so small
        // changes cannot accumulate into an undetected seek while paused.
        let continuous = gap.filter(|n| *n <= 5);
        if now.state != Playing::Yes {
            if self.last.is_some() && (now.state == Playing::Nothing || continuous.is_none()) {
                self.last = None;
                self.tail = 0;
                self.ring.fill([0; 24]);
                self.dirty = true;
                return true;
            }
            return false;
        }
        if continuous == Some(0) {
            // A short drum transient between columns must not disappear.
            for (v, b) in self.ring[(self.tail + WIDTH - 1) % WIDTH].iter_mut().zip(bands) {
                *v = (*v).max(b);
            }
            return false;
        }
        let n = match continuous {
            Some(n) => n as usize,
            None => {
                self.tail = 0;
                self.ring.fill([0; 24]);
                1
            }
        };
        for _ in 0..n {
            self.ring[self.tail] = bands;
            self.tail = (self.tail + 1) % WIDTH;
        }
        self.last = Some((now.id, tick));
        self.dirty = true;
        true
    }
    pub fn upload(&mut self, group: u16, show: bool, settled: bool, to: &mut Vec<Upload>) {
        if !show {
            if settled && !self.ring.is_empty() {
                if self.uploaded.is_some() {
                    to.push(Upload { tex: TIME, what: Fill::Drop });
                }
                *self = Self::default();
            }
            return;
        }
        if self.ring.is_empty() || !self.dirty && self.uploaded == Some(group) {
            return;
        }
        let smooth = |g| {
            !matches!(
                g,
                art::ARCADE
                    | art::MATRIX
                    | art::AMP
                    | art::MATTE
                    | art::TUBE
                    | art::CLEAR
                    | art::WHEEL
                    | art::WHEELBLACK
                    | art::PULSE
                    | art::METRO
            )
        };
        if self.uploaded.is_none_or(|previous| smooth(previous) != smooth(group)) {
            to.push(Upload { tex: TIME, what: Fill::Make { w: 128, h: 32, clear: false, smooth: smooth(group) } });
        }
        self.uploaded = Some(group);
        self.dirty = false;
        let (_, [_, _, ground, grid, a, b, peak, _]) = records::profile(group);
        let colors = [ground, grid, a, b, peak].map(|c| Rgba::hex(c).0);
        let ramp: [u16; 256] = core::array::from_fn(|v| {
            let i = v >> 6;
            let f = v & 63;
            let channel = |j: usize| ((colors[i][j] as usize * (64 - f) + colors[i + 1][j] as usize * f) >> 6) as u16;
            (channel(0) >> 3) << 11 | (channel(1) >> 2) << 5 | channel(2) >> 3
        });
        // Extend the first and last row into the unused texels for linear filtering.
        let tiles = ft_draw::tiled(WIDTH, 32, |x, y| {
            let value = self.ring[(self.tail + x) % WIDTH][27 - y.clamp(4, 27)];
            ramp[value as usize]
        });
        to.push(Upload { tex: TIME, what: Fill::Part { x: 0, y: 0, w: 128, h: 32, tiles } });
    }
}

fn bar(l: &mut List, x: f32, y: f32, w: f32, h: f32, ink: Rgba) {
    if w > 0.0 && h > 0.0 {
        l.rect(Rect::new(x, y, w, h), ink, 0.0);
    }
}
fn text(p: &mut Pen, x: f32, y: f32, width: f32, ink: Rgba, value: &str) {
    p.letters.label(p.list, Font::Small, Rect::new(x, y - 7., width, 14.), Align::Middle, ink, value);
}
/// A continuous strip through the PCM samples. Adjacent segments share endpoints, including steep slopes.
fn trace(l: &mut List, area: Rect, wave: &[u8], c: Rgba) {
    let dx = area.w / wave.len().saturating_sub(1).max(1) as f32;
    let y = |i: usize| area.y + 1.5 + (255 - wave[i]) as f32 * ((area.h - 3.) / 255.);
    let mut right = [(area.x, 0.0); 2];
    let mut previous = 0.;
    for i in 0..wave.len() {
        let x = area.x + dx * i as f32;
        let here = y(i);
        let slope = if i + 1 < wave.len() { (y(i + 1) - here) / dx } else { previous };
        let tilt = if i == 0 { slope } else { (previous + slope) * 0.5 };
        let drift = (tilt * 0.39).clamp(-0.78, 0.78);
        let top = (x + drift, here - 0.81);
        let bottom = (x - drift, here + 0.81);
        if i > 0 {
            l.quad(Tex::NONE, Blend::Alpha, [right[0], top, right[1], bottom], [(0., 0.); 4], [c; 4], [0.; 4]);
        }
        right = [top, bottom];
        previous = slope;
    }
}
fn vu(l: &mut List, r: Rect, value: u8, vertical: bool, inks: [Rgba; 3]) {
    let n = if vertical { 16 } else { 12 };
    let lit = (value as usize * n).div_ceil(255);
    for i in 0..n {
        let c = if i >= lit {
            inks[0]
        } else if i + 2 >= n {
            inks[2]
        } else {
            inks[1]
        };
        if vertical {
            let step = r.h / n as f32;
            bar(l, r.x, r.y + r.h - (i + 1) as f32 * step, r.w, step - 1., c);
        } else {
            let step = r.w / n as f32;
            bar(l, r.x + i as f32 * step, r.y, step - 1., r.h, c);
        }
    }
}
fn plot(kind: u8) -> Rect {
    match kind {
        0 => Rect::new(43., 44., 314., 96.),
        1 => Rect::new(43., 110., 314., 96.),
        2 => Rect::new(42., 79., 315., 96.),
        _ => Rect::new(40., 52., 196., 144.),
    }
}
#[allow(clippy::too_many_arguments)]
fn panel(p: &mut Pen, group: u16, left: &[u8], right: &[u8], levels: [u8; 2], bars: Option<(&[u8; 24], &[u8; 24])>) {
    let Some(frame) = records::panel(group, true) else {
        return;
    };
    let (kind, colors) = records::profile(group);
    let [_, _, ground, grid, a, b, top, ink] = colors.map(Rgba::hex);
    build::behind(p.list, &frame, 0.0);
    let field = plot(kind);
    let x = field.x;
    let y = field.y;
    let w = field.w;
    let h = field.h;
    let end = x + w;
    let foot = y + h;
    if let Some((bands, peaks)) = bars {
        columns(p, group, field, bands, peaks, [grid, a, b, top, ink]);
    } else {
        let map = Sprite { tex: TIME, x: 0, y: 4, w: 128, h: 24, scale: 1 };
        p.list.stretch(&map, field, Rgba::WHITE, 0.0);
        // Logarithmic frequency edges, matching ft-dsp's 50 * 320^(i/24).
        for (t, name) in [(0., "16k"), (0.24, "4k"), (0.48, "1k"), (0.72, "250"), (1., "50")] {
            let v = libm::roundf(y + t * h);
            let baseline = v.clamp(y + 1., foot - 1.);
            text(p, x - 24., baseline, 20., ink, name);
            bar(p.list, x - 3., v, 3., 1., ink);
            if t > 0. && t < 1. {
                bar(p.list, x, v, w, 1., ink.fade(0.14));
            }
        }
        for i in 0..=8 {
            let u = libm::roundf(x + i as f32 * w / 8.);
            bar(p.list, u, foot, 1., 3., ink);
            if i > 0 && i < 8 {
                bar(p.list, u, y, 1., h, ink.fade(if i == 4 { 0.2 } else { 0.09 }));
            }
        }
        bar(p.list, end - 1., y, 1., h, top.fade(0.81));
        // A compact key for the history's relative intensities. These decks already have stereo VUs above.
        if kind == 1 {
            let stops = [ground, grid, a, b, top];
            for i in 0..4 {
                let v = foot - (i + 1) as f32 * h * 0.25;
                p.list.quad(
                    Tex::NONE,
                    Blend::Alpha,
                    [(364., v), (375., v), (364., v + h * 0.25), (375., v + h * 0.25)],
                    [(0., 0.); 4],
                    [stops[i + 1], stops[i + 1], stops[i], stops[i]],
                    [0.; 4],
                );
            }
            for i in 0..=8 {
                bar(p.list, 376., foot - i as f32 * h / 8., if i % 2 == 0 { 4. } else { 2. }, 1., ink);
            }
        }
    }
    for (j, (signal, c)) in [(left, a), (right, b)].into_iter().enumerate() {
        let k = j as f32;
        let letters = ["L", "R"][j];
        let level = levels[j];
        let inks = [grid, c, top];
        if kind != 3 && (kind != 1 || bars.is_some()) {
            vu(p.list, Rect::new(363. + 9. * k, y, 6., h), level, true, inks);
        }
        let scope = match kind {
            0 => {
                let u = 19. + 186. * k;
                text(p, u + 1., 191., 17., c, letters);
                Rect::new(u + 20., 171., 153., 40.)
            }
            1 => {
                let v = 38. + k * 28.;
                text(p, 21., v + 10., 16., c, letters);
                vu(p.list, Rect::new(325., v + 5., 48., 10.), level, false, inks);
                Rect::new(40., v, 279., 20.)
            }
            2 => {
                let u = 18. + 186. * k;
                text(p, u + 1., 203., 17., ink, letters);
                Rect::new(u + 20., 191., 155., 24.)
            }
            _ => {
                let v = 41. + 88. * k;
                text(p, 260., v + 63., 15., ink, letters);
                vu(p.list, Rect::new(278., v + 59., 96., 9.), level, false, inks);
                Rect::new(265., v + 13., 106., 40.)
            }
        };
        trace(p.list, scope, signal, c);
    }
}
pub fn history(p: &mut Pen, group: u16, left: &[u8], right: &[u8], levels: [u8; 2]) {
    panel(p, group, left, right, levels, None);
}
pub fn analyser(
    p: &mut Pen,
    group: u16,
    left: &[u8],
    right: &[u8],
    bands: &[u8; 24],
    peaks: &[u8; 24],
    levels: [u8; 2],
) {
    panel(p, group, left, right, levels, Some((bands, peaks)));
}

fn columns(p: &mut Pen, group: u16, r: Rect, bands: &[u8; 24], peaks: &[u8; 24], inks: [Rgba; 5]) {
    let [grid, base, second, cap, ink] = inks;
    let step = r.w / 24.;
    let foot = r.y + r.h - 10.;
    let span = r.h - 13.;
    let paper = matches!(group, art::YEAR2027 | art::BOOK);
    let sea = group == art::LAGOON;
    for j in 0..=4 {
        let baseline = libm::roundf(foot - j as f32 * span * 0.25);
        bar(p.list, r.x - 3., baseline, r.w + 3., 1., grid);
        bar(p.list, r.x - 4., baseline, 4., 1., ink);
        let name = if j % 2 == 0 { ["0", "50", "100"][j / 2] } else { "" };
        text(p, r.x - 24., baseline, 20., ink, name);
    }
    for (t, name) in [(0., "50"), (0.28, "250"), (0.52, "1k"), (0.76, "4k"), (1., "16k")] {
        let pos = r.x + (r.w - 17.) * t;
        text(p, pos - 2., foot + 8., 22., ink, name);
    }
    for i in 0..24 {
        let x = libm::roundf(r.x + step * i as f32);
        let w = libm::roundf(r.x + step * (i + 1) as f32) - x - 2.;
        let h = libm::roundf(bands[i] as f32 * span / 255.);
        let peak = libm::roundf(peaks[i] as f32 * span / 255.);
        let c = if i < 15 { base } else { second };
        if sea {
            let h1 = bands[(i + 1).min(23)] as f32 * span / 255.;
            let next = x + w + 2.;
            if h > 0. || h1 > 0. {
                p.list.quad(
                    Tex::NONE,
                    Blend::Alpha,
                    [(x, foot - h), (next, foot - h1), (x, foot), (next, foot)],
                    [(0., 0.); 4],
                    [second, second, base, base],
                    [0.; 4],
                );
            }
        } else if paper {
            bar(p.list, x, foot - h, w, h, c);
            bar(p.list, x + 1., foot - h, 1., h, Rgba::WHITE.fade(0.24));
            for n in 1..6 {
                let z = n as f32 * 12.;
                if h > z {
                    bar(p.list, x, foot - z, w, 1., grid.fade(0.52));
                }
            }
        } else {
            let full = (h / 5.) as i32;
            bar(p.list, x, foot - full as f32 * 5., w, full as f32 * 5., c);
            bar(p.list, x + 1., foot - full as f32 * 5., 1., full as f32 * 5., Rgba::WHITE.fade(0.24));
        }
        if peak > 0. {
            let (u, width) = if sea { (x + 3., w - 5.) } else { (x, w) };
            bar(p.list, u, foot - peak - 2., width, 2., cap);
        }
    }
    if !paper && !sea {
        let line = ground_for_lines(group, grid);
        for n in 1..=(span / 5.) as i32 {
            bar(p.list, r.x, foot - n as f32 * 5., r.w - 1., 1., line);
        }
    }
}

fn ground_for_lines(group: u16, grid: Rgba) -> Rgba {
    let (_, [_, _, base, ..]) = records::profile(group);
    if grid.0[0] > 150 {
        Rgba::hex(base).fade(0.88)
    } else {
        grid.fade(0.76)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(id: u32, ms: u32) -> Now<'static> {
        Now { state: Playing::Yes, id, ms, ..Default::default() }
    }

    #[test]
    fn pause_at_a_column_boundary_keeps_the_last_signal_until_resume_or_seek() {
        let mut h = History::default();
        let mut gpu = Vec::new();
        assert!(h.step(play(5, 1999), [147; 24]));
        h.upload(art::SHOP, true, true, &mut gpu);
        gpu.clear();
        let mut now = Now { state: Playing::Paused, ..play(5, 2010) };
        for ms in [2010, 2075, 2075] {
            now.ms = ms;
            assert!(!h.step(now, [0; 24]));
        }
        assert!(!h.step(Now { state: Playing::Loading, ..now }, [0; 24]));
        h.upload(art::SHOP, true, true, &mut gpu);
        assert!(gpu.is_empty());
        assert_eq!(h.tail, 1);
        assert_eq!(h.ring[0], [147; 24]);
        assert!(h.step(play(5, 2080), [48; 24]));
        assert_eq!(h.ring[0], [147; 24]);
        assert_eq!(h.ring[2], [48; 24]);
        assert!(h.step(Now { ms: 1990, ..now }, [0; 24]));
        assert!(h.ring.iter().all(|v| *v == [0; 24]));
        assert!(h.step(play(5, 2010), [125; 24]));
        assert!(h.step(Now { state: Playing::Nothing, ..now }, [0; 24]));
        assert_eq!(h.tail, 0);
    }

    #[test]
    fn eight_seconds_of_playback_do_not_advance_on_pause_or_bleed_across_seeks() {
        let mut h = History::default();
        let mut changes = Vec::new();
        let mut signal = [0; 24];
        signal[0] = 19;
        assert!(h.step(play(4, 0), signal));
        signal[23] = 130;
        assert!(!h.step(play(4, 15), signal));
        assert_eq!(h.ring[0][23], 130);
        for i in 1..=128 {
            assert!(h.step(play(4, (i * 1000u32).div_ceil(16)), [i as u8; 24]));
        }
        assert_eq!(h.tail, 1);
        assert_eq!(h.ring[0], [128; 24]);
        assert_eq!(h.ring.len(), 128);
        h.upload(art::SHOP, true, true, &mut changes);
        assert!(matches!(changes[0].what, Fill::Make { smooth: true, .. }));
        assert!(matches!(&changes[1].what,Fill::Part { w:128,h:32,tiles,.. } if tiles.len() == 8192));
        changes.clear();
        let mut pause = Now { state: Playing::Paused, ..play(4, 8000) };
        assert!(!h.step(pause, [0; 24]));
        h.upload(art::SHOP, true, true, &mut changes);
        assert!(changes.is_empty());
        assert_eq!(h.tail, 1);
        pause.ms = 12000;
        assert!(h.step(pause, [0; 24]));
        assert!(h.ring.iter().all(|v| *v == [0; 24]));
        assert!(h.step(play(4, 12000), [23; 24]));
        assert!(h.step(play(4, 4000), [39; 24]));
        assert_eq!(h.tail, 1);
        assert_eq!(h.ring[0], [39; 24]);
        assert_eq!(h.ring[1], [0; 24]);
        assert!(h.step(play(4, 5400), [111; 24]));
        assert_eq!(h.tail, 1);
        assert!(h.step(Now { id: 5, ms: 5400, ..pause }, [0; 24]));
        assert!(h.ring.iter().all(|v| *v == [0; 24]));
        h.upload(art::ARCADE, true, true, &mut changes);
        assert!(matches!(changes[0].what, Fill::Make { smooth: false, .. }));
        changes.clear();
        h.upload(art::ARCADE, false, false, &mut changes);
        assert!(changes.is_empty());
        h.upload(art::ARCADE, false, true, &mut changes);
        assert!(matches!(changes[0].what, Fill::Drop));
        assert!(h.ring.is_empty());
    }
}
