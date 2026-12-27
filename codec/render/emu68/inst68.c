#include "port.h"
/*
 * @file    emu68/inst68.c
 * @brief   68000 instructions emulation
 * @author  http://sourceforge.net/users/benjihan
 *
 * Copyright (c) 1998-2016 Benjamin Gerard
 *
 * This program is free software: you can redistribute it and/or
 * modify it under the terms of the GNU General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful, but
 * WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.
 *
 * If not, see <http://www.gnu.org/licenses/>.
 *
 */

#ifdef HAVE_CONFIG_H
# include "config.h"
#endif

#include "emu68_private.h"
#include "inst68.h"
#include "assert68.h"
#include "srdef68.h"
#include "struct68.h"
#include "excep68.h"
#include "cc68.h"
#include "mem68.h"
#include "emu68.h"

/* ,-----------.
   | Exception |
   `-----------' */

#include "inl68_exception.h"
#include "inl68_progctrl.h"

#define BCC_TEMPLATE(CC)                                                \
  static void bcc_##CC(emu68_t * const emu68, const addr68_t addr) {     \
  if (inl_is_cc##CC(REG68.sr))                                           \
    REG68.pc = addr;                                                    \
  }

static void bcc_0(emu68_t * const emu68, const addr68_t addr)
{
  REG68.pc = addr;
}

static void bcc_1(emu68_t * const emu68, const addr68_t addr)
{
  inl_bsr68(emu68, addr);
}

BCC_TEMPLATE(2)
BCC_TEMPLATE(3)
BCC_TEMPLATE(4)
BCC_TEMPLATE(5)
BCC_TEMPLATE(6)
BCC_TEMPLATE(7)
BCC_TEMPLATE(8)
BCC_TEMPLATE(9)
BCC_TEMPLATE(A)
BCC_TEMPLATE(B)
BCC_TEMPLATE(C)
BCC_TEMPLATE(D)
BCC_TEMPLATE(E)
BCC_TEMPLATE(F)

void (* const bcc68[16])(emu68_t * const, const addr68_t) = {
  bcc_0, bcc_1, bcc_2, bcc_3, bcc_4, bcc_5, bcc_6, bcc_7,
  bcc_8, bcc_9, bcc_A, bcc_B, bcc_C, bcc_D, bcc_E, bcc_F
};

#define DBCC_TEMPLATE(CC)                                               \
  static void dbcc_##CC(emu68_t * const emu68, const int dn) {          \
    const uint68_t pc = REG68.pc;                                       \
    if (!inl_is_cc##CC(REG68.sr)) {                                     \
      int68_t a = (u16)(REG68.d[dn]-1);                                 \
      REG68.d[dn] = (REG68.d[dn] & 0xFFFF0000) | a;                     \
      if (a != 0xFFFF) {                                                \
        REG68.pc = pc + get_nextw();                                    \
      } else {                                                          \
        REG68.pc = pc + 2;                                              \
      }                                                                 \
    } else {                                                            \
      REG68.pc = pc + 2;                                                \
    }                                                                   \
  }

DBCC_TEMPLATE(0)
DBCC_TEMPLATE(1)
DBCC_TEMPLATE(2)
DBCC_TEMPLATE(3)
DBCC_TEMPLATE(4)
DBCC_TEMPLATE(5)
DBCC_TEMPLATE(6)
DBCC_TEMPLATE(7)
DBCC_TEMPLATE(8)
DBCC_TEMPLATE(9)
DBCC_TEMPLATE(A)
DBCC_TEMPLATE(B)
DBCC_TEMPLATE(C)
DBCC_TEMPLATE(D)
DBCC_TEMPLATE(E)
DBCC_TEMPLATE(F)

void (* const dbcc68[])(emu68_t * const, const int) = {
  dbcc_0, dbcc_1, dbcc_2, dbcc_3, dbcc_4, dbcc_5, dbcc_6, dbcc_7,
  dbcc_8, dbcc_9, dbcc_A, dbcc_B, dbcc_C, dbcc_D, dbcc_E, dbcc_F
};

#define SCC_TEMPLATE(CC)                                                \
  static int scc_##CC(emu68_t * const emu68)                            \
  {                                                                     \
    return (u8) -inl_is_cc##CC(REG68.sr);                               \
  }

SCC_TEMPLATE(0)
SCC_TEMPLATE(1)
SCC_TEMPLATE(2)
SCC_TEMPLATE(3)
SCC_TEMPLATE(4)
SCC_TEMPLATE(5)
SCC_TEMPLATE(6)
SCC_TEMPLATE(7)
SCC_TEMPLATE(8)
SCC_TEMPLATE(9)
SCC_TEMPLATE(A)
SCC_TEMPLATE(B)
SCC_TEMPLATE(C)
SCC_TEMPLATE(D)
SCC_TEMPLATE(E)
SCC_TEMPLATE(F)

int (* const scc68[])(emu68_t * const) = {
  scc_0, scc_1, scc_2, scc_3, scc_4, scc_5, scc_6, scc_7,
  scc_8, scc_9, scc_A, scc_B, scc_C, scc_D, scc_E, scc_F
};
