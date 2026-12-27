// SPDX-License-Identifier: MIT
//! TENA phone. Hinge at y=0, keypad below it, x right, cm.
//! Pull the lid vertically. Its screen turns to the left about its middle when a finger drags it sideways. A flick is enough for
//! both; pulled down while it lies, it gets up and folds.
//! The key on the left edge turns the light on.
//! A opens or confirms, and folds the idle one when it is seen whole. X turns the idle screen or ends.
//! Y changes distance. B also flaps while the game runs and it is open.
//! KEYS gives centres and half sizes in order of the domes.
//! Draw lid.a and roll.a as separate rotations in degrees.
//! Show depth 0..1, ring lean, and the glass returned by lcd.
//! Button/Release part is the key, Call part is a PZ bit index.
//! Flap marks a wing stroke. Music requests are actions.
//! Save display.changed frames, including the per-song scores.
pub type Lie = crate::handset::Handset<true>;
pub const KEYS: &[[f32; 4]] = &[
    [-1.5, -3.98, 0.68, 0.4],
    [0.0, -3.98, 0.68, 0.4],
    [1.5, -3.98, 0.68, 0.4],
    [-1.5, -4.94, 0.68, 0.4],
    [0.0, -4.94, 0.68, 0.4],
    [1.5, -4.94, 0.68, 0.4],
    [-1.5, -5.9, 0.68, 0.4],
    [0.0, -5.9, 0.68, 0.4],
    [1.5, -5.9, 0.68, 0.4],
    [-1.5, -6.86, 0.68, 0.4],
    [0.0, -6.86, 0.68, 0.4],
    [1.5, -6.86, 0.68, 0.4],
    [-1.78, -2.56, 0.46, 0.28],
    [0.0, -3.18, 0.68, 0.2],
    [1.78, -2.56, 0.46, 0.28],
    [-1.78, -1.06, 0.46, 0.23],
    [1.78, -1.06, 0.46, 0.23],
    [0.0, -1.78, 1.02, 1.02],
    [0.0, -1.78, 0.52, 0.52],
];

/// Orthographic footprint on the key plate. The arm remains a handle even when the glass
/// lies across it. The head pivots 4.75 cm from the pin (art/lying/make.py).
pub(crate) fn head([x, y]: [f32; 2], lid: f32, roll: f32) -> bool {
    let (s, c) = libm::sincosf((180. - lid).to_radians());
    let y = y - 0.16;
    let end = 6.25 * c + 0.84 * s;
    if x.abs() <= 2.55 && (end.min(0.) - 0.45..=end.max(0.) + 0.45).contains(&y) {
        return true;
    }
    // Invert the foreshortening, then the swivel. Near edge-on the arm covers the pin.
    let dy = y - 4.75 * c - 0.35 * s;
    let (sin, cos) = libm::sincosf(roll.to_radians());
    let dx = x * c;
    (cos * dx + sin * dy).abs() <= 2.60 * c.abs() + 0.23 * s * sin
        && (cos * dy - sin * dx).abs() <= 3.55 * c.abs() + 0.23 * s * cos
}
