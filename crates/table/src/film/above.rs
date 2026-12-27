// SPDX-License-Identifier: GPL-3.0-only
//! The upper screen: the tape with its reels, the recorder that takes it in, then nothing but the film with its words.
use super::{
    memo::Place,
    shelf::{broken, clock, kind, Facts},
};
use crate::{
    art::film as art,
    kit::{self, Pen, Side},
};
use alloc::{format, string::String};
use ft_base::Error;
use ft_draw::{Align, Blend, Font, Rect, Rgba, Tex, Type};
use ft_text::{turn, wrap};
use ft_view::model::{Pair, Screen};
use ft_view::words::Words;

const AT: (f32, f32) = (32.0, 27.0);
/// From the middle of the tape: the reels
const REELS: (f32, f32) = (62.0, 41.0);
/// How far the recorder comes into the picture
const RECORDER: f32 = 66.0;
/// A film of two hours fills a reel.
const FULL: f32 = 7200.0;

/// What the big label says
pub struct Label<'a> {
    pub title: &'a str,
    pub mark: u32,
    pub facts: Option<Facts>,
    pub place: Option<Place>,
    /// Why there is nothing to be seen
    pub why: Option<&'a Error>,
}
/// Radius of a reel with so much tape on it, 0 to 1: every turn needs as much room as all others
pub fn wound(share: f32) -> f32 {
    libm::sqrtf(19.0 * 19.0 + share.clamp(0.0, 1.0) * (56.0 * 56.0 - 19.0 * 19.0))
}
fn size(w: u16, h: u16) -> String {
    format!("{w}×{h}")
}
/// `1280×720 · up to 800×240 MPEG-4`: how large it is, and what would do in the same shape. `800×240 · needs MPEG-4`. Where the line
/// is too short for both, only what would do
pub fn heavier(t: &Type, wide: f32, (w, h): (u16, u16), (bw, bh, what): (u16, u16, &str), words: &Words) -> String {
    let best = size(bw, bh);
    // its size may be right already
    let would = match (!what.is_empty() && w <= bw && h <= bh, what) {
        (true, _) => words.trf("{0}로 바꾸면 됨", "needs {0}", &[&what]), // tr: {0}: a kind of film file that would do, MPEG-4
        (_, "") => words.trf("이 본체는 {0}까지", "up to {0} on this 3DS", &[&best]), // tr: {0}: 800×240, the most this console can play
        _ => words.trf("최대 {0} {1}", "up to {0} {1}", &[&best, &what]), // tr: {0}: 800×240; {1}: a kind of file, MPEG-4
    };
    let all = format!("{} · {would}", size(w, h));
    if t.width(Font::Body, &all) as f32 <= wide {
        all
    } else {
        would
    }
}
/// `into`: 0 on the mat, 1 inside the recorder
pub fn tape(p: &mut Pen, label: &Label, into: f32) {
    kit::mat(p, Side::Top);
    let come = kit::ease((into * 3.0).min(1.0));
    let slide = kit::ease(((into - 0.3) / 0.7).clamp(0.0, 1.0));
    let (x, y) = (AT.0, AT.1 + libm::roundf(12.0 * come - 215.0 * slide));
    let long = label.facts.map_or(0, |f| f.ms / 1000).max(label.place.map_or(0, |p| p.long as u32));
    let all = if long == 0 { 0.6 } else { (long as f32 / FULL).clamp(0.12, 1.0) };
    let at = label.place.filter(|p| p.long > 0).map_or(0.0, |p| p.at as f32 / p.long as f32);
    kit::shadow(p, Rect::new(x, y, 336.0, 186.0), 4.0);
    let middle = (x + 168.0, y + 93.0);
    // the inside of the case, darker towards the lamp
    let floor = Rect::new(middle.0 - 128.0, middle.1 + 3.0, 256.0, 76.0);
    p.l.shade(floor, Rgba::hex(0x14151A), Rgba::hex(0x33363E), 0.0);
    for (side, share) in [(-1.0, all * (1.0 - at)), (1.0, all * at)] {
        let (cx, cy) = (middle.0 + side * REELS.0, middle.1 + REELS.1);
        p.l.turned(&art::PACK, cx, cy, 0.0, wound(share) / 79.0, Rgba::WHITE, 0.0);
        let turn = at * long as f32 * 0.7 + side + slide * 2.0 * side;
        p.l.turned(&art::HUB, cx, cy, turn, 1.0, Rgba::WHITE, 0.0);
    }
    p.l.sprite(&art::GLASS, middle.0 - 126.0, middle.1 + 5.0, Rgba::WHITE, 0.0);
    p.l.sprite(&art::TAPE, x, y, Rgba::WHITE, 0.0);
    let (lx, ly) = (x + 22.0, y + 16.0);
    let paper = [&art::LABEL0, &art::LABEL1, &art::LABEL2, &art::LABEL3][kind(label.mark)];
    p.l.sprite(paper, lx, ly, Rgba::WHITE, 0.0);
    let ink = if label.why.is_some_and(broken) { kit::FAINT } else { kit::BLUE };
    p.hand_on((lx + 12.0, ly + 15.0), 0.0, 268.0, ink, label.title);
    let line = Rect::new(lx + 12.0, ly + 41.0, 268.0, 14.0);
    p.turn(2.0 * line.x + line.w);
    let heavy = label.facts.and_then(|f| Some((f, f.best?)));
    if let Some(why) = label.why {
        let s = match why {
            // the file may well be whole, only nothing in this build shows its kind
            Error::Unsupported(_) => p.words.why(why),
            e if broken(e) => p.tr("읽을 수 없는 파일", "Can't read this file"),
            Error::Missing => p.tr("카드에 없음", "Not on the card"),
            Error::NoMemory => p.tr("메모리 부족", "Not enough memory"),
            Error::TooHeavy => p.words.why(why),
            _ => p.tr("카드를 읽을 수 없음", "Can't read the card"),
        };
        p.t.label(p.l, Font::Body, line, Align::Left, kit::RED, s);
    } else if let Some((f, best)) = heavy {
        let s = heavier(p.t, line.w, f.size, best, p.words);
        p.t.label(p.l, Font::Body, line, Align::Left, kit::RED, &s);
    } else if let Some(f) = label.facts {
        let mut points = size(f.size.0, f.size.1);
        if f.half {
            points = format!("{points} → {}", size(f.size.0 / 2, f.size.1 / 2));
        }
        p.t.label(p.l, Font::Body, line, Align::Left, kit::INK, &points);
        let time = if f.ms > 0 { clock(f.ms / 1000) } else { String::new() };
        p.t.label(p.l, Font::Body, line, Align::Right, kit::INK, &time);
        if let Some(q) = label.place.filter(Place::begun) {
            let right = p.t.width(Font::Body, &time) as f32 + 10.0;
            let r = Rect::new(line.x, line.y, line.w - right, line.h);
            p.t.label(p.l, Font::Body, r, Align::Right, kit::RED, &clock(q.at as u32));
        }
    }
    p.turn_back();
    if come > 0.0 {
        let y = libm::roundf((RECORDER + 6.0) * come) - 92.0;
        for (h, a) in [(13.0, 90), (5.0, 60)] {
            p.l.shade(Rect::new(20.0, y + 90.0, 360.0, h), Rgba([4, 16, 14, a]), Rgba([4, 16, 14, 0]), 0.0);
        }
        p.l.sprite(&art::RECORDER, 0.0, y, Rgba::WHITE, 0.0);
    }
}
/// An empty desk; what could lie there
pub fn nothing(p: &mut Pen, scans: bool) {
    kit::mat(p, Side::Top);
    if !scans {
        let r = Rect::new(104.0, 70.0, 192.0, 98.0);
        kit::paper(p, r, kit::Stock::Cream, kit::Ruling::Plain, 0.0);
        let line = |i: f32| Rect::new(r.x, r.y + 12.0 + 20.0 * i, r.w, 16.0);
        p.t.label(p.l, Font::Bold, line(0.0), Align::Middle, kit::INK, p.tr("동영상 파일", "Film files"));
        for (i, s) in ["MP4  M4V  MOV  MKV  WEBM", "AVI  MPG  TS  3GP  FLV  DPG", "WMV  RM  OGV  BIK  MOFLEX"]
            .into_iter()
            .enumerate()
        {
            p.t.label(p.l, Font::Body, line(i as f32 * 0.9 + 1.2), Align::Middle, kit::INK.fade(0.75), s);
        }
    }
}
/// Points by which the pictures of two eyes are moved aside: each fills the screen for one eye and lies beside it for the other.
const SIDE: f32 = 200.0;
/// With less depth than this both eyes see the same.
const FLAT: f32 = crate::DEPTH;

