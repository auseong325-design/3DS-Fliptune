// SPDX-License-Identifier: MIT
//! What the four parts know of each other: atomics and nothing else.
//!
//! Every wish that changes what is heard gets a new number, a *turn*, and so does every song named as the follower. Numbers
//! only grow. Whatever is on its way to the ear belongs to one turn, and a turn that is dead once stays dead:
//!
//!   the wanted turn     alive: Control wants it, or Voice went on to it by itself
//!   the follower        alive while Control names it
//!   everything else     dead: thrown away wherever it is met
//!
//! How a song hands over to the next one while Control may still change its mind:
//!  1. Control names the follower B in `next`. Feeder reads it and Cook makes its sound, both behind the end of A.
//!  2. The first piece of sound that B has a part in stands behind a gate in the sound ring. Voice passes it only after
//!     changing `next` from B to B + CLAIMED. From then on B is the present song, whether Control knows it or not.
//!  3. Control replaces B with a compare-exchange as well. One of the two comes first. If it was Voice, Control first makes
//!     B the wanted turn and only then names what follows B. So whoever reads `next` before `wish` never takes a song that
//!     has begun for one that was replaced.
//!  4. If it was Control, nobody will ever pass the gate of B. Cook puts the end of the ring back to the gate, takes its
//!     rate changer back to the moment before B, and tells Voice with `void` that this gate means nothing any more.
//!     The end of A is as it was, and the next follower can be joined to it.
//!
//! Between Feeder and Cook the same happens with the packets, see `packed.rs`.
use crate::{feeder::Start, speech::Speech, Bank, Track};
use alloc::{boxed::Box, sync::Arc};
use core::ptr::null_mut;
use core::sync::atomic::{fence, AtomicBool, AtomicPtr, AtomicU32, Ordering::*};
use ft_dsp::{eq::BANDS, guise, Frame};

pub const CLAIMED: u32 = 1 << 31;

/// What the owner wants of the present turn; the two low bits of `wish`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Pause = 0,
    Run = 1,
    /// Pause without a fade
    Cut = 2,
}

pub struct Plan {
    pub turn: u32,
    pub now: Option<Wanted>,
    pub next: Option<(u32, Track)>,
}
pub struct Wanted {
    pub track: Track,
    pub from_ms: u32,
    pub piece: Option<(u32, u32)>,
}

