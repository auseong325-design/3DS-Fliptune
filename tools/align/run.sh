#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# All tests of the crates as ARM11 programs under QEMU. Like the console, and unlike Azahar and the PC, QEMU stops at LDRD, STRD, LDM,
# STM, VLDR, VLDM, VSTM, LDREX and SWP on a place that is not a multiple of four (LDREXD: of eight). The compiler may use plain
# loads on any place, as in the build for the console.
#   bash tools/align/run.sh [-p crate ...] [-- names of tests]
# Needs: rustup target add arm-unknown-linux-musleabihf
set -euo pipefail
t=arm-unknown-linux-musleabihf
export RUSTFLAGS="-C target-cpu=mpcore -C target-feature=-strict-align -C relocation-model=static -C link-self-contained=yes -C linker=rust-lld -C debug-assertions=off"
export CARGO_TARGET_ARM_UNKNOWN_LINUX_MUSLEABIHF_RUNNER="qemu-arm -cpu arm11mpcore" CARGO_PROFILE_TEST_DEBUG=0
[ $# -gt 0 ] && [ "$1" != -- ] || set -- --workspace --exclude fliptune-probe "$@"
cargo test --offline --no-fail-fast --target $t "$@"
