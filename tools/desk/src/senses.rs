// SPDX-License-Identifier: GPL-3.0-only
//! What the console sees and hears in this world. It takes as long to begin as the real one and loses what nobody fetches.
use crate::mem::count_for;
use crate::sim::{Ns, MS, SEC};
use crate::world::World;
use ft_draw::{Fill, Tex, Upload};
use ft_image::tile::morton;
use ft_shell::senses::{Camera, Microphone, Samples};
use ft_view::model::{Eye, Seeing, Shoot, Shot, EAR_RATE};
use std::f32::consts::TAU;
use std::sync::{Arc, Weak};

/// Before the camera
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Sight {
    /// A wall with a window, and a ball that swings before it, near enough to have depth
    #[default]
    Room,
    /// A QR code on the wall, in a hand that is not quite still
    Code(String),
    Dark,
    /// The console does not give the camera away.
    Nothing,
}
/// Before the microphone
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Sound {
    #[default]
    Quiet,
    /// Somebody blows for 1.2 s and takes breath for 0.8 s.
    Blow,
    /// A voice that holds one tone
    Hum,
    /// A WAV file, over and over
    File(String, Arc<Vec<i16>>),
    Nothing,
}
impl Sound {
    pub fn file(path: &str) -> Option<Sound> {
        Some(Sound::File(path.into(), Arc::new(wav(&std::fs::read(path).ok()?)?)))
    }
    fn at(&self, n: u64, low: &mut f32) -> i16 {
        let t = n as f64 / EAR_RATE as f64;
        // the same noise for the same moment
        let noise = ((n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as u16 as i16) as f32;
        match self {
            Sound::Quiet | Sound::Nothing => (noise / 4096.0) as i16,
            Sound::Blow => {
                let p = (t % 2.0) as f32;
                let force = if p < 1.2 { (p * 8.0).min((1.2 - p) * 5.0).min(1.0) } else { 0.0 };
                // wind is nearly all below 200 Hz, and it drives the microphone to its end
                *low += (noise - *low) * 0.06;
                (*low * force * 9.0 + noise / 4096.0).clamp(-32768.0, 32767.0) as i16
            }
            Sound::Hum => {
                let x = (t * 220.0).fract() as f32 * TAU;
                (x.sin() * 3000.0 + (2.0 * x).sin() * 1400.0 + (3.0 * x).sin() * 600.0) as i16
            }
            Sound::File(_, s) => s[(n % s.len() as u64) as usize],
        }
    }
}
/// 16 bit PCM of any rate, its first channel, at the rate of the microphone
fn wav(d: &[u8]) -> Option<Vec<i16>> {
    let u16_at = |a: usize| Some(u16::from_le_bytes(d.get(a..a + 2)?.try_into().ok()?) as usize);
    let u32_at = |a: usize| Some(u32::from_le_bytes(d.get(a..a + 4)?.try_into().ok()?) as usize);
    let (mut at, mut way) = (12, None);
    d.starts_with(b"RIFF").then_some(())?;
    loop {
        let (name, len) = (d.get(at..at + 4)?, u32_at(at + 4)?);
        at += 8;
        match name {
            b"fmt " => way = Some((u16_at(at + 2)?, u32_at(at + 4)?, u16_at(at + 14)?)),
            b"data" => {
                let (channels, rate, bits) = way?;
                (channels > 0 && rate > 0 && bits == 16).then_some(())?;
                let all: Vec<f32> = d[at..(at + len).min(d.len())]
                    .chunks_exact(2 * channels)
                    .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32)
                    .collect();
                let n = all.len().checked_sub(1)? as u64 * EAR_RATE as u64 / rate as u64;
                let one = |i| {
                    let x = i as f64 * rate as f64 / EAR_RATE as f64;
                    let (a, f) = (x as usize, x.fract() as f32);
                    (all[a] + (all[(a + 1).min(all.len() - 1)] - all[a]) * f) as i16
                };
                return (n > 0).then(|| (0..n).map(one).collect());
            }
            _ => {}
        }
        at += len + len % 2;
    }
}

/// How much of both is open at the moment
#[derive(Clone, Debug, Default)]
pub struct Senses {
    pub sight: Sight,
    pub sound: Sound,
    pub ear: bool,
    pub eye: Eye,
}

