// SPDX-License-Identifier: GPL-3.0-only
//! Each row in the four modules below runs against the same interruptions in CASES.
//! The shell and pages are real. A memory card, clock and counting devices stand in for hardware.
//! Song-end columns apply only where a song is advancing. Additional tests put a hand
//! on a control in the very frame where the stop takes effect.
use super::*;
use crate::senses::{Camera, Microphone, Samples};
use ft_table::page;
use ft_view::model::{Eye, Playing, Seeing, Shoot, Shot};
use ft_view::Shelf;
use Happened::*;

mod controls;
mod films;
mod pages;
mod playback;

pub(super) struct Device(pub Arc<Fake>);
impl Microphone for Device {
    fn start(&mut self, _: u64) -> Result<(), i32> {
        assert!(!self.0.mic.swap(true, Relaxed));
        Ok(())
    }
    fn poll(&mut self, _: u64, s: &mut Samples) -> Result<(), i32> {
        assert!(self.0.mic.load(Relaxed));
        s.push(&[600; 320]);
        Ok(())
    }
    fn stop(&mut self) {
        assert!(self.0.mic.swap(false, Relaxed));
    }
}
impl Camera for Device {
    fn want(&mut self, eye: Eye) {
        self.0.camera.store(eye != Eye::Off, Relaxed);
    }
    fn close(&mut self) -> Option<Shot> {
        self.want(Eye::Off);
        None
    }
    fn seeing(&mut self) -> Seeing {
        Seeing::Yes(self.0.now.load(Relaxed) as u32)
    }
    fn shoot(&mut self, _: Shoot) {
        assert!(self.0.camera.load(Relaxed));
        self.0.shots.fetch_add(1, Relaxed);
    }
    fn shot(&mut self) -> Option<Shot> {
        None
    }
}

fn ready() -> Bench {
    // Hundreds of independent starts. No need to spend a megabyte on each unseen group.
    let mut b = Bench::fixture(music(1, 3, 12_000), Console { lid: true, ..Console::default() }, 32);
    b.whole();
    b.view().unwrap().rest = 16;
    b.happens(Plug(true));
    b.run(1_100);
    b
}

fn pen(b: &mut Bench, at: Option<(f32, f32)>) {
    b.view().unwrap().touch = at;
    b.run(80);
}

fn put_away(b: &mut Bench) {
    let mut out = Vec::new();
    b.view().unwrap().page_under_test.take().unwrap().leave(&mut out);
    for i in out {
        b.wish(i);
    }
    b.run(80);
    assert!(!b.fake.mic.load(Relaxed) && !b.fake.camera.load(Relaxed));
}

fn give(b: &mut Bench, g: ft_view::toy::Given) {
    b.view().unwrap().page_under_test.as_mut().unwrap().given(g);
}

