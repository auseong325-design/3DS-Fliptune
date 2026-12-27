// SPDX-License-Identifier: GPL-3.0-only
//! The last line. When the program breaks it writes one into the trouble log, without asking for memory, and then lets Luma3DS
//! make its own report as if this were not here. If a thread hangs, another one writes down where.
use crate::card::{ok, Card};
use crate::look::{count, LOOK};
use crate::sys::{self, c::*, Who};
use crate::{crew, os};
use core::ffi::c_int;
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::*};
use ft_base::Files;

pub const LOG: &str = "/3ds/Fliptune/trouble.log";
/// What the picture chip had been given when it stopped, for `tools/chip` on the PC
const CHIP: &str = "/3ds/Fliptune/chip.bin";

/// Room for one line. What does not fit is left out.
struct Line {
    text: [u8; 512],
    n: usize,
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes().filter(|b| *b >= b' ') {
            if self.n < self.text.len() {
                self.text[self.n] = b;
                self.n += 1;
            }
        }
        Ok(())
    }
}
/// Of a program that ends. What it does after the first of them is not worth a line.
fn last(what: fmt::Arguments) {
    static DONE: AtomicBool = AtomicBool::new(false);
    if !DONE.swap(true, AcqRel) {
        write(what)
    }
}
fn write(what: fmt::Arguments) {
    count(&LOOK.trouble);
    let mut l = Line { text: [0; 512], n: 0 };
    let _ = os::stamp(&mut l);
    let _ = l.write_fmt(what);
    l.n = l.n.min(l.text.len() - 1);
    l.text[l.n] = b'\n';
    l.n += 1;
    let (mut path, mut file, mut size) = (wide(LOG), 0, 0);
    let how = CARD_READ | CARD_WRITE | CARD_CREATE;
    // Everything here lies on this stack.
    unsafe {
        let mut rc = card_open(path.as_ptr(), LOG.len() as u32, how, &mut file);
        if ok(rc).is_err() {
            // the first start of all: the worker has not made the folders yet
            for n in (1..LOG.len()).filter(|&n| LOG.as_bytes()[n] == b'/') {
                path[n] = 0;
                card_make_dir(path.as_ptr(), n as u32);
                path[n] = b'/'.into();
            }
            rc = card_open(path.as_ptr(), LOG.len() as u32, how, &mut file);
        }
        if ok(rc).is_ok() {
            if ok(card_size(file, &mut size)).is_ok() {
                card_write(file, size, l.text.as_ptr(), l.n as u32, true);
            }
            card_close(file);
        }
    }
}

fn wide(path: &str) -> [u16; 32] {
    let mut p = [0; 32];
    p.iter_mut().zip(path.bytes()).for_each(|(to, c)| *to = c.into());
    p
}
const _: () = assert!(LOG.len() < 32 && CHIP.len() < 32);

/// The picture chip has stopped at these orders. Written at once, because the owner is about to switch the console off. Of the
/// orders the first time counts: what follows may be only its echo.
pub fn chip(orders: &[u32]) {
    write(format_args!("the picture chip has stopped: {} words", orders.len()));
    static DONE: AtomicBool = AtomicBool::new(false);
    if orders.is_empty() || DONE.swap(true, AcqRel) {
        return;
    }
    let mut file = 0;
    // SAFETY: the parts lie inside of `orders`
    unsafe {
        let rc = card_open(wide(CHIP).as_ptr(), CHIP.len() as u32, CARD_WRITE | CARD_CREATE, &mut file);
        if ok(rc).is_err() {
            return;
        }
        if ok(card_set_size(file, 0)).is_ok() {
            let (mut at, last) = (0, (orders.len() - 1) / PART);
            for (i, p) in orders.chunks(PART).enumerate() {
                let rc = card_write(file, at, p.as_ptr().cast(), 4 * p.len() as u32, i == last);
                if ok(rc).is_err() {
                    break;
                }
                at += 4 * p.len() as u64;
            }
        }
        card_close(file);
    }
}
/// Words for one write: 16 KB
const PART: usize = 0x1000;
/// One bit for each part of the chip that is still at work
pub fn busy(parts: u32) {
    write(format_args!("the picture chip is busy with {parts:08x}"))
}

