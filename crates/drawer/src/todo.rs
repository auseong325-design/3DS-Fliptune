// SPDX-License-Identifier: MIT
use super::*;
pub use days::{Item, List};
pub fn open(fs: &dyn Files, p: store::Place, today: Date) -> Res<List> {
    List::open(fs, p, today, true)
}