/// Each cell begins with a fresh card and a plug which has been steady for a second.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Home,
    Quit,
    Shut,
    TenMinutes,
    Pull,
    Replug,
    Sleep,
    Answer,
    Miss,
    Low,
    Charge,
    Card,
    End,
    Last,
    BadNext,
    Memory,
    ShutPull,
    HomeShut,
    ShutBell,
}
use Case::*;
const CASES: &[Case] = &[
    Home, Quit, Shut, TenMinutes, Pull, Replug, Sleep, Answer, Miss, Low, Charge, Card, End, Last, BadNext, Memory,
    ShutPull, HomeShut, ShutBell,
];
impl Case {
    fn leaves(self) -> bool {
        matches!(self, Home | Quit | Shut | TenMinutes | ShutPull | HomeShut | ShutBell)
    }
    fn stops(self) -> bool {
        matches!(self, Quit | Pull | Replug | Sleep | Last | ShutPull)
    }
    fn end(self) -> bool {
        matches!(self, End | Last | BadNext)
    }
    fn start(self, b: &mut Bench) {
        b.wish(Intent::Play(Shelf::Songs, if self == Last { 2 } else { 0 }));
        b.run(700);
        assert!(b.loud);
    }
    fn interrupt(self, b: &mut Bench) {
        use ft_view::model::{Clock, Wake};
        let devices = (b.fake.mic.load(Relaxed), b.fake.camera.load(Relaxed));
        let opening = b.shown().film().is_some_and(|f| f.state == ft_view::model::Reeling::Opening);
        match self {
            Home | Quit | HomeShut => {
                // Like the app, there are no UI frames while HOME owns the console.
                b.p.ui.happened(Away);
                assert!(!b.fake.mic.load(Relaxed) && !b.fake.camera.load(Relaxed));
                b.fake.now.fetch_add(1_000_000, Relaxed);
                if self == Quit {
                    b.p.ui.happened(Closing);
                    return;
                }
                b.p.ui.happened(Back);
                if self == HomeShut {
                    // Life polls the hinge on its first look after the Back callback.
                    b.happens(Lid(true));
                    b.run(1_000);
                    b.happens(Lid(false));
                }
                b.fake.wakes[MAIN].store(true, Relaxed);
            }
            Shut | TenMinutes | ShutPull | ShutBell => {
                if self == ShutBell {
                    b.wish(Intent::Wake(Clock::Timer, Some(Wake { at: 100, song: false, days: 0 })));
                }
                b.happens(Lid(true));
                assert!(!b.fake.mic.load(Relaxed) && !b.fake.camera.load(Relaxed));
                assert!(!b.w.lights && b.w.sensors == 0);
                b.run(1_000);
                if self == TenMinutes {
                    b.fake.now.fetch_add(599_000_000, Relaxed);
                }
                if self == ShutPull {
                    b.happens(Plug(false));
                    assert!(!b.loud);
                }
                if self == ShutBell {
                    assert_eq!(b.shown().ringing(), Some(Clock::Timer));
                }
                b.happens(Lid(false));
            }
            Pull | Replug => {
                b.happens(Plug(false));
                assert!(!b.loud);
                if self == Replug {
                    b.happens(Plug(true));
                    b.run(1_100);
                }
            }
            Sleep if opening => {}
            Sleep => {
                b.wish(Intent::Sleep(Some(1)));
                b.fake.now.fetch_add(60_000_000, Relaxed);
            }
            Answer | Miss => {
                let d = b.shown().status().date;
                let at = (d.hour as u32 * 60 + d.min as u32 + 1) % 1440;
                b.wish(Intent::Wake(Clock::Alarm, Some(Wake { at, song: false, days: 0 })));
                if !opening {
                    b.fake.now.fetch_add(60_000_000, Relaxed);
                }
                b.run(1_300);
                assert_eq!(b.shown().ringing(), Some(Clock::Alarm));
                if self == Answer {
                    let before = b.view().unwrap().pressed;
                    b.press(Keys::A);
                    assert_eq!(b.view().unwrap().pressed, before);
                } else {
                    b.fake.now.fetch_add(120_000_000, Relaxed);
                }
            }
            Low | Charge => {
                *b.fake.power.lock().unwrap() = (1, self == Charge);
            }
            Card => {
                b.fake.gone.store(true, Relaxed);
                b.p.ui.send(crate::trade::Order::Check);
                b.until("card gone", |b| b.shown().note() == Some(ft_view::model::Note::CardGone));
                b.fake.gone.store(false, Relaxed);
                b.p.ui.send(crate::trade::Order::Check);
                b.run(1_200);
            }
            End | Last | BadNext => {
                if self == BadNext {
                    b.fake.mem.put("/Music/Album 000/02 Song 0-2.au", vec![0; 5000]);
                }
                b.wish(Intent::Seek(11_500));
                b.run(1_000);
            }
            // The shell signal sent on allocation failure. The projector test also refuses an open.
            Memory => b.p.ui.no_memory(),
        }
        b.run(800);
        assert_eq!(b.shown().ringing(), None, "{self:?}");
        if matches!(self, Low | Charge) {
            let s = b.shown().status();
            assert_eq!((s.battery, s.charging), (1, self == Charge));
        }
        if devices.1 {
            assert!(b.fake.camera.load(Relaxed), "{self:?}");
        }
    }
}