/// How often the picture chip has stopped for good under this very program, and what is left out of the pictures since then (`Gfx::open`).
/// It lies on the card: a stopped chip means that the console is switched off, and the next start has to know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stops {
    pub plain: u8,
    pub times: u8,
}
impl Stops {
    const FILE: &str = "/3ds/Fliptune/plain.txt";
    pub fn read() -> Stops {
        Card.read(Self::FILE, 64).map(|text| Self::parse(&text, os::Build)).unwrap_or_default()
    }
    pub fn write(self) {
        if !self.save(&Card, os::Build) {
            write(format_args!("cannot write down how to draw the next time"))
        }
    }
    fn save(self, card: &dyn Files, build: impl fmt::Display) -> bool {
        let mut l = Line { text: [0; 512], n: 0 };
        let _ = self.say(&mut l, build);
        let expected = &l.text[..l.n];
        card.write(Self::FILE, expected).is_ok() && card.read(Self::FILE, 64).as_deref() == Ok(expected)
    }
    fn say(self, to: &mut Line, build: impl fmt::Display) -> fmt::Result {
        write!(to, "{build} {} {}", self.plain.min(9), self.times.min(9))
    }
    /// Of another program: it may have been its fault, and this one begins anew.
    fn parse(text: &[u8], build: impl fmt::Display) -> Stops {
        let mut ours = Line { text: [0; 512], n: 0 };
        let _ = Stops::default().say(&mut ours, build);
        match text {
            [name @ .., b' ', plain @ b'0'..=b'2', b' ', times @ b'0'..=b'9']
                if *name == ours.text[..ours.n - 4] && (*plain == b'0' || *times != b'0') =>
            {
                Stops { plain: plain - b'0', times: times - b'0' }
            }
            _ => Stops::default(),
        }
    }
}

/// Why the player could not begin. Nobody would write down what is only in the log of the memory.
pub fn no_start(why: &str) {
    write(format_args!("cannot start: {why}"))
}

/// What the main thread is at. In the hands of the system it may stay as long as HOME is open or the console sleeps.
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum At {
    System,
    Rules,
    Console,
    Pictures,
    Screen,
    /// The system has just told that HOME or sleep take the console, or give it back.
    Told,
}
static AT: AtomicU8 = AtomicU8::new(0);
pub fn at(what: At) {
    AT.store(what as u8, Relaxed);
    if what == At::System {
        rests(Who::Main)
    } else if PULSE[Who::Main as usize].load(Relaxed) % 2 == 0 {
        begins(Who::Main)
    }
}

/// For every thread, in the order of `Who`: odd while it is at a piece of work, another number for each one, even while it may
/// rest as long as it likes.
static PULSE: [AtomicU32; THREADS] = [const { AtomicU32::new(0) }; THREADS];
const THREADS: usize = 5;
/// Called by the thread itself
pub fn begins(who: Who) {
    sys::here(who);
    let p = &PULSE[who as usize];
    p.store((p.load(Relaxed) | 1).wrapping_add(2), Release)
}
pub fn rests(who: Who) {
    let p = &PULSE[who as usize];
    p.store(p.load(Relaxed) & !1, Release)
}
pub fn pulse(who: Who) -> u32 {
    PULSE[who as usize].load(Acquire)
}

/// Looks now and then whether everybody still comes round. If the chip of the pictures, the DSP or a service of the console does
/// not answer, the rest goes on and nobody else could tell what has happened. Two threads have one, so that each can speak for
/// the other.
#[derive(Default)]
pub struct Watch {
    /// The last pulse, and how many looks have found the same
    seen: [(u32, u8); THREADS],
    next: u64,
}
impl Watch {
    pub const EVERY_MS: u32 = 3_000;
    /// Looks with the same pulse until it is written down. The card has been seen to hold a thread for 4.8 s, and the worker
    /// has long pieces of work and only what the others leave.
    const LOOKS: [u8; THREADS] = [3, 4, 4, 3, 10];
    pub fn look(&mut self) {
        /// What was written down already, by whichever of the two
        static SAID: [AtomicU32; THREADS] = [const { AtomicU32::new(0) }; THREADS];
        let now = sys::tick();
        if now < self.next {
            return;
        }
        self.next = now + u64::from(Self::EVERY_MS) * (sys::TICKS / 1000);
        for who in [Who::Voice, Who::Feeder, Who::Cook, Who::Main, Who::Worker] {
            let p = pulse(who);
            if self.stands(who as usize, p) && SAID[who as usize].swap(p, AcqRel) != p {
                // Before all others, and nobody on its core could do anything: neither buttons nor HOME.
                if who == Who::Voice {
                    crew::behind(who)
                }
                stands_still(who)
            }
        }
    }
    /// Counted in looks and not in time: Rosalina's menu holds all threads up, and the clock goes on.
    fn stands(&mut self, i: usize, pulse: u32) -> bool {
        let (seen, looks) = &mut self.seen[i];
        if *seen != pulse || pulse % 2 == 0 {
            (*seen, *looks) = (pulse, 0);
            return false;
        }
        *looks = looks.saturating_add(1);
        *looks == Self::LOOKS[i]
    }
}
/// The thread of the sound goes before all others of its core. If it never waits again, nobody there can do anything: neither
/// buttons nor HOME, and on the old consoles the worker is there as well. libctru's thread that hears of every picture goes
/// before that one, so it looks too, counted in pictures: there are none while HOME or Rosalina's menu have the console.
pub extern "C" fn beat() {
    static SEEN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    let (p, [seen, beats]) = (pulse(Who::Voice), &SEEN);
    if seen.swap(p, Relaxed) != p || p % 2 == 0 {
        beats.store(0, Relaxed);
    } else if beats.fetch_add(1, Relaxed) == 60 * 9 {
        crew::behind(Who::Voice)
    }
}
/// The places can be looked up in the .elf: `arm-none-eabi-addr2line -fipe`.
fn stands_still(who: Who) {
    let name = match who {
        Who::Main => {
            ["system", "rules", "console", "pictures", "screen", "told"].get(AT.load(Relaxed) as usize).unwrap_or(&"?")
        }
        _ => "",
    };
    let thread = ["sound", "reader", "decoder", "main", "worker", ""][who as usize];
    let mut at = [0; 32];
    let n = sys::whereabouts(who, &mut at);
    write(format_args!("a thread stands still: {thread} {name}, order and places {:08x?}", &at[..n]));
}