/// See `Shared::way`.
pub const HERE: u32 = u32::MAX;
pub struct Shared {
    /// Control: the wanted turn * 4 + mode, in one word so that no other song is ever heard by an old permission
    wish: AtomicU32,
    /// Control names the follower (0: none), Voice claims it
    next: AtomicU32,
    /// Cook: the newest follower whose gate means nothing any more
    pub void: AtomicU32,
    /// Cook: the newest turn whose last frame lies in the sound ring
    pub over: AtomicU32,
    /// Cook: nothing more has to be read of this turn
    pub enough: AtomicU32,
    /// Cook: the length of the song of turn `sized` in frames, which Feeder does not know. First the length, then the turn.
    pub length: AtomicU32,
    pub sized: AtomicU32,
    /// Feeder: the turn of the song that it opens or seeks in, 0: none; and how much of a hundred is done, `HERE`: nobody has told
    pub opening: AtomicU32,
    /// Cook may be emulating a different song while Feeder looks ahead.
    pub decoding: AtomicU32,
    /// Stop frees any retained decoder arena. Pause and seek do not.
    pub stopped: AtomicBool,
    pub opened: AtomicU32,
    /// Cook: the milliseconds that computed music has got to on its way to the place that is wanted. `HERE`: it is on no way
    pub way: AtomicU32,
    /// The newest plan of Control; Feeder never needs an older one
    pub plan: Mail<Plan>,
    /// Feeder: about the songs that it has begun to read, the present one and the follower
    pub starts: Mail<[Option<Arc<Start>>; 2]>,
    pub tone: Tone,
    pub bank: Mail<(u32, Arc<Bank>)>,
    pub speech: Mail<(u32, Option<Speech>)>,
    pub more: Mail<(u32, Option<Speech>)>,
    pub said: Said,
    pub ear: Ear,
    pub tap: Tap,
    /// Voice adds up milliseconds of unwanted silence, Control takes them
    pub dry: AtomicU32,
    /// Output frames from music scenes that have reached the speakers.
    pub music_frames: AtomicU32,
    /// Feeder sleeps because there is no room
    pub feeder_rests: AtomicBool,
    /// Cook has nothing to work on
    pub cook_idle: AtomicBool,
    /// Voice: music is heard, or should be and is not
    pub sounds: AtomicBool,
    /// Cook wants to be woken when no more than so many finished frames are left. 0: not at all
    pub cook_below: AtomicU32,
    /// The sound got short and is not yet plenty again
    pub short: AtomicBool,
}
/// Voice: about the sound beside the music
#[derive(Default)]
pub struct Said {
    /// Its number, and its place in milliseconds
    pub now: AtomicU32,
    pub at_ms: AtomicU32,
    /// The newest one that is over
    pub over: AtomicU32,
}
impl Shared {
    pub fn new() -> Self {
        Shared {
            wish: AtomicU32::new(0),
            next: AtomicU32::new(0),
            void: AtomicU32::new(0),
            over: AtomicU32::new(0),
            enough: AtomicU32::new(0),
            length: AtomicU32::new(0),
            sized: AtomicU32::new(0),
            opening: AtomicU32::new(0),
            decoding: AtomicU32::new(0),
            stopped: AtomicBool::new(true),
            opened: AtomicU32::new(HERE),
            way: AtomicU32::new(HERE),
            plan: Mail::new(),
            starts: Mail::new(),
            tone: Tone::new(),
            bank: Mail::new(),
            speech: Mail::new(),
            more: Mail::new(),
            said: Said::default(),
            ear: Ear::default(),
            tap: Tap::new(),
            dry: AtomicU32::new(0),
            music_frames: AtomicU32::new(0),
            feeder_rests: AtomicBool::new(false),
            cook_idle: AtomicBool::new(false),
            sounds: AtomicBool::new(false),
            cook_below: AtomicU32::new(0),
            short: AtomicBool::new(false),
        }
    }
    pub fn want(&self, turn: u32, mode: Mode) {
        self.wish.store(turn << 2 | mode as u32, Release);
    }
    pub fn wish(&self) -> (u32, Mode) {
        let w = self.wish.load(Acquire);
        (w >> 2, [Mode::Pause, Mode::Run, Mode::Cut, Mode::Cut][w as usize & 3])
    }
    pub fn dead(&self, turn: u32) -> bool {
        let next = self.next.load(Acquire) & !CLAIMED; // before `wish`, see above
        let now = self.wish().0;
        turn < now || turn > now && turn != next
    }
    /// Voice: is there a follower that has not begun?
    pub fn follows(&self) -> bool {
        let n = self.next.load(Acquire);
        n != 0 && n & CLAIMED == 0
    }
    /// Voice: is this one still to follow?
    pub fn names(&self, turn: u32) -> bool {
        self.next.load(Acquire) == turn
    }
    /// Voice: begins the follower, unless it was replaced.
    pub fn claim(&self, turn: u32) -> bool {
        self.next.compare_exchange(turn, turn | CLAIMED, AcqRel, Relaxed).is_ok()
    }
    /// Control: has Voice begun the follower?
    pub fn claimed(&self) -> bool {
        self.next.load(Acquire) & CLAIMED != 0
    }
    /// Control: names another follower. False if the old one has begun.
    pub fn rename(&self, old: u32, new: u32) -> bool {
        self.next.compare_exchange(old, new, AcqRel, Relaxed).is_ok()
    }
    /// How urgently sound is needed, for `fill` frames in a ring for `cap`: from 0 (half full) to 255 (empty). Above 128 this
    /// work goes before the screens, which then stand still. So it goes there only while music that is heard runs short, below
    /// a sixteenth of the ring, and stays until there is an eighth. After a wish there is nothing that could break off.
    pub fn hurry(&self, fill: u32, cap: u32) -> u8 {
        let few = cap / 16;
        if fill >= cap / 2 || self.cook_idle.load(Relaxed) {
            self.short.store(false, Relaxed);
            return 0;
        }
        if fill < few && self.sounds.load(Relaxed) {
            self.short.store(true, Relaxed);
            return (255 - fill * 126 / few) as u8;
        }
        if fill >= few * 2 {
            self.short.store(false, Relaxed);
        }
        if self.short.load(Relaxed) && self.sounds.load(Relaxed) {
            return 129;
        }
        (128 - fill * 128 / (cap / 2)) as u8
    }
    /// Before a part goes to sleep: leaves a note for the one who should wake it. After this call it has to look once more
    /// at what is missing: either the other one sees the note, or this one sees what the other has just done.
    pub fn note(&self, note: impl FnOnce(&Self)) {
        note(self);
        fence(SeqCst);
    }
    /// The other side: is there a note? Says yes once.
    pub fn noted(flag: &AtomicBool) -> bool {
        fence(SeqCst);
        flag.load(Relaxed) && flag.swap(false, AcqRel)
    }
    /// The same for Cook's sleep, with `fill` frames left
    pub fn cook_noted(&self, fill: u32) -> bool {
        fence(SeqCst);
        let below = self.cook_below.load(Relaxed);
        below > 0 && fill <= below && self.cook_below.swap(0, AcqRel) > 0
    }
    /// Control, after the claimed one has been made the wanted turn
    pub fn name(&self, new: u32) {
        self.next.store(new, Release);
    }
}

