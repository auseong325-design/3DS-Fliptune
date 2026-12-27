// SPDX-License-Identifier: GPL-3.0-only
//! Written by `art/things/make.py`: the pictures of the things in the drawer, their shades and outlines, and where they lie.
#![cfg_attr(rustfmt, rustfmt::skip)]
use crate::{art::things as art, page};
use ft_draw::Sprite;
use ft_view::toy;

pub struct Lies {
    /// With Korean words on it, with English ones
    pub looks: [Sprite; 2],
    /// Instead of that when `toy::look` is 1, 2 and so on, of the same size
    pub more: &'static [Sprite],
    /// Half as fine as the screen; larger than the picture by `ROOM` points on every side
    pub shade: Sprite,
    /// Its outline from the middle of the picture, clockwise and convex
    pub outline: &'static [(i8, i8)],
    /// How far it is turned in the picture, clockwise
    pub turn: f32,
    /// If the toy itself was photographed: points to the centimetre, and where its origin is, from the middle of the picture
    pub cm: f32,
    pub origin: Option<(f32, f32)>,
}
/// A thing and the place it lies at when nobody has moved it: its middle, in points from the upper left corner of the first floor
pub struct Thing {
    /// Of the page or the toy
    pub number: u8,
    pub lies: &'static Lies,
    pub at: (i16, i16),
}
pub const ROOM: f32 = 14.0;
pub static MEMO: Lies = Lies { looks: [art::MEMO, art::MEMO_EN], more: &[], shade: art::MEMO_SHADE, outline: &[(34, 39), (-26, 45), (-34, -27), (-34, -34), (-30, -40), (14, -45), (20, -45), (26, -40), (36, 35)], turn: -0.105, cm: 11.0, origin: None };
pub static STICKY: Lies = Lies { looks: [art::STICKY, art::STICKY_EN], more: &[], shade: art::STICKY_SHADE, outline: &[(25, -26), (31, -14), (18, 32), (-30, 20), (-31, 20), (-27, -26), (-23, -32)], turn: 0.140, cm: 11.0, origin: None };
pub static WORDS: Lies = Lies { looks: [art::WORDS, art::WORDS_EN], more: &[], shade: art::WORDS_SHADE, outline: &[(36, -28), (26, 34), (24, 36), (20, 36), (-36, 28), (-26, -34), (-24, -36), (-20, -36), (28, -30)], turn: 0.157, cm: 11.0, origin: None };
pub static PAINT: Lies = Lies { looks: [art::PAINT, art::PAINT_EN], more: &[], shade: art::PAINT_SHADE, outline: &[(44, -26), (44, -12), (40, 30), (38, 32), (-40, 26), (-44, 26), (-44, 12), (-40, -30), (-38, -32)], turn: 0.087, cm: 11.0, origin: None };
pub static DIARY: Lies = Lies { looks: [art::DIARY, art::DIARY_EN], more: &[], shade: art::DIARY_SHADE, outline: &[(38, -36), (28, 42), (20, 42), (-36, 36), (-38, 32), (-28, -42), (-20, -42)], turn: 0.122, cm: 11.0, origin: None };
pub static FLIP: Lies = Lies { looks: [art::FLIP, art::FLIP_EN], more: &[], shade: art::FLIP_SHADE, outline: &[(32, 12), (30, 16), (27, 18), (-21, 26), (-25, 26), (-33, -10), (-30, -16), (-28, -18), (25, -26), (32, 6)], turn: -0.192, cm: 11.0, origin: None };
pub static MIX: Lies = Lies { looks: [art::MIX, art::MIX_EN], more: &[], shade: art::MIX_SHADE, outline: &[(46, 24), (44, 24), (-42, 30), (-46, -24), (-44, -26), (42, -30)], turn: -0.070, cm: 11.0, origin: None };
pub static VOICE: Lies = Lies { looks: [art::VOICE, art::VOICE_EN], more: &[], shade: art::VOICE_SHADE, outline: &[(20, 34), (-2, 38), (-10, 38), (-22, -26), (-22, -34), (8, -40), (10, -38), (16, -12), (22, 24)], turn: -0.157, cm: 11.0, origin: None };
pub static CALENDAR: Lies = Lies { looks: [art::CALENDAR, art::CALENDAR_EN], more: &[], shade: art::CALENDAR_SHADE, outline: &[(34, -24), (34, -4), (32, 26), (-34, 24), (-34, 6), (-32, -24), (-30, -26)], turn: 0.052, cm: 11.0, origin: None };
pub static BOOTH: Lies = Lies { looks: [art::BOOTH, art::BOOTH_EN], more: &[], shade: art::BOOTH_SHADE, outline: &[(28, -40), (28, -36), (6, 46), (-12, 44), (-28, 40), (-28, 36), (-6, -46), (-4, -46), (26, -40)], turn: 0.227, cm: 11.0, origin: None };
pub static QR: Lies = Lies { looks: [art::QR, art::QR], more: &[], shade: art::QR_SHADE, outline: &[(22, -16), (20, 17), (18, 19), (-20, 16), (-22, 14), (-24, 9), (-22, -14), (-20, -20), (10, -18)], turn: 0.087, cm: 11.0, origin: None };
pub static PHOTOS: Lies = Lies { looks: [art::PHOTOS, art::PHOTOS_EN], more: &[], shade: art::PHOTOS_SHADE, outline: &[(44, 26), (-36, 37), (-44, -6), (-44, -11), (-42, -24), (30, -36), (38, -18), (44, 22)], turn: -0.140, cm: 11.0, origin: None };
pub static READER: Lies = Lies { looks: [art::READER, art::READER_EN], more: &[], shade: art::READER_SHADE, outline: &[(35, -42), (35, -32), (27, 39), (3, 48), (-34, 34), (-35, 33), (-35, 22), (-27, -47), (-26, -48), (-19, -48)], turn: 0.105, cm: 11.0, origin: None };
pub static FILM: Lies = Lies { looks: [art::FILM, art::FILM_EN], more: &[], shade: art::FILM_SHADE, outline: &[(48, -22), (44, 24), (44, 28), (32, 28), (-44, 24), (-48, 22), (-44, -24), (-44, -28), (42, -24)], turn: 0.070, cm: 11.0, origin: None };
pub static PC: Lies = Lies { looks: [art::PC, art::PC], more: &[], shade: art::PC_SHADE, outline: &[(8, 32), (-16, 36), (-18, 36), (-19, 36), (-29, 10), (-31, -4), (-31, -32), (27, -36), (31, -8), (32, 4)], turn: -0.087, cm: 11.0, origin: None };
pub static BOX: Lies = Lies { looks: [art::BOX, art::BOX], more: &[], shade: art::BOX_SHADE, outline: &[(42, 26), (42, 28), (-28, 34), (-36, 34), (-42, -16), (-42, -26), (-32, -28), (36, -34), (42, 16)], turn: -0.105, cm: 11.0, origin: None };
pub static LENS: Lies = Lies { looks: [art::LENS, art::LENS], more: &[], shade: art::LENS_SHADE, outline: &[(19, -39), (30, -23), (27, -3), (-28, 44), (-29, -19), (-25, -31), (-16, -40), (-6, -44), (8, -44)], turn: 0.419, cm: 11.0, origin: None };
pub static TIN: Lies = Lies { looks: [art::TIN, art::TIN], more: &[], shade: art::TIN_SHADE, outline: &[(30, -24), (36, -12), (34, 2), (12, 28), (-8, 36), (-30, 26), (-36, -4), (-24, -20), (4, -36), (16, -34)], turn: 0.000, cm: 11.0, origin: None };
pub static CHART: Lies = Lies { looks: [art::CHART, art::CHART_EN], more: &[], shade: art::CHART_SHADE, outline: &[(42, 46), (30, 48), (-16, 51), (-30, 51), (-30, 50), (-42, -41), (-38, -46), (36, -51), (42, -46)], turn: -0.070, cm: 11.0, origin: None };
pub static CASSETTE: Lies = Lies { looks: [art::CASSETTE, art::CASSETTE], more: &[], shade: art::CASSETTE_SHADE, outline: &[(50, 24), (46, 26), (-40, 34), (-42, 34), (-44, 30), (-50, -22), (-46, -26), (42, -34), (44, -30)], turn: -0.105, cm: 9.4, origin: Some((0.0, 0.0)) };
pub static GLOBE: Lies = Lies { looks: [art::GLOBE, art::GLOBE], more: &[], shade: art::GLOBE_SHADE, outline: &[(32, -34), (38, -22), (40, -10), (26, 44), (-8, 38), (-38, 26), (-24, -24), (-14, -38), (-4, -44), (16, -44)], turn: 0.279, cm: 11.0, origin: Some((7.0, -13.0)) };
pub static PHONE: Lies = Lies { looks: [art::PHONE, art::PHONE], more: &[], shade: art::PHONE_SHADE, outline: &[(40, -38), (38, -29), (34, -8), (16, 43), (14, 45), (8, 45), (-18, 38), (-40, 7), (-14, -34), (-2, -46)], turn: 0.244, cm: 8.7, origin: Some((16.0, -36.5)) };
pub static LYING: Lies = Lies { looks: [art::LYING, art::LYING], more: &[], shade: art::LYING_SHADE, outline: &[(26, 34), (-4, 41), (-14, 39), (-24, -2), (-28, -34), (14, -41), (28, 24), (28, 32)], turn: -0.209, cm: 8.7, origin: Some((-7.0, -33.5)) };
pub static KEYS: Lies = Lies { looks: [art::KEYS, art::KEYS], more: &[], shade: art::KEYS_SHADE, outline: &[(38, 20), (28, 22), (-34, 27), (-36, 24), (-38, -2), (-12, -16), (24, -27), (32, -26), (36, -21)], turn: -0.087, cm: 8.6, origin: Some((0.0, 10.5)) };
pub static CAPSULE: Lies = Lies { looks: [art::CAPSULE, art::CAPSULE_EN], more: &[], shade: art::CAPSULE_SHADE, outline: &[(36, 46), (-26, 54), (-27, 50), (-37, -42), (-36, -46), (-7, -52), (22, -52), (23, -52), (30, -4)], turn: -0.122, cm: 8.1, origin: Some((-1.5, -4.0)) };
pub static CAMERA: Lies = Lies { looks: [art::CAMERA, art::CAMERA], more: &[], shade: art::CAMERA_SHADE, outline: &[(48, 24), (43, 26), (30, 26), (-50, 18), (-45, -26), (-15, -26), (35, -22), (46, -18), (50, 8), (50, 16)], turn: 0.087, cm: 7.8, origin: Some((-1.5, 0.0)) };
pub static MUSICBOX: Lies = Lies { looks: [art::MUSICBOX, art::MUSICBOX], more: &[], shade: art::MUSICBOX_SHADE, outline: &[(44, 18), (34, 20), (-36, 30), (-38, 28), (-44, -12), (-44, -16), (-42, -18), (36, -30), (38, -28), (44, 12)], turn: -0.140, cm: 7.8, origin: Some((0.0, 0.0)) };
pub static PINWHEEL: Lies = Lies { looks: [art::PINWHEEL, art::PINWHEEL], more: &[art::PINWHEEL_1, art::PINWHEEL_2, art::PINWHEEL_3], shade: art::PINWHEEL_SHADE, outline: &[(22, -54), (37, -2), (-10, 42), (-35, 54), (-37, 54), (-30, -40)], turn: 0.489, cm: 7.4, origin: Some((3.5, -21.0)) };
pub static FLOPPY: Lies = Lies { looks: [art::FLOPPY, art::FLOPPY], more: &[], shade: art::FLOPPY_SHADE, outline: &[(43, -32), (44, -28), (33, 42), (31, 46), (-40, 34), (-43, 34), (-43, 26), (-32, -42), (-30, -46), (40, -34)], turn: 0.157, cm: 8.6, origin: Some((0.5, 0.0)) };
pub static CD: Lies = Lies { looks: [art::CD, art::CD], more: &[], shade: art::CD_SHADE, outline: &[(51, -36), (51, -28), (43, 46), (37, 46), (-39, 38), (-51, 36), (-43, -45), (-42, -46), (48, -37)], turn: 0.105, cm: 6.7, origin: Some((4.5, 0.5)) };
pub static RINGS: Lies = Lies { looks: [art::RINGS, art::RINGS], more: &[], shade: art::RINGS_SHADE, outline: &[(30, -36), (34, -32), (24, 38), (20, 42), (10, 42), (-30, 36), (-34, 32), (-34, 22), (-24, -40), (-20, -42)], turn: 0.140, cm: 7.8, origin: Some((0.0, 0.0)) };
pub static SPRING: Lies = Lies { looks: [art::SPRING, art::SPRING], more: &[], shade: art::SPRING_SHADE, outline: &[(34, 4), (-17, 30), (-20, 26), (-33, 0), (-34, -6), (16, -30), (25, -18), (33, 0)], turn: 0.000, cm: 11.0, origin: Some((1.5, -1.0)) };
pub static VIEWER: Lies = Lies { looks: [art::VIEWER, art::VIEWER], more: &[], shade: art::VIEWER_SHADE, outline: &[(51, -20), (37, 20), (29, 28), (-33, 36), (-40, 30), (-48, 18), (-51, -16), (-20, -34), (0, -36), (32, -28)], turn: -0.122, cm: 7.4, origin: Some((-5.5, -4.0)) };
pub static KALEIDO: Lies = Lies { looks: [art::KALEIDO, art::KALEIDO], more: &[], shade: art::KALEIDO_SHADE, outline: &[(56, 5), (48, 9), (-46, 32), (-48, 31), (-52, 20), (-56, -6), (-54, -9), (46, -32), (48, -30), (52, -18)], turn: -0.244, cm: 8.2, origin: Some((0.0, -0.5)) };
pub static TILT: Lies = Lies { looks: [art::TILT, art::TILT], more: &[], shade: art::TILT_SHADE, outline: &[(38, -32), (38, -28), (26, 38), (24, 42), (12, 42), (-38, 32), (-38, 30), (-26, -38), (-24, -42), (-16, -42)], turn: 0.192, cm: 11.0, origin: Some((0.0, 0.0)) };
pub static LEAF: Lies = Lies { looks: [art::LEAF, art::LEAF], more: &[], shade: art::LEAF_SHADE, outline: &[(22, 24), (-22, 24), (-22, -24), (22, -24)], turn: 0.000, cm: 11.0, origin: None };
pub static SLIP: Lies = Lies { looks: [art::SLIP, art::SLIP], more: &[], shade: art::SLIP_SHADE, outline: &[(22, 18), (16, 20), (-22, 20), (-22, -20), (22, -20)], turn: 0.000, cm: 11.0, origin: None };
pub static PRINT: Lies = Lies { looks: [art::PRINT, art::PRINT], more: &[], shade: art::PRINT_SHADE, outline: &[(26, 19), (-26, 19), (-26, -19), (26, -19)], turn: 0.000, cm: 11.0, origin: None };
pub static PAD: Lies = Lies { looks: [art::PAD, art::PAD], more: &[], shade: art::PAD_SHADE, outline: &[(29, 20), (-28, 21), (-29, 20), (-29, -20), (-28, -21), (29, -20)], turn: 0.000, cm: 11.0, origin: None };
pub static MICRO: Lies = Lies { looks: [art::MICRO, art::MICRO], more: &[], shade: art::MICRO_SHADE, outline: &[(26, 16), (-26, 16), (-26, -16), (26, -16)], turn: 0.000, cm: 11.0, origin: None };
pub static ENVELOPE: Lies = Lies { looks: [art::ENVELOPE, art::ENVELOPE], more: &[], shade: art::ENVELOPE_SHADE, outline: &[(28, 18), (26, 19), (-26, 19), (-28, 18), (-28, -19), (28, -19)], turn: 0.000, cm: 11.0, origin: None };
pub static TAPE: Lies = Lies { looks: [art::TAPE, art::TAPE], more: &[], shade: art::TAPE_SHADE, outline: &[(78, 48), (76, 49), (-76, 49), (-78, 48), (-78, -48), (-76, -50), (76, -50), (78, -48)], turn: 0.000, cm: 11.0, origin: None };
pub static RECORD: Lies = Lies { looks: [art::RECORD, art::RECORD], more: &[], shade: art::RECORD_SHADE, outline: &[(30, 31), (-30, 31), (-30, -30), (-30, -31), (28, -31), (30, -30)], turn: 0.000, cm: 11.0, origin: None };
pub static PENCIL: Lies = Lies { looks: [art::PENCIL, art::PENCIL], more: &[], shade: art::PENCIL_SHADE, outline: &[(81, -36), (81, -34), (65, -24), (-40, 20), (-78, 36), (-81, 32), (-81, 28), (-75, 24), (43, -24), (61, -32)], turn: -0.419, cm: 11.0, origin: None };
pub static DIGITS: [Sprite; 10] = [art::DIGIT0, art::DIGIT1, art::DIGIT2, art::DIGIT3, art::DIGIT4, art::DIGIT5, art::DIGIT6, art::DIGIT7, art::DIGIT8, art::DIGIT9];
/// The later ones lie over the earlier ones.
pub static THINGS: &[Thing] = &[
    Thing { number: page::PHOTOS, lies: &PHOTOS, at: (136, 39) },
    Thing { number: page::BOOK, lies: &READER, at: (203, 51) },
    Thing { number: page::FILM, lies: &FILM, at: (273, 32) },
    Thing { number: page::MIX, lies: &MIX, at: (52, 34) },
    Thing { number: page::CALENDAR, lies: &CALENDAR, at: (381, 40) },
    Thing { number: page::WORDS, lies: &WORDS, at: (252, 101) },
    Thing { number: page::NOTE, lies: &MEMO, at: (41, 108) },
    Thing { number: page::PAINT, lies: &PAINT, at: (320, 117) },
    Thing { number: page::VOICE, lies: &VOICE, at: (437, 46) },
    Thing { number: page::BOOTH, lies: &BOOTH, at: (383, 111) },
    Thing { number: page::PC, lies: &PC, at: (425, 119) },
    Thing { number: page::DIARY, lies: &DIARY, at: (163, 116) },
    Thing { number: page::STICKY, lies: &STICKY, at: (102, 104) },
    Thing { number: page::FLIP, lies: &FLIP, at: (212, 128) },
    Thing { number: page::QR, lies: &QR, at: (326, 36) },
    Thing { number: page::HEAP, lies: &BOX, at: (523, 36) },
    Thing { number: page::CHART, lies: &CHART, at: (757, 54) },
    Thing { number: page::BIN, lies: &TIN, at: (511, 118) },
    Thing { number: page::SEARCH, lies: &LENS, at: (771, 113) },
    Thing { number: toy::GLOBE, lies: &GLOBE, at: (860, 46) },
    Thing { number: toy::CASSETTE, lies: &CASSETTE, at: (872, 119) },
    Thing { number: toy::PHONE, lies: &PHONE, at: (940, 48) },
    Thing { number: toy::CAMERA, lies: &CAMERA, at: (1032, 34) },
    Thing { number: toy::CAPSULE, lies: &CAPSULE, at: (985, 104) },
    Thing { number: toy::MUSICBOX, lies: &MUSICBOX, at: (1068, 88) },
    Thing { number: toy::KEYS, lies: &KEYS, at: (1055, 130) },
    Thing { number: toy::FLOPPY, lies: &FLOPPY, at: (1139, 46) },
    Thing { number: toy::PINWHEEL, lies: &PINWHEEL, at: (1168, 104) },
    Thing { number: toy::CD, lies: &CD, at: (1231, 114) },
    Thing { number: toy::LYING, lies: &LYING, at: (1222, 46) },
    Thing { number: toy::VIEWER, lies: &VIEWER, at: (1293, 41) },
    Thing { number: toy::RINGS, lies: &RINGS, at: (1306, 112) },
    Thing { number: toy::KALEIDO, lies: &KALEIDO, at: (1384, 115) },
    Thing { number: toy::TILT, lies: &TILT, at: (1370, 42) },
    Thing { number: toy::SPRING, lies: &SPRING, at: (1411, 65) },
];
