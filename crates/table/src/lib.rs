// SPDX-License-Identifier: GPL-3.0-only
//! The drawer and what lies in it besides the toys: stationery, pictures, books, films, the link to the PC. The user guide explains
//! what each page is, the README of this crate how one is made.
//!
//! Every page is a `ft_view::toy::Toy` with a number. The shell hands `page` to the view and knows nothing else about them.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
/// The example of the README compiles.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
use alloc::boxed::Box;
use ft_view::toy::Toy;

pub mod art;
pub mod bin;
pub mod booth;
pub mod browse;
pub mod chart;
pub mod diary;
pub mod drawer;
pub mod film;
pub mod flip;
#[cfg(test)]
mod hands;
pub mod heap;
pub mod kit;
pub mod lying;
pub mod made;
pub mod memo;
pub mod mix;
pub mod paint;
pub mod pc;
pub mod photos;
pub mod qr;
pub mod reader;
pub mod search;
pub mod spread;
pub mod sticky;
pub mod stub;
pub mod texts;
pub mod top;
pub mod voice;
pub mod wireless;
pub mod words;
pub mod work;
pub mod writer;

/// Numbers of the pages. Toys have 0 to 31.
pub mod page {
    pub const NOTE: u8 = 32;
    pub const STICKY: u8 = 33;
    pub const WORDS: u8 = 34;
    pub const PAINT: u8 = 35;
    pub const DIARY: u8 = 36;
    pub const FLIP: u8 = 37;
    pub const MIX: u8 = 38;
    pub const CHART: u8 = 39;
    pub const VOICE: u8 = 40;
    pub const CALENDAR: u8 = 41;
    pub const TODO: u8 = 42;
    pub const TIMER: u8 = 43;
    pub const STOPWATCH: u8 = 44;
    pub const CALCULATOR: u8 = 45;
    pub const CLOCK: u8 = 46;
    pub const BOOTH: u8 = 47;
    pub const QR: u8 = 48;
    pub const PHOTOS: u8 = 49;
    pub const BOOK: u8 = 50;
    pub const FILM: u8 = 51;
    pub const PC: u8 = 52;
    /// What was made, by months; looking for it; what was thrown away
    pub const HEAP: u8 = 53;
    pub const SEARCH: u8 = 54;
    pub const BIN: u8 = 55;
    /// Not a page: under this number the drawer remembers where everything lies.
    pub const DRAWER: u8 = 255;
}
/// The pages that are finished. The others stay out of the drawer: whoever finishes one adds its number.
pub static MADE: &[u8] = &[
    page::NOTE,
    page::STICKY,
    page::WORDS,
    page::HEAP,
    page::SEARCH,
    page::BIN,
    page::MIX,
    page::CHART,
    page::VOICE,
    page::PHOTOS,
    page::BOOK,
    page::CALENDAR,
    page::BOOTH,
    page::QR,
    page::FILM,
    page::PAINT,
    page::FLIP,
    page::PC,
    page::DIARY,
];
/// Toys that somebody still works on. The drawer of the app leaves them out, the examples show them. A number goes when the toy
/// has been made and handled by a second pair of hands.
pub static GROWING: &[u8] = &[];
/// Strength of the depth (0 to 1) from which on pictures for two eyes are shown as such
pub const DEPTH: f32 = 0.2;
/// Makes a page. `None`: there is none with this number.
pub fn page(number: u8) -> Option<Box<dyn Toy>> {
    Some(match number {
        page::NOTE => memo::new(),
        page::STICKY => sticky::new(),
        page::WORDS => words::new(),
        page::PAINT => paint::new(),
        page::DIARY => diary::new(),
        page::FLIP => flip::new(),
        page::MIX => mix::new(),
        page::CHART => chart::new(),
        page::VOICE => voice::new(),
        page::BOOTH => booth::new(),
        page::QR => qr::new(),
        page::PHOTOS => photos::new(),
        page::BOOK => reader::new(),
        page::FILM => film::new(),
        #[cfg(all(feature = "wireless", target_os = "horizon"))]
        page::PC if wireless::native::homebrew() => wireless::check::new(),
        page::PC => pc::new(),
        page::HEAP => heap::new(),
        page::SEARCH => search::new(),
        page::BIN => bin::new(),
        page::CALENDAR..=page::CLOCK => top::new(number),
        _ => return None,
    })
}
/// `group` and `also` of a page or a toy, known without building one
pub fn groups(number: u8) -> Option<(u16, &'static [u16])> {
    use art::*;
    let of = match number {
        0..32 => return ft_view::toy::groups(number),
        page::PAINT => PAINT,
        page::DIARY => return Some((DIARY, crate::diary::ALSO)),
        page::STICKY => return Some((STICKY, crate::sticky::ALSO)),
        page::MIX => MIX,
        page::VOICE => VOICE,
        page::CHART => return Some((CHART, crate::chart::ALSO)),
        page::PHOTOS => PHOTOS,
        page::BOOK => return Some((READER, crate::reader::ALSO)),
        page::FILM => FILM,
        page::BOOTH => return Some((BOOTH, crate::booth::ALSO)),
        page::QR => QR,
        page::HEAP..=page::BIN => THINGS,
        page::CALENDAR..=page::CLOCK => TOP,
        page::FLIP => return Some((FLIP, crate::flip::ALSO)),
        page::PC => return Some((PC, crate::pc::ALSO)),
        page::NOTE | page::WORDS => NOTE,
        _ => return None,
    };
    Some((of, kit::ALSO))
}

#[cfg(test)]
mod tests {
    use ft_view::toy::toy;
    /// Whoever gives a page or a toy other groups changes `groups` as well.
    #[test]
    fn groups_are_known_without_the_thing() {
        for n in 0..=255 {
            let made = if n < 32 { toy(n) } else { crate::page(n) };
            let Some(t) = made else { continue };
            assert_eq!(crate::groups(n), Some((t.group(), t.also())), "{n}");
        }
    }
    #[test]
    fn numbers() {
        assert!((0..=255).all(|n| crate::page(n).is_some() == (32..=55).contains(&n)));
        assert_eq!(crate::page::PHOTOS, ft_view::toy::PICTURES);
        assert!(crate::MADE.iter().all(|&n| crate::page(n).is_some()));
        assert!(ft_view::art::GROUPS.len() <= crate::art::FIRST as usize);
        assert_eq!(crate::art::name(crate::art::PC), Some("pc"));
        assert_eq!((crate::art::name(0), crate::art::name(250)), (Some("ui"), None));
    }
}
