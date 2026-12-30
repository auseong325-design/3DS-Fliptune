// SPDX-License-Identifier: MIT
//! What the buttons do on the play page, as the owner wants it. The four on the shoulders do it everywhere. B always goes back
//! and START always turns the screens off, and the glass shows everything, so nobody can lock himself out.
use super::*;

/// Kept by number: new ones go to the end
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty {
    Nothing = 1,
    Toggle,
    Prev,
    Next,
    Back,
    On,
    Star,
    Menu,
    Search,
    Queue,
    Lyrics,
    Repeat,
    Shuffle,
    Ab,
    Dark,
    Drawer,
    Note,
    Upper,
}
impl Duty {
    const ALL: [Duty; model::DUTIES as usize - 1] = {
        use Duty::*;
        [
            Nothing, Toggle, Prev, Next, Back, On, Star, Menu, Search, Queue, Lyrics, Repeat, Shuffle, Ab, Dark,
            Drawer, Note, Upper,
        ]
    };
    /// The thing on the play page that does the same
    fn thing(self) -> Option<Thing> {
        Some(match self {
            Duty::Toggle => Thing::Big(1),
            Duty::Prev => Thing::Big(0),
            Duty::Next => Thing::Big(2),
            Duty::Star => Thing::Star,
            Duty::Repeat => Thing::Small(0),
            Duty::Shuffle => Thing::Small(1),
            Duty::Lyrics => Thing::Small(2),
            Duty::Menu => Thing::Small(3),
            Duty::Drawer => Thing::Tab(3),
            _ => return None,
        })
    }
}
/// As they stand on their sheet after `as usual`, two side by side: what belongs to the music on the first leaf, what leads
/// elsewhere on the second
const SHOWN: [Duty; model::DUTIES as usize - 1] = {
    use Duty::*;
    [
        Nothing, Toggle, Star, Prev, Next, Back, On, Repeat, Shuffle, Ab, Dark, Menu, Search, Queue, Lyrics, Drawer,
        Note, Upper,
    ]
};
pub fn shown() -> impl Iterator<Item = u8> {
    core::iter::once(0).chain(SHOWN.iter().map(|&d| d as u8))
}
/// What it is called; 0 is `as usual`. The last ones are called what they are called elsewhere.
pub fn name(w: &'static Words, duty: u8) -> &'static str {
    const DRAWER: u8 = Duty::Drawer as u8;
    const NOTE: u8 = Duty::Note as u8;
    match duty {
        DRAWER => w.drawer,
        NOTE => w.note,
        _ => w.duties.get(duty as usize).copied().unwrap_or(w.upper),
    }
}
/// Places in `Model::duties` and in `Words::buttons`: one key each, then short and long for the shoulders, then the C-stick
const PLAIN: [(Keys, u8); 8] = [
    (Keys::A, 0),
    (Keys::X, 1),
    (Keys::Y, 2),
    (Keys::SELECT, 3),
    (Keys::LEFT, 4),
    (Keys::RIGHT, 5),
    (Keys::UP, 6),
    (Keys::DOWN, 7),
];
const SHOULDERS: [(Keys, u8); 4] = [(Keys::L, 8), (Keys::R, 10), (Keys::ZL, 12), (Keys::ZR, 14)];
/// Left, right, up, down
const STICK: u8 = 16;
/// Buttons that only the newer consoles have begin here
const NEWER: usize = 12;

/// The buttons this console has
pub fn there(m: &dyn Model) -> core::ops::Range<usize> {
    0..if m.status().new { model::BUTTONS } else { NEWER }
}
pub fn duty(m: &dyn Model, button: u8) -> Duty {
    let own = m.duties()[button as usize];
    let left_hand = m.setting(Setting::LeftHand) == 1;
    Duty::ALL.get((own as usize).wrapping_sub(1)).copied().unwrap_or(match button {
        0 => Duty::Toggle,
        1 => Duty::Menu,
        2 => Duty::Search,
        3 => Duty::Star,
        6 | 7 => Duty::Queue,
        8 | 12 if left_hand => Duty::Toggle,
        4 | 8 | 12 => Duty::Prev,
        5 | 10 | 14 => Duty::Next,
        9 | 13 | 16 => Duty::Back,
        11 | 15 | 17 => Duty::On,
        _ => Duty::Nothing,
    })
}
impl Screens {
    fn run(&mut self, m: &dyn Model, t: &Type, d: Duty, out: &mut Vec<Intent>) {
        match d {
            Duty::Nothing => {}
            Duty::Back => out.push(Intent::SeekBy(-5000)),
            Duty::On => out.push(Intent::SeekBy(5000)),
            Duty::Search => {
                self.sound(Touch::Open);
                self.go(m, Page::Search);
                self.typing = true;
            }
            Duty::Queue if m.rows(Shelf::Queue) > 0 => {
                self.sound(Touch::Tab);
                self.go(m, Page::Queue);
                self.queue.choose(self.queue.chosen.saturating_add_signed(self.way()), true);
            }
            Duty::Queue => self.sound(Touch::Stop),
            Duty::Ab => {
                self.sound(Touch::On);
                out.push(Intent::Ab);
            }
            Duty::Dark => {
                self.dark = true;
                self.sound(Touch::Off);
            }
            Duty::Menu => {
                self.go(m, Page::Play);
                self.menu(m);
            }
            Duty::Note if m.now().state == model::Playing::Nothing => self.sound(Touch::Stop),
            Duty::Note => {
                self.sound(Touch::Open);
                self.note(m);
            }
            Duty::Upper => {
                self.sound(Touch::On);
                out.push(Intent::Set(Setting::Upper, (m.setting(Setting::Upper).clamp(0, 3) + 1) % 4));
            }
            _ => {
                if let Some(thing) = d.thing() {
                    self.act(m, t, thing, 0, out);
                }
            }
        }
    }
    /// It is held: through the song it goes on and on, everything else is done once.
    fn run_on(&mut self, m: &dyn Model, t: &Type, d: Duty, (ms, dt): (u32, u32), out: &mut Vec<Intent>) {
        match d {
            Duty::Back | Duty::On => self.seeking(ms, dt, d == Duty::On, out),
            _ => {
                if self.repeats(ms, dt, |_| u32::MAX) {
                    self.run(m, t, d, out);
                }
            }
        }
    }
    /// Short when it is let go, long while it is held
    pub(super) fn shoulders(&mut self, m: &dyn Model, t: &Type, dt: u32, out: &mut Vec<Intent>) {
        let k = self.hand.keys;
        for (key, b) in SHOULDERS {
            let (short, long, ms) = (duty(m, b), duty(m, b + 1), k.ms(key));
            if k.held.has(key) {
                self.run_on(m, t, long, (ms, dt), out);
            } else if k.up.has(key) && (ms < LONG || long == Duty::Nothing) {
                self.run(m, t, short, out);
            }
        }
    }
    /// The other buttons on the play page, and those of them that the words of the song leave free
    pub(super) fn duties(&mut self, m: &dyn Model, t: &Type, i: &Input, out: &mut Vec<Intent>) {
        let (k, page) = (self.hand.keys, self.page);
        for (key, b) in PLAIN {
            if page == Page::Lyrics && matches!(b, 1 | 2 | 6 | 7) {
                continue;
            }
            let d = duty(m, b);
            if k.down.has(key) {
                self.run(m, t, d, out);
            } else if k.held.has(key) && matches!(d, Duty::Back | Duty::On) {
                self.run_on(m, t, d, (k.ms(key), i.dt), out);
            }
            if self.page != page || self.sheet.is_some() {
                return;
            }
        }
        if page == Page::Play {
            self.flick(m, t, i, out);
        }
    }
    /// The C-stick as four buttons
    fn flick(&mut self, m: &dyn Model, t: &Type, i: &Input, out: &mut Vec<Intent>) {
        let (x, y) = i.stick;
        let far = x.abs().max(y.abs());
        match &mut self.flicked {
            Some(_) if far < 0.35 => self.flicked = None,
            Some((b, ms)) => {
                *ms += i.dt;
                let (d, ms) = (duty(m, *b), *ms);
                if matches!(d, Duty::Back | Duty::On) {
                    self.run_on(m, t, d, (ms, i.dt), out);
                }
            }
            None if far > 0.6 => {
                let to = if x.abs() > y.abs() { (x > 0.0) as u8 } else { 2 + (y < 0.0) as u8 };
                self.flicked = Some((STICK + to, 0));
                self.buttons = true;
                self.run(m, t, duty(m, STICK + to), out);
            }
            None => {}
        }
    }
    /// What a button that is held presses down on the play page
    pub(super) fn duty_down(&self, m: &dyn Model) -> Option<Thing> {
        let k = self.hand.keys.held;
        let all = PLAIN.into_iter().chain(SHOULDERS).filter(|b| k.has(b.0));
        all.filter_map(|(_, b)| duty(m, b).thing()).next()
    }
}
