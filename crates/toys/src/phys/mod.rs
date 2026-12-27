// SPDX-License-Identifier: MIT
//! Fixed-point kernels use the original scales and order of operations.
//! Read through toy views. Low-level calls require initialized state, valid indices and physical units.
// Keep the original rounding, clamps and order of comparisons (including NaN).
#![allow(
    unused_assignments,
    clippy::manual_clamp,
    clippy::approx_constant,
    clippy::too_many_arguments,
    clippy::neg_cmp_op_on_partial_ord
)]
pub mod camera;
pub mod capsule;
pub mod cd;
pub mod floppy;
pub mod globe;
pub mod lie;
pub mod musicbox;
pub mod parts;
pub mod pinwheel;
pub mod rings;
mod score;
pub mod spring;
