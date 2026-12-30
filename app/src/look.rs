// SPDX-License-Identifier: GPL-3.0-only
//! A small window for tests: `tools/emu` finds the symbol `ft_look` in the .elf and reads these numbers from outside while the
//! app runs. The order is agreed with `tools/emu/observe.py`.
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use ft_view::model::{Now, Playing};
#[cfg(debug_assertions)]
use ft_view::{
    model::{Eye, Shoot},
    Intent,
};

#[repr(C)]
pub struct Look {
    pub frames: AtomicU32,
    pub page: AtomicU32,
    pub song: AtomicU32,
    pub position_ms: AtomicU32,
    pub gaps: AtomicU32,
    pub free_bytes: AtomicU32,
    /// Lines written into the trouble log, without those that only say how much memory is left (`Here::note`)
    pub trouble: AtomicU32,
    pub playing: AtomicU32,
    /// Rounds of the main loop, also those without a picture
    pub heartbeat: AtomicU32,
    /// UTF-8, ends with a 0
    pub title: [AtomicU8; 128],
    /// Pictures of the cameras, photographs that came out well, and the loudest sample that the microphone has heard
    pub seen: AtomicU32,
    pub shots: AtomicU32,
    pub heard: AtomicU32,
}
#[export_name = "ft_look"]
pub static LOOK: Look = Look {
    frames: AtomicU32::new(0),
    page: AtomicU32::new(0),
    song: AtomicU32::new(0),
    position_ms: AtomicU32::new(0),
    gaps: AtomicU32::new(0),
    free_bytes: AtomicU32::new(0),
    trouble: AtomicU32::new(0),
    playing: AtomicU32::new(0),
    heartbeat: AtomicU32::new(0),
    title: [const { AtomicU8::new(0) }; 128],
    seen: AtomicU32::new(0),
    shots: AtomicU32::new(0),
    heard: AtomicU32::new(0),
};
/// Checked builds only. HOME and sleep after the suspend hook, and full photographs begun.
#[cfg(debug_assertions)]
#[export_name = "ft_away"]
pub static AWAY: AtomicU32 = AtomicU32::new(0);
#[cfg(debug_assertions)]
#[export_name = "ft_exposures"]
pub static EXPOSURES: AtomicU32 = AtomicU32::new(0);
/// `tools/emu` writes here what a page might want: 1 to 4 an `Eye`, 5 and 6 a `Shoot`, 7 and 8 the microphone off and on; and what
/// may go wrong: 9 the picture chip does not come back from one frame, 10 from none until 19, 11, 12, 16 and 17 a step of the
/// decoder, the reader, the sound or the worker never ends, 13 the screens tell no more when they begin a picture, 18 the card
/// answers nobody any more, 100 and more the thread of the sound comes that much later, 500 and more every picture takes that many milliseconds more, 600
/// and more every step of the decoder. 14 is the HOME menu for two seconds, 15 a sleep of two. 20 the card is full, 21 it is pulled out,
/// 22 it is there again with room on it, 23 the cameras are refused, 24 they are not any more.
#[cfg(debug_assertions)]
#[export_name = "ft_wish"]
static WISH: AtomicU32 = AtomicU32::new(0);
#[cfg(debug_assertions)]
pub fn wish() -> Option<Intent> {
    Some(match WISH.swap(0, Relaxed) {
        n @ 1..=4 => Intent::Eye([Eye::Off, Eye::Outer, Eye::Both, Eye::Inner][n as usize - 1]),
        5 => Intent::Shoot(Shoot::Grey),
        6 => Intent::Shoot(Shoot::Picture),
        n @ 7..=8 => Intent::Ear(n == 8),
        n @ 9..=10 => {
            crate::gfx::pretend(n as i32 - 8);
            return None;
        }
        19 => {
            crate::gfx::pretend(0);
            return None;
        }
        n @ (11..=12 | 16..=17) => {
            use crate::sys::Who::*;
            crate::crew::hang(match n {
                11 => Cook,
                12 => Feeder,
                16 => Voice,
                _ => Worker,
            });
            return None;
        }
        18 => {
            crate::card::stop();
            return None;
        }
        13 => {
            crate::sys::stop_beat();
            return None;
        }
        n @ 20..=22 => {
            crate::card::AILS.store((n - 19) % 3, Relaxed);
            return None;
        }
        n @ 23..=24 => {
            crate::eye::REFUSES.store(n == 23, Relaxed);
            return None;
        }
        n @ 25..=26 => Intent::Set(ft_view::model::Setting::HeadsetRemote, (n - 25) as i32),
        n @ 27..=28 => Intent::Set(ft_view::model::Setting::PauseOnUnplug, (n - 27) as i32),
        n @ 100..=400 => {
            crate::out::hold(n - 100);
            return None;
        }
        n @ 500..=699 => {
            crate::crew::SLOWER[n as usize / 100 - 5].store(n % 100, Relaxed);
            return None;
        }
        n @ 14..=15 => {
            crate::sys::go_away(n as i32 - 13);
            return None;
        }
        _ => return None,
    })
}
/// One more
pub fn count(n: &AtomicU32) {
    n.fetch_add(1, Relaxed);
}
/// What the player shows
pub fn show((page, now): (u32, Now)) {
    LOOK.page.store(page, Relaxed);
    LOOK.song.store(now.id, Relaxed);
    LOOK.position_ms.store(now.ms, Relaxed);
    LOOK.playing.store((now.state == Playing::Yes) as u32, Relaxed);
    let text = now.title.bytes().take(LOOK.title.len() - 1).chain([0]);
    LOOK.title.iter().zip(text).for_each(|(to, c)| to.store(c, Relaxed));
}
