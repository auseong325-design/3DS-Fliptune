// SPDX-License-Identifier: MIT
//! Fold phone. Hinge at y=0, keypad below it, x right, cm.
//! Tap or pull the lid vertically. Drag the whip at the right.
//! A flips, Y changes distance, X selects or calls from afar.
//! D-pad moves the thumb, or the list and music selection.
//! KEYS gives centres and half sizes in order of the domes.
//! Draw lid.a in degrees and the whip extended by whip cm.
//! Show depth 0..1, ring lean, charm and its 16.16 beads.
//! Use lcd for the inner and outer glass. Dim with backlight.
//! Button/Release part is the key, Call part is a cue bit index.
//! Save the settings on display.changed, never the memo.
pub type Phone = crate::handset::Handset<false>;
pub const KEYS: &[[f32; 4]] = &[
    [-1.38, -4.62, 0.62, 0.43],
    [0.0, -4.62, 0.62, 0.43],
    [1.38, -4.62, 0.62, 0.43],
    [-1.38, -5.66, 0.62, 0.43],
    [0.0, -5.66, 0.62, 0.43],
    [1.38, -5.66, 0.62, 0.43],
    [-1.38, -6.7, 0.62, 0.43],
    [0.0, -6.7, 0.62, 0.43],
    [1.38, -6.7, 0.62, 0.43],
    [-1.38, -7.74, 0.62, 0.43],
    [0.0, -7.74, 0.62, 0.43],
    [1.38, -7.74, 0.62, 0.43],
    [-1.38, -3.72, 0.62, 0.28],
    [0.0, -3.72, 0.62, 0.28],
    [1.38, -3.72, 0.62, 0.28],
    [-1.62, -1.32, 0.48, 0.28],
    [1.62, -1.32, 0.48, 0.28],
    [-1.62, -2.32, 0.48, 0.28],
    [1.62, -2.32, 0.48, 0.28],
    [0.0, -2.1, 0.98, 0.98],
    [0.0, -2.1, 0.43, 0.43],
];