/// Room for one thing, of which only the newest counts. Never full, nobody waits.
pub struct Mail<T>(AtomicPtr<T>);
unsafe impl<T: Send> Send for Mail<T> {}
unsafe impl<T: Send> Sync for Mail<T> {}
impl<T> Mail<T> {
    pub const fn new() -> Self {
        Mail(AtomicPtr::new(null_mut()))
    }
    /// What nobody has taken yet comes back.
    pub fn post(&self, v: Box<T>) -> Option<Box<T>> {
        Self::own(self.0.swap(Box::into_raw(v), AcqRel))
    }
    pub fn take(&self) -> Option<Box<T>> {
        // the swap is dear, and nearly always there is nothing
        if self.0.load(Relaxed).is_null() {
            return None;
        }
        Self::own(self.0.swap(null_mut(), AcqRel))
    }
    fn own(p: *mut T) -> Option<Box<T>> {
        // only `post` puts a pointer here, and every swap hands it to exactly one owner
        (!p.is_null()).then(|| unsafe { Box::from_raw(p) })
    }
}
impl<T> Drop for Mail<T> {
    fn drop(&mut self) {
        self.take();
    }
}

/// Goes with the time of a volume, so that both arrive together: the silence before it could be missed if it was told alone.
const FROM_SILENCE: u32 = 1 << 31;
/// Volume, equalizer and guise. The counters are written last and read first: who sees a new count sees at least its values,
/// and who mixes them with newer ones will see the next count.
pub struct Tone {
    volume: AtomicU32,
    volume_ms: AtomicU32,
    volume_set: AtomicU32,
    eq: [AtomicU32; BANDS],
    eq_set: AtomicU32,
    guise: AtomicU32,
}
impl Tone {
    fn new() -> Self {
        Tone {
            volume: AtomicU32::new(1f32.to_bits()),
            volume_ms: AtomicU32::new(0),
            volume_set: AtomicU32::new(0),
            eq: Default::default(),
            eq_set: AtomicU32::new(0),
            guise: AtomicU32::new(0),
        }
    }
    pub fn set_volume(&self, v: f32, ms: u32, from_silence: bool) {
        self.volume.store(v.to_bits(), Relaxed);
        self.volume_ms.store(ms & !FROM_SILENCE | if from_silence { FROM_SILENCE } else { 0 }, Relaxed);
        self.volume_set.fetch_add(1, Release);
    }
    pub fn set_eq(&self, db: &[f32; BANDS]) {
        for (a, v) in self.eq.iter().zip(db) {
            a.store(v.to_bits(), Relaxed);
        }
        self.eq_set.fetch_add(1, Release);
    }
    pub fn set_guise(&self, kind: guise::Kind) {
        self.guise.store(kind as u32, Relaxed);
    }
    pub fn guise(&self) -> guise::Kind {
        guise::Kind::ALL[self.guise.load(Relaxed) as usize % guise::Kind::ALL.len()]
    }
    /// Volume, time to get there, and whether it begins with silence, if it was set after `seen`
    pub fn volume(&self, seen: &mut u32) -> Option<(f32, u32, bool)> {
        let n = self.volume_set.load(Acquire);
        (n != *seen).then(|| {
            *seen = n;
            let ms = self.volume_ms.load(Relaxed);
            (f32::from_bits(self.volume.load(Relaxed)), ms & !FROM_SILENCE, ms & FROM_SILENCE != 0)
        })
    }
    pub fn eq(&self, seen: &mut u32) -> Option<[f32; BANDS]> {
        let n = self.eq_set.load(Acquire);
        (n != *seen).then(|| {
            *seen = n;
            core::array::from_fn(|i| f32::from_bits(self.eq[i].load(Relaxed)))
        })
    }
}

