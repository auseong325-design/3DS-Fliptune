// SPDX-License-Identifier: GPL-3.0-only
//! A live view of the PC invitation. No receipt, clipboard, SD image or log.
//! Only the PC page can consume the result, once, before its contents are wiped.
use super::{paint::centre, KEYS};
use crate::{art::pc, kit, qr, work::Asked};
use alloc::vec::Vec;
use ft_base::{Error, Res};
use ft_draw::{List, Rect, Rgba, Type};
use ft_link::Invitation;
use ft_qr::Read;
use ft_view::{
    build::short,
    model::{Eye, Seeing, Setting, Shoot, Shot},
    scene::Moment,
    Input, Intent, Keys,
};
#[cfg(test)]
pub(super) mod tests;

const FLIP: Rect = Rect::new(91., 104., 138., 36.);

pub(super) enum Event {
    Waiting,
    Cancel,
    Read(Invitation),
}
#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Status {
    #[default]
    Live,
    Missing,
    Wrong,
    Camera,
    Memory,
}
impl Status {
    fn stopped(self) -> bool {
        matches!(self, Self::Camera | Self::Memory)
    }
}

#[derive(Default)]
pub(super) struct Scanner {
    hand: kit::Hand,
    bar: kit::Bar,
    press: kit::Press<usize>,
    noise: kit::Noise,
    status: Status,
    opened: bool,
    inner: bool,
    seeing: Seeing,
    changed: u64,
    // One exposure OR one decode. A key may upgrade a pending preview
    // request, but never start a second large capture in parallel.
    asked: bool,
    manual: bool,
    deadline: u64,
    next: u64,
    last: Option<u32>,
    work: Option<Asked<Res<Read>>>,
    dirty: bool,
}

fn invitation(r: &Read) -> Option<Invitation> {
    // Never concatenate fragments from multiple pictures or treat binary
    // text as permission. An invalid ticket leaves the viewfinder open.
    if r.binary || r.part.is_some() {
        return None;
    }
    Invitation::parse(r.text.as_bytes()).ok()
}

impl Scanner {
    pub(super) fn close(&mut self, out: &mut Vec<Intent>) {
        if let Some(w) = self.work.take() {
            w.stop();
        }
        if self.opened {
            out.push(Intent::Eye(Eye::Off));
        }
        *self = Self::default();
        self.dirty = true;
    }
    pub(super) fn dirty(&self) -> bool {
        self.dirty
    }
    pub(super) fn rest(&self) -> u32 {
        if self.status.stopped() {
            self.bar.rest().min(1000)
        } else {
            16
        }
    }
    fn failed(&mut self, status: Status, out: &mut Vec<Intent>) -> Event {
        let hand = self.hand;
        let inner = self.inner;
        self.close(out);
        self.hand = hand;
        self.inner = inner;
        self.status = status;
        Event::Waiting
    }
    fn controls(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        self.dirty = self.bar.step(m, &self.hand, out);
        let left = m.model.setting(Setting::LeftHand) == 1;
        let k = self.hand.keys.down;
        let mut finger = self.hand.finger;
        finger.ms = finger.ms.min(kit::LONG - 1);
        let hit = self.press.step(&finger, |(x, y)| {
            if FLIP.has(x, y) { Some(2) } else { KEYS.iter().position(|r| r.has(x, y)) }
        });
        let cancel = self.bar.back || k.has(Keys::B) || left && k.has(Keys::LEFT);
        if cancel || hit == kit::Did::Tap(0) {
            return false;
        }
        if k.has(Keys::X) || hit == kit::Did::Tap(2) {
            let inner = !self.inner;
            let hand = self.hand;
            // Stop the previous exposure and decoder even if its result
            // arrived on this frame. Eyes tags hardware shots by order.
            self.close(out);
            self.inner = inner;
            self.hand = hand;
            self.hand.ignore(i.now);
            self.noise.make(m, i, out, kit::Sound::Rubber);
            return true;
        }
        let go = k.has(Keys::A) || left && k.has(Keys::RIGHT);
        if go || matches!(hit, kit::Did::Down(_)) {
            self.noise.make(m, i, out, kit::Sound::Rubber);
            self.dirty = true;
        }
        if go {
            self.press.forget();
            self.press.push(1);
        }
        if go || hit == kit::Did::Tap(1) {
            if self.status.stopped() {
                self.status = Status::Live;
            } else if !self.manual {
                if let Some(w) = self.work.take() {
                    w.stop();
                }
                self.manual = true;
                self.last = None;
                self.status = Status::Live;
            }
            self.dirty = true;
        }
        self.dirty |= self.press.moves(m.dt);
        true
    }
    pub(super) fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> Event {
        // Give Back priority even when a worker finishes on the same frame.
        if !self.opened && !self.status.stopped() {
            if i.keys.has(Keys::B) {
                return Event::Cancel;
            }
            if i.any() {
                self.hand.ignore(i.now);
            }
            self.opened = true;
            self.changed = i.now;
            self.dirty = true;
            out.push(Intent::Eye(if self.inner { Eye::Inner } else { Eye::Outer }));
            return Event::Waiting;
        }
        if !self.controls(m, i, out) {
            self.close(out);
            return Event::Cancel;
        }
        if self.status.stopped() || !self.opened {
            return Event::Waiting;
        }
        let eye = m.model.eye();
        if eye != self.seeing {
            self.seeing = eye;
            self.changed = i.now;
            self.dirty = true;
        }
        if matches!(eye, Seeing::Failed(_)) || i.now.saturating_sub(self.changed) >= 6500 {
            return self.failed(Status::Camera, out);
        }
        if let Some(result) = self.work.as_ref().and_then(Asked::take) {
            self.work = None;
            match result {
                Ok(r) => {
                    if let Some(qr) = invitation(&r) {
                        self.close(out);
                        return Event::Read(qr);
                    }
                    self.status = Status::Wrong;
                    self.dirty = true;
                    self.next = i.now.saturating_add(800);
                }
                Err(Error::NoMemory) => return self.failed(Status::Memory, out),
                Err(_) if self.manual => self.status = Status::Missing,
                Err(_) => {}
            }
            self.dirty |= self.manual;
            self.manual = false;
        }
        if self.asked {
            if let Some(shot) = m.model.shot() {
                self.asked = false;
                match shot {
                    Shot::Failed(_) => return self.failed(Status::Camera, out),
                    Shot::Grey(_) if self.manual => self.last = None,
                    _ => {
                        self.work = Some(qr::scan_screen(shot, out));
                        self.deadline = i.now.saturating_add(8000);
                    }
                }
            }
        }
        if (self.asked || self.work.is_some()) && i.now >= self.deadline {
            return self.failed(Status::Camera, out);
        }
        if let Seeing::Yes(frame) = eye {
            if !self.asked && self.work.is_none() && self.last != Some(frame) && (self.manual || i.now >= self.next) {
                out.push(Intent::Shoot(if self.manual { Shoot::Picture } else { Shoot::Grey }));
                self.asked = true;
                self.last = Some(frame);
                self.next = i.now.saturating_add(180);
                self.deadline = i.now.saturating_add(4500);
            }
        }
        Event::Waiting
    }

