#!/bin/bash
# SPDX-License-Identifier: MIT
set -eu
export CARGO_TARGET_ARM_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld
export CARGO_TARGET_ARM_UNKNOWN_LINUX_MUSLEABIHF_RUNNER="qemu-arm -cpu arm11mpcore"
export CARGO_PROFILE_TEST_DEBUG=0
cargo test --offline -q -p ft-photo --target arm-unknown-linux-musleabihf -- --test-threads=1
du -sh "$CARGO_TARGET_DIR"