/// What the ear hears, as Voice sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub turn: u32,
    pub ms: u32,
    /// The song is over and nothing was named to follow
    pub ended: bool,
    /// Wanted, but nothing there
    pub dry: bool,
}
/// Written by Voice, which never waits; a reader that was interrupted reads again.
#[derive(Default)]
pub struct Ear {
    count: AtomicU32,
    turn: AtomicU32,
    ms: AtomicU32,
    flags: AtomicU32,
}
impl Ear {
    pub fn write(&self, h: Heard) {
        let n = self.count.load(Relaxed);
        self.count.store(n.wrapping_add(1), Relaxed);
        fence(Release);
        self.turn.store(h.turn, Relaxed);
        self.ms.store(h.ms, Relaxed);
        self.flags.store(h.ended as u32 | (h.dry as u32) << 1, Relaxed);
        self.count.store(n.wrapping_add(2), Release);
    }
    pub fn read(&self) -> Heard {
        loop {
            let n = self.count.load(Acquire);
            let f = self.flags.load(Relaxed);
            let h =
                Heard { turn: self.turn.load(Relaxed), ms: self.ms.load(Relaxed), ended: f & 1 != 0, dry: f & 2 != 0 };
            fence(Acquire);
            if n & 1 == 0 && n == self.count.load(Relaxed) {
                return h;
            }
            core::hint::spin_loop();
        }
    }
}
/// The newest music, for meters. Longer than what is asked for, because the output holds some of it back.
pub struct Tap {
    sound: Box<[[AtomicU32; 2]]>,
    /// Frames written so far, and how far the writer is about to go
    done: AtomicU32,
    soon: AtomicU32,
    /// Frames the ear has heard; 0 counts as well
    heard: AtomicU32,
    quiet: AtomicBool,
}
impl Tap {
    const SIZE: usize = 4096;
    /// The most one can ask for
    pub const MOST: usize = 1024;
    fn new() -> Self {
        Tap {
            sound: (0..Self::SIZE).map(|_| Default::default()).collect(),
            done: AtomicU32::new(0),
            soon: AtomicU32::new(0),
            heard: AtomicU32::new(0),
            quiet: AtomicBool::new(true),
        }
    }
    pub fn write(&self, x: &[Frame]) {
        let n = self.done.load(Relaxed);
        self.soon.store(n.wrapping_add(x.len() as u32), Relaxed);
        fence(Release);
        for (i, f) in x.iter().enumerate() {
            let s = &self.sound[(n as usize).wrapping_add(i) % Self::SIZE];
            s[0].store(f[0].to_bits(), Relaxed);
            s[1].store(f[1].to_bits(), Relaxed);
        }
        self.done.store(n.wrapping_add(x.len() as u32), Release);
    }
    /// `late` frames of what was written are still on their way to the ear.
    pub fn heard(&self, late: u32, quiet: bool) {
        let late = late.min((Self::SIZE - 2 * Self::MOST) as u32);
        self.heard.store(self.done.load(Relaxed).wrapping_sub(late), Release);
        self.quiet.store(quiet, Relaxed);
    }
    pub fn read(&self, out: &mut [Frame]) -> usize {
        let n = out.len().min(Self::MOST);
        if self.quiet.load(Relaxed) {
            return 0;
        }
        let from = self.heard.load(Acquire).wrapping_sub(n as u32);
        for (i, f) in out[..n].iter_mut().enumerate() {
            let s = &self.sound[(from as usize).wrapping_add(i) % Self::SIZE];
            *f = [f32::from_bits(s[0].load(Relaxed)), f32::from_bits(s[1].load(Relaxed))];
        }
        fence(Acquire);
        // interrupted for so long that the writer came round: better nothing than a mixture
        if self.soon.load(Relaxed).wrapping_sub(from) as usize > Self::SIZE {
            return 0;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hurry_goes_before_the_screens_only_when_music_would_break_off() {
        let (sh, cap) = (Shared::new(), 1600);
        // somebody has just wanted another song: urgent, but nothing can break off
        assert_eq!((sh.hurry(0, cap), sh.hurry(799, cap), sh.hurry(800, cap)), (128, 1, 0));
        sh.sounds.store(true, Relaxed);
        assert_eq!((sh.hurry(100, cap), sh.hurry(0, cap)), (112, 255));
        // it stays there until there is twice as much
        assert_eq!((sh.hurry(99, cap), sh.hurry(199, cap)), (131, 129));
        assert_eq!((sh.hurry(200, cap), sh.hurry(100, cap)), (96, 112));
        sh.cook_idle.store(true, Relaxed);
        assert_eq!(sh.hurry(10, cap), 0, "nobody can do anything about it");
    }
}
