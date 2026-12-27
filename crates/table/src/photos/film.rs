// SPDX-License-Identifier: GPL-3.0-only
//! Pictures that move (GIF, APNG, WebP): the worker is one picture ahead, the page shows it when its time has come.
use super::{lay::colour, prints::PAPER};
use alloc::{string::String, sync::Arc, vec::Vec};
use ft_base::{sync::Try, Error, Files, Res};
use ft_draw::{tiled, Fill, Tex, Upload};
use ft_photo::{Animation, Format, Info, Progress};
use ft_view::{
    work::{Bench, Go, Job, Work},
    Intent,
};

/// Memory for one, with the picture that is ahead
const ROOM: usize = 1700 << 10;
/// The largest side on the screen
const MOST: usize = 512;

struct Next {
    size: (u16, u16),
    tiles: Vec<u8>,
    ms: u32,
}
#[derive(Default)]
struct Reel {
    next: Option<Next>,
    /// There is only one picture, or it cannot be shown.
    still: bool,
}
pub struct Film {
    tex: Tex,
    path: String,
    work: Option<Work>,
    reel: Arc<Try<Reel>>,
    size: (u16, u16),
    made: (u16, u16),
    gone: bool,
    fresh: Option<Next>,
    /// Milliseconds that the picture on the screen still has
    left: f32,
    runs: bool,
    still: bool,
    pub paused: bool,
}
impl Film {
    pub fn on(tex: Tex) -> Film {
        Film {
            tex,
            path: String::new(),
            work: None,
            reel: Arc::default(),
            size: (0, 0),
            made: (0, 0),
            gone: false,
            fresh: None,
            left: 0.0,
            runs: false,
            still: true,
            paused: false,
        }
    }
    /// It moves, or would if it were not stopped.
    pub fn runs(&self) -> bool {
        self.runs
    }
    pub fn size(&self) -> (u16, u16) {
        self.size
    }
    /// True when there is another picture.
    pub fn step(&mut self, path: &str, info: Option<Info>, dt: f32, out: &mut Vec<Intent>) -> bool {
        if self.path != path {
            let Some(i) = info else { return false };
            self.leave();
            self.path = path.into();
            self.still = !matches!(i.kind, Format::Gif | Format::Png | Format::Webp)
                && !path.rsplit_once('.').is_some_and(|(_, ext)| {
                    ["ani", "avif", "avifs", "jxl"].iter().any(|v| ext.eq_ignore_ascii_case(v))
                });
        }
        if self.reel.get().is_some_and(|r| r.still && r.next.is_none()) {
            self.still = true;
        }
        if self.still {
            return false;
        }
        if self.work.as_ref().is_none_or(|w| w.is_over()) {
            // also after the console was closed
            self.reel = Arc::default();
            let play =
                Play { path: path.into(), film: None, by: 1, count: 0, rounds: 0, tiles: Vec::new(), y: 0, ms: 0 };
            let work = Work::new(Turning { play, reel: self.reel.clone() });
            out.push(Intent::Work(work.clone()));
            self.work = Some(work);
        }
        if self.paused {
            return false;
        }
        self.left -= dt * 1000.0;
        if self.left > 0.0 || self.fresh.is_some() {
            return false;
        }
        let Some(mut r) = self.reel.get() else { return false };
        let Some(n) = r.next.take() else { return false };
        // a slow console shows it later, and does not run after it
        self.left = (self.left + n.ms as f32).max(1.0);
        self.fresh = Some(n);
        true
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.gone) {
            self.made = (0, 0);
            out.push(Upload { tex: self.tex, what: Fill::Drop });
        }
        let Some(n) = self.fresh.take() else { return };
        let side = |v: u16| v.next_power_of_two().max(8);
        let (w, h) = (side(n.size.0), side(n.size.1));
        if self.made != (w, h) {
            self.made = (w, h);
            out.push(Upload { tex: self.tex, what: Fill::Make { w, h, clear: false, smooth: true } });
        }
        let what =
            Fill::Part { x: 0, y: 0, w: n.size.0.next_multiple_of(8), h: n.size.1.next_multiple_of(8), tiles: n.tiles };
        out.push(Upload { tex: self.tex, what });
        (self.size, self.runs) = (n.size, true);
    }
    pub fn leave(&mut self) {
        if let Some(w) = self.work.take() {
            w.stop();
        }
        self.path.clear();
        self.gone |= self.made != (0, 0);
        self.reel = Arc::default();
        (self.fresh, self.runs, self.still, self.paused, self.left) = (None, false, true, false, 0.0);
    }
}
struct Turning {
    play: Play,
    reel: Arc<Try<Reel>>,
}
impl Job for Turning {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(50) };
        let Some(mut reel) = self.reel.get() else { return Go::Wait(1) };
        if reel.next.is_some() {
            return Go::Wait(8);
        }
        match self.play.step(card) {
            Ok(None) => Go::On,
            Ok(Some(n)) => {
                reel.next = Some(n);
                Go::On
            }
            Err(Error::Io(_)) => Go::Wait(500),
            Err(_) => {
                reel.still = true;
                Go::Over
            }
        }
    }
}
struct Play {
    path: String,
    film: Option<Animation>,
    by: usize,
    count: usize,
    rounds: u32,
    /// The picture that is laid into tiles, as far as it is
    tiles: Vec<u8>,
    y: usize,
    ms: u32,
}
impl Play {
    /// The next picture when it is ready. An error ends it: also when there is only one.
    fn step(&mut self, card: &dyn Files) -> Res<Option<Next>> {
        let Some(film) = &mut self.film else {
            let mut src = super::picture(card, &self.path)?;
            if self.count == 0 && !moves(&mut *src)? {
                return Err(Error::Missing);
            }
            let film = Animation::open(src, ROOM)?;
            let [w, h] = film.size();
            self.by = w.div_ceil(MOST).max(h.div_ceil(MOST)).max(1);
            self.film = Some(film);
            return Ok(None);
        };
        if film.frame().is_none() || self.ms == 0 {
            for _ in 0..4 {
                match film.step()? {
                    Progress::More => {}
                    Progress::Frame { delay_ms } => {
                        (self.ms, self.y, self.tiles) = (delay_ms.max(20), 0, Vec::new());
                        break;
                    }
                    Progress::End => {
                        self.rounds += 1;
                        if self.count < 2 || film.loops() != 0 && self.rounds >= film.loops() {
                            return Err(Error::Missing);
                        }
                        self.film = None;
                        break;
                    }
                }
            }
            return Ok(None);
        }
        let ([w, h], by) = (film.size(), self.by);
        let Some(bgra) = film.frame() else { return Ok(None) };
        let (wide, high) = ((w / by).max(1), (h / by).max(1));
        let point = |from: usize, x: usize, y: usize| {
            let at = ((from + y).min(high - 1) * by * w + x.min(wide - 1) * by) * 4;
            let [b, g, r, a] = [0, 1, 2, 3].map(|k| bgra.get(at + k).copied().unwrap_or(0));
            if a == 255 {
                return colour([r, g, b]);
            }
            let mix = |c: u8, p: u8| ((c as u16 * a as u16 + p as u16 * (255 - a as u16)) / 255) as u8;
            colour([mix(r, PAPER[0]), mix(g, PAPER[1]), mix(b, PAPER[2])])
        };
        if self.tiles.is_empty() {
            let n = wide.next_multiple_of(8) * high.next_multiple_of(8) * 2;
            self.tiles.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
        }
        for _ in 0..2 {
            if self.y < high {
                self.tiles.extend(tiled(wide.next_multiple_of(8), 8, |x, y| point(self.y, x, y)));
                self.y += 8;
            }
        }
        if self.y < high {
            return Ok(None);
        }
        self.count += 1;
        let ms = core::mem::take(&mut self.ms);
        Ok(Some(Next { size: (wide as u16, high as u16), tiles: core::mem::take(&mut self.tiles), ms }))
    }
}
/// Does the file say that it moves? Most pictures do not, and need not be decoded a second time to find that out.
fn moves(src: &mut dyn ft_base::Source) -> Res<bool> {
    let mut b = [0; 21];
    src.read_full(0, &mut b)?;
    if &b[..4] == b"RIFF" {
        return Ok(&b[8..12] == b"ACON" || &b[12..16] == b"VP8X" && b[20] & 2 != 0);
    }
    if &b[4..8] == b"ftyp" {
        return Ok(&b[8..12] == b"avis");
    }
    if &b[1..4] != b"PNG" {
        return Ok(true);
    }
    let mut at = 8;
    for _ in 0..24 {
        let mut head = [0; 8];
        src.read_full(at, &mut head)?;
        match &head[4..] {
            b"acTL" => return Ok(true),
            b"IDAT" => break,
            _ => at += 12 + u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64,
        }
    }
    Ok(false)
}
