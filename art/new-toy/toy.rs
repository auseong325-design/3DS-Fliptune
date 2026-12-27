// SPDX-License-Identifier: MIT
//! NAME. Rules and movement: `crates/toys/src/RULES.rs`. Shapes and colours: art/ID.
use super::{
    room::{Hold, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    Toy,
};
use crate::art::ID as art;
use alloc::boxed::Box;
use ft_draw::Mat;
use ft_toys::{Event, RULES::TYPE};

/// Measures in cm, as in art/ID/make.py
const HALF: (f32, f32) = (3.5, 2.5);
const TOP: f32 = 0.6;

/// What only the eye sees
#[derive(Default)]
pub struct Look;

impl Thing for Look {
    type Rules = TYPE;
    const NUMBER: u8 = super::NUMBER;
    const GROUP: u16 = crate::art::NUMBER;
    const CM: f32 = 29.0;
    const SPOT: (f32, f32) = (160.0, 105.0);
    const FACE: f32 = TOP;
    const MAT: f32 = -TOP;

    fn upper(&self, _r: &TYPE) -> Hold {
        Hold { at: [0.1, -0.3, -27.2], turn: 0.17, tip: -0.58, side: 0.0, glass: 22.5, eyes: 0.9 }
    }
    fn has(&self, _r: &TYPE, (x, y): (f32, f32)) -> bool {
        x.abs() < HALF.0 && y.abs() < HALF.1
    }
    fn sound(&mut self, _e: &Event) -> Option<Voice> {
        None
    }
    fn draw(&mut self, _r: &TYPE, e: &mut Easel) {
        // the same place on both screens
        let at = Mat::moved(0.0, 0.1 * e.stir, 0.0);
        e.shadow(&art::SHADE, (HALF.0 + 1.6, HALF.1 + 1.6), &at, Self::MAT + 0.002, 0.0, 0.62);
        e.look(PLASTIC);
        e.mesh(art::CASE, art::ATLAS, &at);
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Look>::new()))
}
