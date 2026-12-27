// SPDX-License-Identifier: GPL-3.0-only
//! Hands that do anything a person might do, for hours: listen, tap, scroll, press everything, close the lid, pull the plug, go
//! to HOME and come back. The same seed does the same.
use crate::card::Blow;
use crate::hand::{Do, Order};
use crate::shelf::Torn;
use crate::sim::MS;
use ft_base::Rng;
use ft_view::{Keys, Setting};
use std::collections::VecDeque;

pub struct Monkey {
    r: Rng,
    next: VecDeque<Do>,
    plug: bool,
    /// Where it touched lately: people touch the same place again
    spots: [(f32, f32); 4],
    /// Paths of songs that may disappear or break. Empty: the card is left in peace.
    pub songs: Vec<String>,
    /// Cuts the power now and then
    pub cuts: bool,
    /// In a hurry, through all pages and settings, and everything goes wrong that can
    pub storm: bool,
}
const BUTTONS: [Keys; 14] = [
    Keys::A,
    Keys::B,
    Keys::X,
    Keys::Y,
    Keys::L,
    Keys::R,
    Keys::UP,
    Keys::DOWN,
    Keys::LEFT,
    Keys::RIGHT,
    Keys::START,
    Keys::SELECT,
    Keys::ZL,
    Keys::ZR,
];