pub struct Mike {
    pub w: Weak<World>,
    pub from: Ns,
    pub given: u64,
    pub low: f32,
}
impl Mike {
    pub fn new(w: Weak<World>) -> Self {
        Mike { w, from: 0, given: 0, low: 0.0 }
    }
    fn there(&self) -> Result<Arc<World>, i32> {
        let w = self.w.upgrade().ok_or(-1)?;
        let gone = w.things().senses.sound == Sound::Nothing;
        if gone {
            Err(-1)
        } else {
            Ok(w)
        }
    }
}
impl Microphone for Mike {
    fn start(&mut self, _: u64) -> Result<(), i32> {
        let w = self.there()?;
        w.things().senses.ear = true;
        (self.from, self.given) = (w.sim.awake(), 0);
        Ok(())
    }
    fn poll(&mut self, _: u64, into: &mut Samples) -> Result<(), i32> {
        let w = self.there()?;
        let _desk = count_for(None);
        let sound = w.things().senses.sound.clone();
        let end = (w.sim.awake() - self.from) as u128 * EAR_RATE as u128 / SEC as u128;
        // the ring of the service holds two seconds
        let lost = (end as u64 - self.given).saturating_sub(2 * EAR_RATE as u64);
        into.missed(lost as u32);
        let new: Vec<i16> = (self.given + lost..end as u64).map(|n| sound.at(n, &mut self.low)).collect();
        self.given = end as u64;
        into.push(&new);
        Ok(())
    }
    fn stop(&mut self) {
        if let Some(w) = self.w.upgrade() {
            w.things().senses.ear = false;
        }
    }
}