pub fn did_not_end(sound: bool, decoder: bool) {
    write(format_args!(
        "did not come home at the end:{}{}",
        if sound { "" } else { " sound" },
        if decoder { "" } else { " decoder" }
    ))
}

/// From now on, for every thread.
pub fn watch() {
    unsafe { sys_on_crash(tell) }
}
extern "C" fn tell(regs: *const u32, kind: c_int, status: u32, address: u32) {
    // r0 to r12, sp, lr, pc, cpsr, copied by the console onto the stack of the handler
    let r = unsafe { core::slice::from_raw_parts(regs, 17) };
    let kind = ["instruction", "data", "undefined", "floating point"].get(kind as usize).unwrap_or(&"unknown");
    last(format_args!(
        "crash: {kind} pc {:08x} lr {:08x} sp {:08x} at {address:08x} status {status:x} r0-3 {:08x} {:08x} {:08x} {:08x}",
        r[15], r[14], r[13], r[0], r[1], r[2], r[3]
    ));
}
#[cfg(target_os = "horizon")]
#[panic_handler]
fn panic(i: &core::panic::PanicInfo) -> ! {
    // a message that was put together may quote the name of a song, and those stay out of the log
    let why = i.message().as_str().unwrap_or("");
    match i.location() {
        Some(at) => last(format_args!("stopped: {}:{} {why}", at.file(), at.line())),
        None => last(format_args!("stopped: {why}")),
    }
    unsafe { sys_break() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_to_draw_is_kept_for_the_same_program() {
        let s = Stops { plain: 2, times: 3 };
        let mut l = Line { text: [0; 512], n: 0 };
        s.say(&mut l, "0.3.0-1a2b3c4d").unwrap();
        let text = &l.text[..l.n];
        assert_eq!(text, b"0.3.0-1a2b3c4d 2 3");
        assert_eq!(Stops::parse(text, "0.3.0-1a2b3c4d"), s);
        assert_eq!(Stops::parse(text, "0.3.0-1a2b3c4e"), Stops::default(), "a newer one draws everything");
        for n in 0..text.len() {
            assert_eq!(Stops::parse(&text[..n], "0.3.0-1a2b3c4d"), Stops::default(), "cut off at {n}");
        }
        assert_eq!(Stops::parse(b"\0\0\0\0\0\0", ""), Stops::default());
        for bad in [b"build 3 1", b"build 9 9", b"build 1 0", b"build 2 0"] {
            assert_eq!(Stops::parse(bad, "build"), Stops::default());
        }
    }
    #[test]
    fn a_stopped_chip_needs_a_readable_record() {
        let card = ft_base::Mem::new();
        card.make_dir("/3ds").unwrap();
        card.make_dir("/3ds/Fliptune").unwrap();
        let s = Stops { plain: 1, times: 1 };
        assert!(s.save(&card, "build"));
        let fail = |call: &str, _: &str| call == "write";
        assert!(!Stops::default().save(&ft_base::Moody { card: &card, fails: fail }, "build"));
        assert_eq!(Stops::parse(&card.read(Stops::FILE, 64).unwrap(), "build"), s);
        let fail = |call: &str, _: &str| call == "open";
        assert!(!s.save(&ft_base::Moody { card: &card, fails: fail }, "build"));
        let cut = ft_base::Mortal::new(&card, 4);
        assert!(!s.save(&cut, "build"));
        assert_eq!(Stops::parse(&card.read(Stops::FILE, 64).unwrap(), "build"), Stops::default());
    }
    #[test]
    fn only_a_thread_that_hangs_is_reported() {
        let mut w = Watch::default();
        let main = Who::Main as usize;
        assert!((0..100).all(|i| !w.stands(main, 2 * i + 1)), "it comes round");
        assert!((0..100).all(|_| !w.stands(main, 200)), "HOME is open, or the console sleeps");
        assert_eq!([201; 6].map(|p| w.stands(main, p)), [false, false, false, true, false, false], "told once");
        assert!((0..10).all(|_| !w.stands(Who::Worker as usize, 7)), "the worker may take longer");
    }
}