    pub(super) fn top(&self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Top);
        if matches!(self.seeing, Seeing::Yes(_)) {
            qr::preview(p);
        } else {
            p.l.sprite(&pc::LAPTOP, 60., 1., Rgba::WHITE, 0.);
            centre(p, Rect::new(108., 26., 184., 23.), Rgba::WHITE, "3DS Fliptune");
            centre(p, Rect::new(108., 59., 184., 23.), kit::INK, p.tr("F5 · 연결", "F5 · Link"));
            centre(p, Rect::new(108., 94., 184., 23.), kit::BLUE, "QR / PIN");
        }
    }
    pub(super) fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Bottom);
        kit::paper(p, Rect::new(16., 12., 288., 132.), kit::Stock::Cream, kit::Ruling::Lines(25.), 37.);
        kit::tape(p, (230., 13.), 0.04, 5);
        p.hand_on((38., 22.), -0.02, 163., kit::BLUE, "3DS Fliptune · PC");
        let w = p.words;
        let (status, ink) = match self.status {
            Status::Camera => (w.tr("카메라를 켤 수 없음", "Camera unavailable"), kit::RED),
            Status::Memory => (w.tr("메모리 부족", "Not enough memory"), kit::RED),
            Status::Missing => (w.tr("QR 없음", "No QR code found"), kit::RED),
            Status::Wrong => (w.tr("PC 연결용 QR 코드가 아니에요.", "Not a PC link QR code."), kit::RED),
            Status::Live if self.manual => (w.tr("찾는 중", "Searching"), kit::BLUE),
            Status::Live if self.inner => (w.tr("안쪽 · 자동 읽기", "Inner · Auto scan"), kit::BLUE),
            Status::Live => (w.tr("바깥 · 자동 읽기", "Outer · Auto scan"), kit::BLUE),
        };
        let row = |y| Rect::new(35., y, 250., 23.);
        centre(p, row(47.), kit::INK, w.tr("네모 안에 QR 맞추기", "Frame the QR code"));
        centre(p, row(72.), ink, status);
        let next = if self.inner { w.tr("바깥쪽", "Outer") } else { w.tr("안쪽", "Inner") };
        kit::button(p, FLIP, &short(format_args!("X  {next}")), self.press.feel(2));
        let action =
            if self.status.stopped() { w.tr("다시 켜기", "Retry") } else { w.tr("지금 읽기", "Scan now") };
        kit::button(p, KEYS[0], "B  PIN", self.press.feel(0));
        kit::button(p, KEYS[1], &short(format_args!("A  {action}")), self.press.feel(1));
        self.bar.draw(p);
    }
}