/// The picture of an eye in that of the film, and how wide its points are
pub fn eye(s: &Screen, pair: Pair, right: bool) -> (Rect, f32) {
    let (w, h) = (s.size.0 as f32, s.size.1 as f32);
    let point = s.shape.0 as f32 / s.shape.1.max(1) as f32;
    let wide = w * point / h.max(1.0);
    if let Some(there) = s.other {
        let below = there && right != matches!(pair, Pair::SideCrossed | Pair::StackCrossed);
        return (Rect::new(0.0, if below { h } else { 0.0 }, w, h), point);
    }
    // each eye has half of it; what is no more than one film wide or high was pressed together
    let (half, crossed, point) = match pair {
        Pair::None => return (Rect::new(0.0, 0.0, w, h), point),
        Pair::Side | Pair::SideCrossed => {
            ((libm::floorf(w / 2.0), 0.0), pair == Pair::SideCrossed, if wide < 2.6 { point * 2.0 } else { point })
        }
        _ => ((0.0, libm::floorf(h / 2.0)), pair == Pair::StackCrossed, if wide > 1.2 { point / 2.0 } else { point }),
    };
    let (x, y) = if right != crossed { half } else { (0.0, 0.0) };
    (Rect::new(x, y, if half.0 > 0.0 { half.0 } else { w }, if half.1 > 0.0 { half.1 } else { h }), point)
}
/// Where the film lies on the screen, and what of the picture is seen: all of it, or as much as fills the screen
pub fn place(s: &Screen, pair: Pair, right: bool, full: bool) -> (Rect, Rect) {
    let (Rect { x, y, w, h }, point) = eye(s, pair, right);
    let wide = w * point;
    if wide < 1.0 || h < 1.0 {
        return (Rect::new(0.0, 0.0, 400.0, 240.0), Rect::new(0.0, 0.0, 1.0, 1.0));
    }
    let (a, b) = (400.0 / wide, 240.0 / h);
    let k = if full { a.max(b) } else { a.min(b) };
    let (dw, dh) = (libm::roundf(wide * k).min(400.0), libm::roundf(h * k).min(240.0));
    let to = Rect::new(libm::floorf((400.0 - dw) / 2.0), libm::floorf((240.0 - dh) / 2.0), dw, dh);
    let (sw, sh) = ((dw / k * w / wide).min(w), (dh / k).min(h));
    (to, Rect::new(x + (w - sw) / 2.0, y + (h - sh) / 2.0, sw, sh))
}
/// `waits`: its name, as long as there is no picture
pub fn film(
    p: &mut Pen,
    s: &Screen,
    (pair, depth): (Pair, f32),
    full: bool,
    words: Option<(&str, bool)>,
    waits: Option<&str>,
) {
    p.l.rect(Rect::new(0.0, 0.0, 400.0, 240.0), Rgba::BLACK, 0.0);
    let mut picture = |right: bool, side: f32, z: f32| {
        let (to, mut from) = place(s, pair, right, full);
        if pair != Pair::None || s.other.is_some() {
            // nothing of the other eye's picture at the seam
            from = Rect::new(from.x + 0.5, from.y + 0.5, from.w - 1.0, from.h - 1.0);
        }
        p.l.quad(Tex::FILM, Blend::Solid, four(to.moved(side, 0.0)), four(from), [Rgba::WHITE; 4], [z; 4]);
    };
    if s.seen && pair != Pair::None && depth >= FLAT && s.other != Some(false) {
        // both eyes are drawn from one list; what lies behind the glass the left one sees further to the left
        picture(false, SIDE, 2.0 * SIDE / depth);
        picture(true, -SIDE, 2.0 * SIDE / depth);
    } else if s.seen {
        picture(false, 0.0, 0.0);
    }
    if let Some(name) = waits {
        p.t.label(p.l, Font::Body, Rect::new(12.0, 218.0, 376.0, 14.0), Align::Left, Rgba([150, 150, 150, 255]), name);
    }
    if let Some((text, up)) = words {
        subtitles(p, text, up);
    }
}
fn four(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
}
/// Two lines at most, white with a dark edge, at the depth of the glass
fn subtitles(p: &mut Pen, text: &str, up: bool) {
    let f = if p.large { Font::Title } else { Font::Bold };
    let high = if p.large { 22.0 } else { 17.0 };
    let letter = |c| p.t.letter(f, c);
    let lines = wrap::wrap(text, &letter, 384, 2);
    let mut rows: [String; 2] = Default::default();
    for (i, r) in lines.iter().enumerate().take(2) {
        // the rest of what is too long goes to the end of the second line and is cut there
        let all = &turn::line(text, r.start..if i == 1 { text.len() } else { r.end });
        let (n, cut) = wrap::fit(all, &letter, 384);
        rows[i] = all[..n].trim_end().replace('\n', " ");
        if cut {
            rows[i].push('…');
        }
    }
    let n = lines.len().min(2) as f32;
    let first = if up { 6.0 } else { 236.0 - n * high };
    for (i, s) in rows.iter().enumerate().filter(|s| !s.1.is_empty()) {
        let x = libm::floorf((400.0 - p.t.width(f, s) as f32) / 2.0);
        let y = first + i as f32 * high;
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
            p.t.draw(p.l, f, x + dx, y + dy, Rgba([0, 0, 0, 220]), s);
        }
        p.t.draw(p.l, f, x, y, Rgba::WHITE, s);
    }
}
