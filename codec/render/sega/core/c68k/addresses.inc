// SPDX-License-Identifier: GPL-2.0-or-later
// Adapted from Yabause C68K as distributed with Highly Theoretical.
// See ../../README.md for changes and source.

// Address calculations shared by the instruction handlers. Keep all
// extension fetches and register updates in instruction order.
static __attribute__((noinline)) u32 ea(c68k_struc *CPU, pointer *pc, u32 Opcode, u32 mode)
{
    u32 adr;
    pointer PC = *pc;
    switch (mode) {
    case 1:
        adr = CPU->A[(Opcode >> 0) & 7];
        break;
    case 2:
        adr = CPU->A[(Opcode >> 0) & 7];
        CPU->A[(Opcode >> 0) & 7] += 1;
        break;
    case 3:
        adr = CPU->A[(Opcode >> 0) & 7] - 1;
        CPU->A[(Opcode >> 0) & 7] = adr;
        break;
    case 4:
        adr = CPU->A[(Opcode >> 0) & 7] + (s32)(s16)FETCH_WORD;
        PC += 2;
        break;
    case 5:
        adr = CPU->A[(Opcode >> 0) & 7];
        DECODE_EXT_WORD
        break;
    case 6:
        adr = (s32)(s16)FETCH_WORD;
        PC += 2;
        break;
    case 7:
        adr = (s32)FETCH_LONG;
        PC += 4;
        break;
    case 8:
        adr = CPU->A[7];
        CPU->A[7] += 2;
        break;
    case 9:
        adr = CPU->A[7] - 2;
        CPU->A[7] = adr;
        break;
    case 10:
        adr = CPU->A[(Opcode >> 0) & 7];
        CPU->A[(Opcode >> 0) & 7] += 2;
        break;
    case 11:
        adr = CPU->A[(Opcode >> 0) & 7] - 2;
        CPU->A[(Opcode >> 0) & 7] = adr;
        break;
    case 12:
        adr = CPU->A[(Opcode >> 0) & 7];
        CPU->A[(Opcode >> 0) & 7] += 4;
        break;
    case 13:
        adr = CPU->A[(Opcode >> 0) & 7] - 4;
        CPU->A[(Opcode >> 0) & 7] = adr;
        break;
    case 14:
        adr = CPU->A[7];
        CPU->A[7] += 4;
        break;
    case 15:
        adr = CPU->A[7] - 4;
        CPU->A[7] = adr;
        break;
    case 16:
        adr = (PC - CPU->BasePC) + (s32)(s16)FETCH_WORD;
        PC += 2;
        break;
    case 17:
        adr = PC - CPU->BasePC;
        DECODE_EXT_WORD
        break;
    case 18:
        adr = CPU->A[(Opcode >> 9) & 7];
        break;
    case 19:
        adr = CPU->A[(Opcode >> 9) & 7];
        CPU->A[(Opcode >> 9) & 7] += 1;
        break;
    case 20:
        adr = CPU->A[(Opcode >> 9) & 7] - 1;
        CPU->A[(Opcode >> 9) & 7] = adr;
        break;
    case 21:
        adr = CPU->A[(Opcode >> 9) & 7] + (s32)(s16)FETCH_WORD;
        PC += 2;
        break;
    case 22:
        adr = CPU->A[(Opcode >> 9) & 7];
        DECODE_EXT_WORD
        break;
    case 23:
        adr = CPU->A[(Opcode >> 9) & 7];
        CPU->A[(Opcode >> 9) & 7] += 4;
        break;
    case 24:
        adr = CPU->A[(Opcode >> 9) & 7] - 4;
        CPU->A[(Opcode >> 9) & 7] = adr;
        break;
    case 25:
        adr = CPU->A[(Opcode >> 9) & 7];
        CPU->A[(Opcode >> 9) & 7] += 2;
        break;
    case 26:
        adr = CPU->A[(Opcode >> 9) & 7] - 2;
        CPU->A[(Opcode >> 9) & 7] = adr;
        break;
    case 27:
        adr = CPU->A[7];
        break;
    default:
        return 0;
    }
    *pc = PC;
    return adr;
}
