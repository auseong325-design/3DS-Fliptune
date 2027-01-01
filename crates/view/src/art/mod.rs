// SPDX-License-Identifier: MIT
//! Names of pictures, written by `tools/pack.py`. One file for each group; do not edit those by hand.

pub mod amp;
pub mod amp_snd;
pub mod arcade;
pub mod arcade_snd;
pub mod berry;
pub mod berry_snd;
pub mod book;
pub mod book_snd;
pub mod camera;
pub mod camera_snd;
pub mod capsule;
pub mod capsule_snd;
pub mod cassette;
pub mod cassette_snd;
pub mod cd;
pub mod cd_snd;
pub mod clear;
pub mod clear_snd;
pub mod crates;
pub mod crystal;
pub mod crystal_snd;
pub mod demo;
pub mod encore;
pub mod encore_snd;
pub mod face;
pub mod face_snd;
pub mod floppy;
pub mod floppy_snd;
pub mod folder;
pub mod folder_snd;
pub mod globe;
pub mod globe_snd;
pub mod ion;
pub mod ion_snd;
pub mod jukebox;
pub mod jukebox_snd;
pub mod kaleido;
pub mod kaleido_snd;
pub mod keys;
pub mod keys_snd;
pub mod lagoon;
pub mod lagoon_snd;
pub mod luna;
pub mod luna_snd;
pub mod lying;
pub mod lying_snd;
pub mod matrix;
pub mod matrix_snd;
pub mod matte;
pub mod matte_snd;
pub mod metro;
pub mod metro_snd;
pub mod musicbox;
pub mod musicbox_snd;
pub mod orbit;
pub mod orbit_snd;
pub mod phone;
pub mod phone_snd;
pub mod pinwheel;
pub mod pinwheel_snd;
pub mod pop;
pub mod pop_snd;
pub mod prism;
pub mod prism_snd;
pub mod pulse;
pub mod pulse_snd;
pub mod records;
pub mod rings;
pub mod rings_snd;
pub mod savers;
pub mod savers_snd;
pub mod shop;
pub mod shop_snd;
pub mod silver;
pub mod silver_snd;
pub mod soda;
pub mod soda_snd;
pub mod spring;
pub mod spring_snd;
pub mod stride;
pub mod stride_snd;
pub mod studio;
pub mod studio_snd;
pub mod tape;
pub mod tape_snd;
pub mod thumbs;
pub mod tilt;
pub mod tilt_snd;
pub mod tube;
pub mod tube_snd;
pub mod ui;
pub mod ui_snd;
pub mod viewer;
pub mod viewer_snd;
pub mod wheel;
pub mod wheel_snd;
pub mod wheelblack;
pub mod wheelblack_snd;
pub mod year2027;
pub mod year2027_snd;
pub mod year2027n;
pub mod year2027n_snd;
pub mod aero;
pub mod aero_snd;
pub mod leopard;
pub mod leopard_snd;
pub mod seven;
pub mod seven_snd;
pub mod snowleo;
pub mod snowleo_snd;
pub mod canyon;
pub mod canyon_snd;
pub mod koi;
pub mod koi_snd;
pub mod catcher;
pub mod catcher_snd;

/// Groups by number: `assets/<name>.ftg`
#[rustfmt::skip]
pub const GROUPS: &[&str] = &[
    "ui", "shop", "lagoon", "book", "cassette", "face", "demo", "crates",
    // seen when nobody touches anything; small pictures of the themes
    "savers", "thumbs",
    // themes of `crate::themes`, in the order of its list
    "wheel", "jukebox", "silver", "amp", "tape", "matrix", "metro",
    "studio", "luna", "arcade", "folder", "orbit", "berry", "soda",
    "crystal", "matte", "pulse", "stride", "ion", "pop", "prism",
    // things in the drawer
    "globe", "phone", "lying", "keys", "capsule", "camera", "musicbox", "pinwheel", "floppy", "cd", "rings", "spring", "viewer", "kaleido", "tilt",
    // themes that the DSi edition does not have
    "tube", "clear", "encore", "wheelblack",
    "year2027", "year2027n",
    // Companion textures for themes already at the per-pack upload limit. See records::bundle.
    "rack_shop", "rack_book", "rack_lagoon", "rack_year2027", "rack_year2027n",
    "aero", "leopard", "seven", "snowleo",
    "canyon", "koi", "catcher",
];
pub const UI: u16 = 0;
pub const SHOP: u16 = 1;
pub const LAGOON: u16 = 2;
pub const BOOK: u16 = 3;
pub const CASSETTE: u16 = 4;
pub const FACE: u16 = 5;
/// Made-up covers for pictures on the PC; not part of the app
pub const DEMO: u16 = 6;
/// Sleeves of paper and the shape of a record, for `scene::crates`: needed with every theme, small
pub const CRATES: u16 = 7;
pub const SAVERS: u16 = 8;
pub const THUMBS: u16 = 9;
pub const WHEEL: u16 = 10;
pub const JUKEBOX: u16 = 11;
pub const SILVER: u16 = 12;
pub const AMP: u16 = 13;
pub const TAPE: u16 = 14;
pub const MATRIX: u16 = 15;
pub const METRO: u16 = 16;
pub const STUDIO: u16 = 17;
pub const LUNA: u16 = 18;
pub const ARCADE: u16 = 19;
pub const FOLDER: u16 = 20;
pub const ORBIT: u16 = 21;
pub const BERRY: u16 = 22;
pub const SODA: u16 = 23;
pub const CRYSTAL: u16 = 24;
pub const MATTE: u16 = 25;
pub const PULSE: u16 = 26;
pub const STRIDE: u16 = 27;
pub const ION: u16 = 28;
pub const POP: u16 = 29;
pub const PRISM: u16 = 30;
pub const GLOBE: u16 = 31;
pub const PHONE: u16 = 32;
pub const LYING: u16 = 33;
pub const KEYS: u16 = 34;
pub const CAPSULE: u16 = 35;
pub const CAMERA: u16 = 36;
pub const MUSICBOX: u16 = 37;
pub const PINWHEEL: u16 = 38;
pub const FLOPPY: u16 = 39;
pub const CD: u16 = 40;
pub const RINGS: u16 = 41;
pub const SPRING: u16 = 42;
pub const VIEWER: u16 = 43;
pub const KALEIDO: u16 = 44;
pub const TILT: u16 = 45;
pub const TUBE: u16 = 46;
pub const CLEAR: u16 = 47;
/// Credits Room. Unlike opening art it is loaded only when requested.
pub const ENCORE: u16 = 48;
pub const WHEELBLACK: u16 = 49;
pub const YEAR2027: u16 = 50;
pub const YEAR2027N: u16 = 51;
pub const AERO: u16 = 57;
pub const LEOPARD: u16 = 58;
pub const SEVEN: u16 = 59;
pub const SNOWLEO: u16 = 60;
pub const CANYON: u16 = 61;
pub const KOI: u16 = 62;
pub const CATCHER: u16 = 63;