impl Monkey {
    pub fn new(seed: u32, plug: bool) -> Monkey {
        Monkey {
            r: Rng::new(seed ^ 0x6d6f_6e6b),
            next: VecDeque::new(),
            plug,
            spots: [(160.0, 120.0); 4],
            songs: vec![],
            cuts: false,
            storm: false,
        }
    }
    fn between(&mut self, a: u32, b: u32) -> u32 {
        a + self.r.below(b - a + 1)
    }
    /// Short ones often, long ones now and then
    fn wait(&mut self, least: u32, most: u32) {
        let x = self.r.range(0.0, 1.0);
        let most = if self.storm { most.min(least * 20).min(20_000) } else { most };
        let ms = least as f32 * (most as f32 / least as f32).powf(x * x);
        self.next.push_back(Do::Wait(ms as u32));
    }
    fn spot(&mut self) -> (f32, f32) {
        let i = self.r.below(4) as usize;
        match self.r.below(10) {
            0..=3 => {}
            // the strip at the bottom, and the edges
            4 => self.spots[i] = (self.r.below(320) as f32, self.between(205, 239) as f32),
            5 => self.spots[i] = ([0.0, 319.0][self.r.below(2) as usize], self.r.below(240) as f32),
            _ => self.spots[i] = (self.r.below(320) as f32, self.r.below(240) as f32),
        }
        self.spots[i]
    }
    fn button(&mut self) -> Keys {
        BUTTONS[self.r.below(BUTTONS.len() as u32) as usize]
    }
    fn way(&mut self) -> (f32, f32) {
        let straight = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
        let (x, y) = straight[self.r.below(4) as usize];
        let far = self.r.range(0.2, 1.0);
        let round = |v: f32| (v * 100.0).round() / 100.0;
        (round(x * far + self.r.range(-0.1, 0.1)), round(y * far + self.r.range(-0.1, 0.1)))
    }
    fn plug(&mut self) {
        self.plug = !self.plug;
        self.next.push_back(Do::Plug(self.plug));
    }
    pub fn next(&mut self) -> Do {
        loop {
            if let Some(d) = self.next.pop_front() {
                return d;
            }
            self.think();
        }
    }
    /// Another page, another setting, another time, less memory
    fn change(&mut self) {
        match self.r.below(23) {
            20..=22 if self.songs.len() > 1 => self.lists(),
            0..=9 => {
                // two of three times the drawer, for there is the most to be found
                let tab = if self.r.below(3) > 0 { 3 } else { self.r.below(5) };
                self.next.push_back(Do::Touch((32.0 + 64.0 * tab as f32, 14.0), 60));
                self.wait(100, 1000);
            }
            10..=12 => {
                let v = self.r.below(3) as i32;
                self.next.push_back(Do::Set(Setting::Theme, v));
            }
            13..=15 => {
                let s = Setting::ALL[self.r.below(Setting::ALL.len() as u32) as usize];
                let most = [3, 5, 16][self.r.below(3) as usize];
                let v = self.r.below(most) as i32;
                // the ear knows a song by what its two sides have to do with each other: a radio would take that away
                if s != Setting::Guise {
                    self.next.push_back(Do::Set(s, v));
                }
            }
            16 => {
                let far = [61, 3_600, 90_000, 40_000_000, 900_000_000][self.r.below(5) as usize];
                let d = self.r.below(far) as i64 - far as i64 / 2;
                self.next.push_back(Do::Clock(d));
            }
            17 => {
                let d = Do::Battery(self.r.below(6) as u8, self.r.below(2) == 0);
                self.next.push_back(d);
            }
            18 => {
                let mixed = self.r.below(2) == 0;
                self.next.push_back(Do::Play(mixed));
            }
            _ if !self.songs.is_empty() => {
                let kb = [300, 600, 1500, 4000][self.r.below(4) as usize];
                self.next.push_back(Do::Memory(Some(kb)));
                self.wait(1000, 20_000);
                self.next.push_back(Do::Memory(None));
            }
            _ => {}
        }
    }
    fn think(&mut self) {
        if self.storm && self.r.below(4) == 0 {
            return self.change();
        }
        match self.r.below(100) {
            0..=29 => {
                for _ in 0..self.between(1, 6) {
                    let (p, ms) = (self.spot(), self.between(30, 160));
                    self.next.push_back(Do::Touch(p, ms));
                    self.wait(60, 3000);
                }
            }
            30..=41 => {
                // scrolling, one push after the other
                let (x, down) = (self.between(20, 300) as f32, self.r.below(2) == 0);
                for _ in 0..self.between(1, 5) {
                    let (a, b) = (self.between(150, 220) as f32, self.between(20, 110) as f32);
                    let (a, b) = if down { (b, a) } else { (a, b) };
                    let drift = x + self.r.below(30) as f32 - 15.0;
                    let ms = self.between(60, 500);
                    self.next.push_back(Do::Drag((x, a), (drift, b), ms));
                    self.wait(40, 800);
                }
            }
            42..=46 => {
                let (a, b, ms) = (self.spot(), self.spot(), self.between(80, 1500));
                self.next.push_back(Do::Drag(a, b, ms));
                self.wait(100, 2000);
            }
            47..=49 => {
                let p = self.spot();
                let ms = self.between(400, 2500);
                self.next.push_back(Do::Touch(p, ms));
                self.wait(100, 3000);
            }
            50..=66 => {
                let mut k = self.button();
                for _ in 0..self.between(1, 8) {
                    if self.r.below(3) == 0 {
                        k = self.button();
                    }
                    let ms = if self.r.below(8) == 0 { self.between(300, 2500) } else { self.between(20, 140) };
                    self.press(k, ms);
                    self.wait(30, 2000);
                }
            }
            67..=68 => {
                let k = self.button() | self.button();
                let ms = self.between(30, 1500);
                self.press(k, ms);
            }
            69..=72 => {
                // as fast as it goes
                for _ in 0..self.between(8, 30) {
                    let d =
                        if self.r.below(2) == 0 { Do::Press(self.button(), 20) } else { Do::Touch(self.spot(), 20) };
                    self.next.push_back(d);
                }
            }
            73..=77 => {
                for _ in 0..self.between(1, 4) {
                    let (way, ms) = (self.way(), self.between(80, 2500));
                    self.next.push_back(if self.r.below(4) == 0 { Do::Stick(way, ms) } else { Do::Pad(way, ms) });
                    self.wait(30, 800);
                }
            }
            78..=82 => self.pocket(),
            83..=85 => self.plug(),
            86..=88 => self.home(),
            89 => {
                let v = self.r.below(64) as u8;
                self.next.push_back(Do::Volume(v));
            }
            90 => {
                let v = self.r.below(11) as f32 / 10.0;
                self.next.push_back(Do::Depth(v));
            }
            91 => {
                let (x, y) = self.way();
                self.next.push_back(Do::Tilt((x, y)));
            }
            92 if !self.songs.is_empty() => self.card(),
            94..=97 if self.storm && !self.songs.is_empty() => self.card(),
            93 if self.cuts && self.r.below(8) == 0 => {
                let d = [Do::Cut(Torn::Short), Do::Cut(Torn::Length), Do::Cut(Torn::Junk), Do::Again];
                let d = d[self.r.below(4) as usize].clone();
                self.next.push_back(d);
            }
            94 | 95 => self.music(),
            98 if self.songs.len() > 1 => self.lists(),
            96 => self.taste(),
            _ => self.wait(2_000, 600_000),
        }
    }
    /// Fingers that go anywhere seldom find the way to a song, and a player that is silent has nothing to do.
    fn music(&mut self) {
        let mixed = self.r.below(2) == 0;
        self.next.push_back(Do::Play(mixed));
        self.wait(300, 900_000);
    }
    /// START held for a second locks the player, and whoever forgets that has touched nothing from then on.
    fn press(&mut self, k: Keys, ms: u32) {
        if !k.has(Keys::START) || ms < 900 {
            return self.next.push_back(Do::Press(k, ms));
        }
        self.next.push_back(Do::Press(k, 1_200));
        for _ in 0..self.r.below(6) {
            self.wait(50, 5_000);
            let d = if self.r.below(2) == 0 { Do::Press(self.button(), 60) } else { Do::Touch(self.spot(), 60) };
            self.next.push_back(d);
        }
        self.wait(50, 20_000);
        self.next.push_back(Do::Press(Keys::START, 1_200));
    }
    /// Lists are made and changed, files get names and go into the tin
    fn lists(&mut self) {
        for _ in 0..self.between(1, 12) {
            // files less often than lists: they would soon be gone
            let n = self.r.below(1 << 20);
            let n = if matches!(n % 16, 12 | 13) && self.r.below(3) > 0 { n - 10 } else { n };
            self.next.push_back(Do::Change(n));
            self.wait(20, 4_000);
        }
    }
    /// Another theme, or something else in the settings
    fn taste(&mut self) {
        const LAST: [(Setting, i32); 14] = [
            (Setting::Theme, 22),
            (Setting::Language, 2),
            (Setting::Letters, 1),
            (Setting::Clicks, 2),
            (Setting::Depth, 4),
            (Setting::Tilt, 1),
            (Setting::LeftHand, 1),
            (Setting::LidKeys, 1),
            (Setting::Level, 2),
            (Setting::Eq, 5),
            (Setting::AutoPlay, 1),
            (Setting::Opening, 2),
            (Setting::Saver, 8),
            (Setting::Motion, 1),
        ];
        // the theme is what changes most
        let i = self.r.below(2 * LAST.len() as u32) as usize;
        let (s, last) = LAST.get(i).copied().unwrap_or(LAST[0]);
        let v = self.r.below(last as u32 + 1) as i32;
        self.next.push_back(Do::Set(s, v));
        self.wait(100, 60_000);
    }
    /// Closed and into the pocket, mostly with headphones
    fn pocket(&mut self) {
        if !self.plug && self.r.below(3) > 0 {
            self.plug();
        }
        // one shuts the lid because music plays
        if self.r.below(3) > 0 {
            self.music();
        }
        self.next.push_back(Do::Lid(true));
        self.wait(200, 1_800_000);
        for _ in 0..self.r.below(4) {
            match self.r.below(6) {
                0 => self.plug(),
                1 | 2 => {
                    let k = [Keys::L, Keys::R][self.r.below(2) as usize];
                    self.next.push_back(Do::Press(k, 90));
                }
                3 => {
                    let v = self.r.below(64) as u8;
                    self.next.push_back(Do::Volume(v));
                }
                _ => {}
            }
            self.wait(100, 300_000);
        }
        self.next.push_back(Do::Lid(false));
        self.wait(200, 5000);
    }
    fn home(&mut self) {
        self.next.push_back(Do::Home);
        self.wait(100, 120_000);
        match self.r.below(6) {
            0 => self.plug(),
            1 => {
                self.next.push_back(Do::Lid(true));
                self.wait(300, 600_000);
                self.next.push_back(Do::Lid(false));
                self.wait(300, 3000);
            }
            _ => {}
        }
        self.next.push_back(Do::Back);
        self.wait(50, 5000);
    }
    fn card(&mut self) {
        let song = self.songs[self.r.below(self.songs.len() as u32) as usize].clone();
        let n = self.r.below(80);
        let order = match self.r.below(if self.storm { 12 } else { 8 }) {
            0 => Order::Pull,
            1 => Order::Full(true),
            2 | 3 => Order::Stall(self.between(500, 4800)),
            4 => Order::Shorts(self.between(1, 50)),
            5 => Order::OneIn(self.between(20, 500)),
            6 => Order::Damage(song),
            7 => Order::Remove(song),
            8 | 9 => Order::At(n, Blow::Stall(self.between(500, 4800) as u64 * MS)),
            10 => Order::At(n, Blow::Errors(self.r.below(6))),
            _ => Order::At(n, Blow::Gone),
        };
        self.next.push_back(Do::Card(order));
        self.wait(500, 60_000);
        self.next.push_back(Do::Card(Order::Insert));
    }
}
