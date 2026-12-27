// SPDX-License-Identifier: GPL-3.0-only
//! What this page draws besides the stationery
use crate::{
    art::mix as art,
    kit::{self, Pen},
};
use ft_draw::{Rect, Rgba};

/// The back of a case with its paper
pub fn back(p: &mut Pen, r: Rect, colour: usize, down: bool) {
    kit::shadow(p, r, if down { 1.0 } else { 2.5 });
    p.l.sprite([&art::BACK0, &art::BACK1, &art::BACK2, &art::BACK3][colour % 4], r.x, r.y, Rgba::WHITE, 0.0);
}
