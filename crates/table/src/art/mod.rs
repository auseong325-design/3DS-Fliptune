// SPDX-License-Identifier: GPL-3.0-only
//! Names of the pictures of the drawer and its pages, written by `tools/pack.py` and `tools/sounds.py`. One file for each group; do
//! not edit those by hand.
pub mod booth;
pub mod booth_snd;
pub mod chart;
pub mod chart_snd;
pub mod diary;
pub mod diary_snd;
pub mod film;
pub mod film_snd;
pub mod flip;
pub mod flip_snd;
pub mod mix;
pub mod mix_snd;
pub mod note;
pub mod note_snd;
pub mod paint;
pub mod paint_snd;
pub mod pc;
pub mod pc_snd;
pub mod photos;
pub mod photos_snd;
pub mod pocket_ctr;
pub mod pocket_ftr;
pub mod pocket_jan;
pub mod pocket_n3ds;
pub mod pocket_red;
pub mod pocket_spr;
pub mod qr;
pub mod qr_snd;
pub mod reader;
pub mod reader_snd;
pub mod sticky;
pub mod sticky_snd;
pub mod table;
pub mod table_snd;
pub mod things;
pub mod things_snd;
pub mod top;
pub mod top_snd;
pub mod voice;
pub mod voice_snd;
pub mod words;
pub mod words_snd;

/// The groups of the view have the numbers below.
pub const FIRST: u16 = 64;
/// Groups by number, from `FIRST` on: `assets/<name>.ftg`
#[rustfmt::skip]
pub const GROUPS: &[&str] = &[
    "table", "things", "note", "sticky", "words", "paint", "diary", "flip", "mix", "chart",
    "voice", "top", "booth", "qr", "photos", "reader", "film", "pc",
    "pocket_ctr", "pocket_spr", "pocket_n3ds", "pocket_ftr", "pocket_red", "pocket_jan",
];
/// The stationery of `crate::kit`: loaded with every page
pub const TABLE: u16 = FIRST;
pub const THINGS: u16 = FIRST + 1;
pub const NOTE: u16 = FIRST + 2;
pub const STICKY: u16 = FIRST + 3;
pub const WORDS: u16 = FIRST + 4;
pub const PAINT: u16 = FIRST + 5;
pub const DIARY: u16 = FIRST + 6;
pub const FLIP: u16 = FIRST + 7;
pub const MIX: u16 = FIRST + 8;
pub const CHART: u16 = FIRST + 9;
pub const VOICE: u16 = FIRST + 10;
pub const TOP: u16 = FIRST + 11;
pub const BOOTH: u16 = FIRST + 12;
pub const QR: u16 = FIRST + 13;
pub const PHOTOS: u16 = FIRST + 14;
pub const READER: u16 = FIRST + 15;
pub const FILM: u16 = FIRST + 16;
pub const PC: u16 = FIRST + 17;
/// The six consoles in the order of `Status::model`, each a file of its own: only the one it runs on is loaded.
pub const POCKET: u16 = FIRST + 18;

/// The file a group of pictures or sounds lies in, also of the view
pub fn name(group: u16) -> Option<&'static str> {
    match group.checked_sub(FIRST) {
        Some(i) => GROUPS.get(i as usize).copied(),
        None => ft_view::art::GROUPS.get(group as usize).copied(),
    }
}
