// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Nicolas Allemand. See LICENSE.z80.
// Adapted for a fixed QSound memory map and an external interrupt scheduler.
#ifndef Z80_Z80_H_
#define Z80_Z80_H_

#include <stdint.h>
#include <stdbool.h>

typedef struct z80 z80;
struct z80 {
  uint32_t cyc; // cycle count (t-states)

  uint16_t pc, sp, ix, iy; // special purpose registers
  uint16_t mem_ptr; // "wz" register
  uint8_t a, b, c, d, e, h, l; // main registers
  uint8_t a_, b_, c_, d_, e_, h_, l_, f_; // alternate registers
  uint8_t i, r; // interrupt vector, memory refresh

  // flags: sign, zero, yf, half-carry, xf, parity/overflow, negative, carry
  bool sf : 1, zf : 1, yf : 1, hf : 1, xf : 1, pf : 1, nf : 1, cf : 1;

  uint8_t iff_delay;
  uint8_t interrupt_mode;
  bool iff1 : 1, iff2 : 1;
  bool halted : 1;
  bool int_pending : 1, fault : 1;
};

#endif // Z80_Z80_H_