const W: usize = 400;
const H: usize = 240;
pub struct Lens {
    w: Weak<World>,
    eye: Eye,
    from: Ns,
    /// A photograph that is ready then
    shot: Option<(Shoot, Ns)>,
    /// The last picture that went to the chip
    drawn: u32,
}
impl Lens {
    pub fn new(w: Weak<World>) -> Self {
        Lens { w, eye: Eye::Off, from: 0, shot: None, drawn: 0 }
    }
    fn now(&self) -> Ns {
        self.w.upgrade().map_or(0, |w| w.sim.awake())
    }
    fn sight(&self) -> Sight {
        self.w.upgrade().map_or(Sight::Nothing, |w| w.things().senses.sight.clone())
    }
    /// What stands at this place, 0 to 1 across and 0 to 0.6 down, at this moment
    fn scene(&self, right: bool) -> impl Fn(f32, f32) -> [u8; 3] {
        let (t, sight) = ((self.now() / MS) as f32 / 1000.0, self.sight());
        let code = match &sight {
            Sight::Code(text) => ft_drawer::qr::make(text).ok(),
            _ => None,
        };
        let (sway, turn) = ((t * 1.3).sin() * 0.012, (t * 0.9).sin() * 0.05);
        // nearer than where both eyes meet, so further to the left for the right one
        let ball = (0.5 + 0.3 * (t * 1.7).sin() - if right { 0.02 } else { 0.0 }, 0.34 + 0.05 * (t * 3.4).cos());
        move |x, y| {
            let light = 1.0 - 0.5 * ((x - 0.5).powi(2) + (y - 0.3).powi(2));
            let dim = |c: [f32; 3]| c.map(|v| (v * light) as u8);
            match &sight {
                Sight::Dark | Sight::Nothing => [6, 6, 8],
                Sight::Code(_) => {
                    let (a, b) = (x - 0.5 - sway, y - 0.3);
                    let (a, b) = (a + b * turn, b - a * turn);
                    let Some(c) = &code else { return dim([160.0, 150.0, 140.0]) };
                    // a white sheet 0.44 wide, with the quiet edge that a code needs
                    let cell = 0.44 / (c.side + 8) as f32;
                    let (i, j) = ((a + 0.22) / cell - 4.0, (b + 0.22) / cell - 4.0);
                    let inside = |v: f32, e: f32| v >= -e && v < c.side as f32 + e;
                    if inside(i, 0.0) && inside(j, 0.0) && c.modules[j as usize * c.side + i as usize] != 0 {
                        dim([30.0, 30.0, 34.0])
                    } else if inside(i, 4.0) && inside(j, 4.0) {
                        dim([235.0, 233.0, 228.0])
                    } else {
                        dim([150.0, 128.0, 104.0])
                    }
                }
                Sight::Room => {
                    if (x - ball.0).powi(2) + (y - ball.1).powi(2) < 0.0064 {
                        let shine = 1.0 - ((x - ball.0 + 0.03).powi(2) + (y - ball.1 + 0.03).powi(2)) * 90.0;
                        [230.0, 96.0, 60.0].map(|v| (v * shine.clamp(0.35, 1.0)) as u8)
                    } else if (0.62..0.92).contains(&x) && (0.08..0.36).contains(&y) {
                        if (x - 0.77).abs() < 0.005 {
                            dim([240.0, 238.0, 230.0])
                        } else {
                            [176, 208, 232]
                        }
                    } else if y > 0.47 {
                        dim([128.0, 96.0, 70.0])
                    } else {
                        dim([206.0, 198.0, 184.0])
                    }
                }
            }
        }
    }
    fn dots(&self, right: bool, w: usize, h: usize, mirror: bool) -> Vec<u16> {
        let f = self.scene(right);
        let each = |i: usize| {
            let x = if mirror { w - 1 - i % w } else { i % w };
            let [r, g, b] = f((x as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / w as f32).map(|v| v as u16);
            (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
        };
        (0..w * h).map(each).collect()
    }
}
impl Camera for Lens {
    fn want(&mut self, eye: Eye) {
        if let Some(w) = self.w.upgrade() {
            w.things().senses.eye = eye;
        }
        (self.eye, self.from, self.shot, self.drawn) = (eye, self.now(), None, 0);
    }
    fn close(&mut self) -> Option<Shot> {
        let last = self.shot();
        self.want(Eye::Off);
        last
    }
    fn seeing(&mut self) -> Seeing {
        if self.sight() == Sight::Nothing {
            return Seeing::Failed(-1);
        }
        let each = if self.eye == Eye::Both { SEC / 20 } else { SEC / 30 };
        match (self.now() - self.from).checked_sub(700 * MS) {
            None => Seeing::Opening,
            Some(t) => Seeing::Yes(1 + (t / each) as u32),
        }
    }
    fn shoot(&mut self, what: Shoot) {
        self.shot = Some((what, self.now() + if what == Shoot::Grey { 40 } else { 400 } * MS));
    }
    fn shot(&mut self) -> Option<Shot> {
        let now = self.now();
        let (what, _) = self.shot.take_if(|s| now >= s.1)?;
        Some(match what {
            Shoot::Grey => {
                let f = self.scene(false);
                let grey = |i: usize| {
                    let [r, g, b] = f((i % W) as f32 / W as f32, (i / W) as f32 / W as f32).map(|v| v as u32);
                    ((r * 77 + g * 150 + b * 29) >> 8) as u8
                };
                Shot::Grey((0..W * H).map(grey).collect())
            }
            Shoot::Picture => {
                let one = |right| self.dots(right, 640, 480, false);
                Shot::Picture { w: 640, h: 480, left: one(false), right: (self.eye == Eye::Both).then(|| one(true)) }
            }
        })
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        let Seeing::Yes(n) = self.seeing() else { return };
        let _desk = count_for(None);
        let first = self.drawn == 0;
        if std::mem::replace(&mut self.drawn, n) == n {
            return;
        }
        for (tex, right) in [(Tex::EYE, false), (Tex::EYE_RIGHT, self.eye == Eye::Both)] {
            if first {
                out.push(Upload { tex, what: Fill::Make { w: 512, h: 256, clear: false, smooth: true } });
            }
            let rows = self.dots(right, W, H, self.eye == Eye::Inner);
            let mut tiles = vec![0; 2 * W * H];
            for (i, dot) in rows.iter().enumerate() {
                let at = 2 * morton(i % W, i / W, W);
                tiles[at..at + 2].copy_from_slice(&dot.to_le_bytes());
            }
            out.push(Upload { tex, what: Fill::Part { x: 0, y: 0, w: W as u16, h: H as u16, tiles } });
        }
    }
}

#[test]
fn what_is_shown_can_be_read_and_what_is_blown_is_heard() {
    let mut s = vec![0i16; 2 * EAR_RATE as usize];
    let mut low = 0.0;
    s.iter_mut().enumerate().for_each(|(n, v)| *v = Sound::Blow.at(n as u64, &mut low));
    let peak = |a: &[i16]| a.iter().map(|v| v.unsigned_abs()).max();
    assert!(
        peak(&s[..16_000]) > Some(12_000) && peak(&s[20_000..]) < Some(20),
        "{:?} {:?}",
        peak(&s[..16_000]),
        peak(&s[20_000..])
    );

    let mut d =
        b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\x3e\0\0\0\xfa\0\0\x04\0\x10\0data\x40\x1f\0\0".to_vec();
    (0..2000i16).for_each(|i| [i, -9].iter().for_each(|v| d.extend(v.to_le_bytes())));
    let w = wav(&d).unwrap();
    assert!(w.len() == 2044 && w[1022] == 999 || w[1022] == 1000, "{} {}", w.len(), w[1022]);
    assert!((0..d.len() - 8000).all(|n| wav(&d[..n]).is_none()));
}
