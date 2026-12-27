// SPDX-License-Identifier: GPL-3.0-only
//! Hardware instrument, only in the opt-in 3dsx. It never reads an owner's files.
use super::radio::{Desk, Hand, Peer, Stop, View};
use crate::{
    art,
    kit::{self, Pen, Ruling, Stock, BLUE, INK, RED},
    pc,
};
use alloc::{boxed::Box, format, vec::Vec};
use ft_base::{room, Res};
use ft_draw::{List, Rect, Rgba, Type};
use ft_link::handoff::{Kind, Parcel, State};
use ft_view::{scene::Moment, toy::Toy, Input, Intent, Keys};

pub(super) fn sample(me: Peer) -> Res<Parcel> {
    let mut b = room::zeros::<u8>(65536)?;
    let name = me.name();
    for (index, line) in b.chunks_exact_mut(64).enumerate() {
        line.fill(b' ');
        line[..name.len()].copy_from_slice(name.as_bytes());
        line[12..16].copy_from_slice(b"UDS ");
        for j in 0..4 {
            line[59 + j] = b'0' + (((index + 1) / 10usize.pow(3 - j as u32)) % 10) as u8;
        }
        line[63] = b'\n';
    }
    Parcel::new(Kind::Note, b)
}

#[derive(Default)]
struct Check {
    desk: Option<Desk>,
    seen: Option<View>,
    keys: Keys,
    host: bool,
    own: Option<u8>,
    back: bool,
}
#[cfg(target_os = "horizon")]
pub(crate) fn new() -> Box<dyn Toy> {
    Box::<Check>::default()
}
#[cfg(not(target_os = "horizon"))]
pub fn fixture(seen: Option<View>) -> Box<dyn Toy> {
    Box::new(Check { seen, own: Some(4), ..Check::default() })
}
fn status(p: &Pen, seen: Option<View>) -> &'static str {
    let Some(v) = seen else { return p.tr("메모", "Note") };
    match v.stop {
        None if v.other.is_some() => p.tr("연결됨", "Connected"),
        None => p.tr("연결 중", "Connecting"),
        Some(Stop::Closed) => p.tr("연결 종료", "Disconnected"),
        Some(Stop::Lid) => p.tr("덮개 닫힘", "Lid closed"),
        Some(Stop::Home) => "HOME",
        Some(Stop::Sleep) => "Zzz",
        Some(Stop::Third) => "3DS × 3",
        Some(Stop::Wireless) => p.tr("통신 오류", "Link error"),
        Some(Stop::Lost) => p.tr("연결 끊김", "Link lost"),
        Some(Stop::Timeout) => p.tr("응답 시간 초과", "Timed out"),
        Some(Stop::Memory) => p.tr("메모리 부족", "Not enough memory"),
        Some(Stop::File) => p.tr("SD 카드 확인", "Check SD card"),
    }
}
fn row(p: &mut Pen, y: f32, title: &str, state: State) {
    let state_text = match state {
        State::Empty => "",
        State::Offered => p.tr("메모", "Note"),
        State::Moving(done, total) => &format!("{done} / {total}"),
        State::Saving => p.tr("메모 저장 중", "Saving note"),
        State::Done => p.tr("완료", "Done"),
        State::Refused => p.tr("거절됨", "Refused"),
        State::Failed => p.tr("저장하지 못함", "Not saved"),
        State::Stopped => p.tr("취소됨", "Canceled"),
    };
    arrow(p, 32., y + 10., y < 120.);
    p.hand((48., y), -0.02, 87., BLUE, title);
    line(p, 143., y, 136., state_text)
}
fn line(p: &mut Pen, x: f32, y: f32, w: f32, text: &str) {
    let f = p.t.fitting(p.font(), w, text);
    let text = kit::fitting(p.t, f, text, w);
    p.write(f, (x, y), 0., INK, &text)
}
fn key(p: &mut Pen, y: f32, button: &str, text: &str) {
    kit::circle_with(p, Rect::new(42., y - 1., 23., 23.), y as u32, 1., RED);
    p.write(p.font(), (49., y + 2.), 0., RED, button);
    line(p, 89., y, 187., text)
}
fn arrow(p: &mut Pen, x: f32, y: f32, up: bool) {
    let d = if up { 1. } else { -1. };
    let end = (x, y - 8. * d);
    for (i, a) in [(x, y + 8. * d), (x - 5., y - d), (x + 5., y - d)].into_iter().enumerate() {
        kit::stroke(p, a, end, 22 + i as u32, 1., RED)
    }
}
fn tally(p: &mut Pen, v: View) {
    let on = kit::askew(p, (153., 85.), (230., 125.), -0.05, Stock::Cream, Ruling::Grid(10.), 0.);
    kit::tape(p, (196., 18.), 0.1, 83);
    if v.other.is_none() {
        p.hand(on.at(-92., -43.), -0.05, 184., BLUE, &v.me.name());
        for (j, s) in ["UDS          0001", "UDS          0002", "UDS          1024"].iter().enumerate() {
            p.hand(on.at(-88., -15. + j as f32 * 22.), -0.05, 182., INK, s);
        }
        return;
    }
    for (x, state, who) in [(-103., v.sending, Some(v.me)), (17., v.taking, v.other)] {
        if let Some(peer) = who {
            p.hand(on.at(x, -58.), -0.05, 88., BLUE, &peer.name());
        }
        let pieces = match state {
            State::Saving | State::Done => 64,
            State::Moving(n, _) => n.min(64),
            _ => 0,
        };
        for j in 0..pieces {
            let (a, b) = (x + (j % 8) as f32 * 10., -28. + (j / 8) as f32 * 10.);
            kit::stroke(p, on.at(a, b), on.at(a + 6., b - 7.), j as u32, 1., BLUE)
        }
        if state == State::Done {
            kit::tick_box(p, on.at(x + 84., -53.), true);
        }
        if matches!(state, State::Stopped | State::Refused | State::Failed) {
            kit::stroke(p, on.at(x, -35.), on.at(x + 78., 40.), 4, 1., RED);
            kit::stroke(p, on.at(x, 40.), on.at(x + 78., -35.), 5, 1., RED);
        }
    }
}
impl Toy for Check {
    fn group(&self) -> u16 {
        art::PC
    }
    fn also(&self) -> &'static [u16] {
        self.seen
            .and_then(|s| s.other)
            .map(|p| p.model)
            .or(self.own)
            .map_or(pc::ALSO, |model| &pc::WITH[model.min(5) as usize])
    }
    fn step(&mut self, _m: &Moment, i: &Input, _out: &mut Vec<Intent>) -> bool {
        let new = self.own.is_none();
        self.own = Some(_m.model.status().model);
        let down = i.keys.without(self.keys);
        self.keys = i.keys;
        if new {
            return true;
        }
        if down.has(Keys::B) {
            self.desk = None;
            self.back = true;
            return true;
        }
        #[cfg(target_os = "horizon")]
        if self.desk.is_none() && self.seen.is_none() && down.has(Keys::A | Keys::X) {
            self.host = down.has(Keys::A);
            let (radio, me) = super::native::Uds::start(_m.model.status().model);
            let (desk, work) = super::radio::begin(radio, self.host, me, Some(super::radio::Leaf::Sample));
            _out.push(Intent::Work(work));
            self.desk = Some(desk);
        }
        let Some(d) = &self.desk else { return false };
        let Some(v) = d.look() else { return false };
        let old = self.seen.replace(v);
        if let Some(prev) = old.filter(|s| s.other.is_some() && v.stop.is_none()) {
            if down.has(Keys::Y) && prev.sending == State::Empty {
                d.touch(Hand::Give);
            } else if prev.taking == State::Offered && down.has(Keys::A | Keys::X) {
                d.touch(if down.has(Keys::X) { Hand::Refuse } else { Hand::Take });
            }
        }
        old != self.seen
    }
    fn rest(&self) -> u32 {
        if self.desk.is_some() && self.seen.is_none_or(|s| s.stop.is_none()) {
            50
        } else {
            u32::MAX
        }
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        self.desk = None
    }
    fn hand_in(&mut self, _: &mut Vec<Intent>) {
        if let Some(d) = &self.desk {
            d.close()
        }
    }
    fn back(&self) -> bool {
        self.back
    }

    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, kit::Side::Top);
        kit::paper(p, Rect::new(13., 22., 277., 199.), Stock::Cream, Ruling::Lines(37.), 33.);
        kit::tape(p, (218., 24.), 0.09, 46);
        kit::label(p, (102., 24.), 161., "Fliptune  UDS", -0.05);
        let title = status(p, self.seen);
        line(p, 28., 64., 242., title);
        if let Some(v) = self.seen {
            row(p, 102., &v.me.name(), v.sending);
            if let Some(o) = v.other {
                row(p, 139., &o.name(), v.taking);
            } else if v.stop.is_none() {
                if self.host {
                    key(p, 139., "A", p.tr("연결 준비", "Ready"));
                } else {
                    key(p, 139., "X", p.tr("찾는 중", "Searching"));
                }
            }
        } else {
            line(p, 28., 102., 230., "64 KiB");
            p.hand((28., 143.), -0.02, 210., BLUE, "0001   · · ·   1024");
        }
        let far = self.seen.and_then(|s| s.other);
        if let Some(model) = far.map(|o| o.model).or(self.own) {
            let console = &pc::POCKETS[model.min(5) as usize];
            let (w, h) = console.size();
            p.l.sprite(console, 398. - w, 12., Rgba::WHITE, 0.);
            let name =
                far.map(|o| o.name())
                    .unwrap_or_else(|| if matches!(model, 3 | 5) { "2DS".into() } else { "3DS".into() });
            kit::label(p, (342., h + 25.), 108., &name, 0.05);
        }
        p.hand((28., 179.), -0.02, 230., BLUE, "64 × 1024 B");
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, kit::Side::Bottom);
        if let Some(v) = self.seen.filter(|v| {
            v.stop.is_some() || v.other.is_none() || (v.sending != State::Empty && v.taking != State::Offered)
        }) {
            tally(p, v);
            kit::paper(p, Rect::new(26., 165., 246., 49.), Stock::White, Ruling::Plain, 0.);
            key(p, 178., "B", p.tr("돌아가기", "Back"));
            return;
        }
        let offer = self.seen.is_some_and(|v| v.taking == State::Offered);
        let copy = self.seen.is_some_and(|v| v.sending == State::Empty);
        let n = if self.seen.is_none() { 3 } else { 1 + usize::from(copy) + 2 * usize::from(offer) };
        let h = n as f32 * 36. + 28.;
        let mut y = 120. - h / 2.;
        kit::paper(p, Rect::new(25., y, 270., h), Stock::White, Ruling::Lines(36.), 9.);
        kit::tape(p, (198., y), -0.07, 65);
        y += 18.;
        if self.seen.is_none() {
            key(p, y, "A", p.tr("연결 준비", "Ready"));
            key(p, y + 36., "X", p.tr("찾기", "Find"));
            y += 72.;
        }
        if copy {
            key(p, y, "Y", p.tr("복사", "Copy"));
            y += 36.;
        }
        if offer {
            key(p, y, "A", p.tr("메모 저장", "Save note"));
            key(p, y + 36., "X", p.tr("취소", "Cancel"));
            y += 72.;
        }
        key(p, y, "B", p.tr("돌아가기", "Back"));
    }
}
