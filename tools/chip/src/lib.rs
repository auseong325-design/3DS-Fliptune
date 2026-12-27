// SPDX-License-Identifier: GPL-3.0-only
//! Everything that ends up in the picture chip, looked at before a console does. The app's own `gfx.rs` and `gfx.c`, citro3d and
//! libctru run here on a PC, with the addresses of a console; `list.rs` reads every order they give and holds it against the rules
//! of the chip. An emulator lets most of them pass, a console stops for good.
//!
//! And because nobody knows all rules: `probe` does the same with the scene of the diagnosis app, which was drawn from beginning
//! to end on an old and on a New 3DS XL. Whatever our lists say and that one never said is a difference that somebody has to have
//! seen on a console; `proven.rs` names them all, each with its witness, and a new one is a fault until it stands there.
//!
//! ```text
//! cargo test -p ft-chip      made-up lists with everything in them, and the scene of the diagnosis app
//! bash tools/chip/tour.sh    the whole player: every page in every theme, every toy, owners in a hurry
//! ft-chip chip.bin           what a console has left on its card when its chip stopped (app/src/crash.rs)
//! ```
extern crate alloc;

mod eye;
mod film;
#[path = "../../../app/src/gfx.rs"]
#[allow(dead_code)]
mod gfx;
mod list;
mod proven;
mod words;

pub use gfx::{Done, BARE, FLAT};
pub use list::Report;

use ft_draw::{Group, List, Upload};
use ft_view::Fresh;
use list::Chip;
use std::sync::{Mutex, MutexGuard, OnceLock};

static CHIP: Mutex<Option<Chip>> = Mutex::new(None);
/// The C side has only one of everything.
static ONE: Mutex<()> = Mutex::new(());

fn chip(work: impl FnOnce(&mut Chip)) {
    let mut c = CHIP.lock().unwrap_or_else(|e| e.into_inner());
    work(c.get_or_insert_with(|| Chip::new(None)))
}
#[no_mangle]
unsafe extern "C" fn chip_order(words: *const u32) {
    chip(|c| c.order(&*words.cast::<[u32; 8]>()))
}
#[no_mangle]
extern "C" fn chip_shown(screen: u32, left: u32, right: u32, stride: u32, mode: u32) {
    chip(|c| c.shown(screen, [left, right], stride, mode))
}
#[no_mangle]
unsafe extern "C" fn chip_wrong(what: *const std::ffi::c_char) {
    chip(|c| c.fault(std::ffi::CStr::from_ptr(what).to_string_lossy()))
}
extern "C" {
    fn chip_probe(views: i32, copies: i32, layers: i32, wide: i32);
    fn chip_pictures(all: *mut [*const u8; 4]);
    fn chip_cleaned(picture: *const u8, size: u32) -> bool;
}

/// The two screens of a console and its picture chip
pub struct Console {
    // closed before somebody else may open his
    gfx: gfx::Gfx,
    _one: MutexGuard<'static, ()>,
}
impl Console {
    /// Waits until nobody else has one.
    pub fn open() -> Console {
        Console::plain(0)
    }
    /// As it is opened after its chip has stopped: `FLAT` or `BARE`
    pub fn plain(how: u8) -> Console {
        let proven = probe();
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        chip(|c| *c = Chip::new(Some(proven)));
        Console { gfx: gfx::Gfx::open(how).expect("the screens open"), _one: one }
    }
    pub fn groups(&mut self, new: Vec<(u16, Group)>, gone: Vec<u16>) {
        self.gfx.groups(new, gone)
    }
    pub fn uploads(&mut self, new: Vec<Upload>) {
        self.gfx.uploads(new)
    }
    /// Pictures of the two cameras and of a film come in, or go
    pub fn eyes(&mut self, on: bool) {
        eye::set(on);
        film::set(on)
    }
    pub fn redraw(&mut self) {
        self.gfx.redraw()
    }
    /// `place` stands beside what is wrong.
    pub fn frame(&mut self, place: &str, top: &List, low: &List, fresh: Fresh, depth: f32) -> Done {
        chip(|c| c.begin(place));
        let done = self.gfx.frame(top, low, fresh, depth);
        chip(Chip::finished);
        done
    }
    /// After a frame that did not come about: has the chip not come back, and if so, is it over with it?
    pub fn lost(&mut self) -> Option<bool> {
        self.gfx.lost().map(|l| l.over)
    }
    pub fn by_hand(&mut self, top: &List, low: &List) {
        self.gfx.by_hand(top, low)
    }
    /// All that the screens can show without the chip: upper, lower, and the other one of each. Blue, green, red; the first column
    /// first, from below. Only what has left the cache of the processor.
    pub fn pictures(&self) -> [Option<&[u8]>; 4] {
        let mut all = [core::ptr::null(); 4];
        // SAFETY: libctru's own two pictures for each screen, 240 points high. They live as long as the screens are open.
        unsafe {
            chip_pictures(&mut all);
            let size = |i| 3 * 240 * if i % 2 == 0 { 400 } else { 320 };
            core::array::from_fn(|i| {
                chip_cleaned(all[i], size(i) as u32).then(|| core::slice::from_raw_parts(all[i], size(i)))
            })
        }
    }
    /// What was found so far
    pub fn report(&self) -> Report {
        report()
    }
    /// The last list of orders
    pub fn words(&self) -> Vec<u32> {
        let mut w = vec![];
        chip(|c| w.clone_from(&c.words));
        w
    }
    /// What is wrong and was not told yet, once each
    pub fn news(&mut self) -> Vec<String> {
        let mut n = vec![];
        chip(|c| n = c.news());
        n
    }
}
/// What a console was given when its chip stopped: each thing it draws with what was said before it, and what is wrong
pub fn read(words: &[u32]) -> (Vec<String>, Report) {
    let proven = probe();
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Chip::new(Some(proven));
    c.begin("card");
    (c.read_away(words), c.report())
}
fn report() -> Report {
    let mut r = Report::default();
    chip(|c| r = c.report());
    r
}
/// The lists of the diagnosis app
pub fn probe() -> &'static Report {
    static LISTS: OnceLock<Report> = OnceLock::new();
    LISTS.get_or_init(|| {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        chip(|c| *c = Chip::new(None));
        for (views, copies, layers, wide) in [(1, 1, 0, 0), (2, 1, 0, 0), (2, 4, 2, 0), (1, 1, 1, 1)] {
            chip(|c| c.begin(&format!("{views} {copies} {layers} {wide}")));
            // SAFETY: the C side is ours alone while `_one` is held
            unsafe { chip_probe(views, copies, layers, wide) }
        }
        report()
    })
}
