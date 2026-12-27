# SPDX-License-Identifier: GPL-3.0-only
"""Reads the programs for the picture chip as picasso has written them and looks for what stops a real chip and no emulator.

    python3 app/shaders/check.py gfx.shbin

* Every component of every output register that a program names has to be written, on every way through it, exactly once. The chip
  hands a corner on when all of them are there. With one missing it waits for ever and takes the whole list of orders with it: the
  screen stays black, and the next frame never begins (observed on both an original and a New 3DS XL).
* Each output is written whole by one order, or component by component by four, as the diagnosis app did on both consoles. Other
  pieces are said to have stopped a New 3DS (sms-3ds, CONTRIBUTING.md).
* One order reads at most one of the inputs: the chip has a single line to them, two different ones do not work (picasso, issue 6).
* Two `mova` in a row freeze it (manual of picasso).
* What is read from a register for work has been written before.
"""
import struct
import sys

ADD, DP3, DP4, DPH, DST, EX2, LG2, LITP, MUL, SGE, SLT, FLR, MAX, MIN, RCP, RSQ = range(16)
MOVA, MOV, DPHI, DSTI, SGEI, SLTI = 0x12, 0x13, 0x18, 0x19, 0x1A, 0x1B
BREAK, NOP, END, BREAKC, CALL, CALLC, CALLU, IFU, IFC, LOOP, EMIT, SETEMIT, JMPC, JMPU, CMP = range(0x20, 0x2F)
ONE = {EX2, LG2, LITP, FLR, RCP, RSQ, MOVA, MOV}        # with a single source
TURNED = {DPHI, DSTI, SGEI, SLTI}                       # the second source is the wide one
FIRST = {EX2, LG2, RCP, RSQ}                            # read x of what they are given
WORK = 0x10                                             # the first of the sixteen registers for work


def words(b, at, n):
    return struct.unpack_from(f'<{n}I', b, at)


class Program:
    """One entry of the file: where it begins and what it says it gives"""

    def __init__(self, b, at):
        head = words(b, at, 16)
        assert head[0] == 0x454C5644, 'no program here'
        self.vertex = (head[1] >> 16 & 0xFF) == 0
        self.main = head[2]
        self.outputs = set()
        for i in range(head[11]):
            _, reg, _, _ = struct.unpack_from('<4H', b, at + head[10] + 8 * i)
            self.outputs.add(reg)


def load(b):
    magic, n = words(b, 0, 2)
    assert magic == 0x424C5644, 'not a file of picasso'
    at = 8 + 4 * n
    head = words(b, at, 6)
    code = words(b, at + head[2], head[3])
    how = [words(b, at + head[4] + 8 * i, 1)[0] for i in range(head[5])]
    return code, how, [Program(b, a) for a in words(b, 8, n)]


def operands(op, w, how):
    """(register written or None, its components, [(register read, its components)])"""
    if op >= 0x30:                                      # mad: three sources
        d = how[w & 0x1F]
        wide_third = op < 0x38
        src = [w >> 17 & 0x1F, w >> 12 & 0x1F if wide_third else w >> 10 & 0x7F, w >> 5 & 0x7F if wide_third else w >> 5 & 0x1F]
        to = w >> 24 & 0x1F
    else:
        d = how[w & 0x7F]
        src = [w >> 12 & 0x1F, w >> 7 & 0x7F] if op in TURNED else [w >> 12 & 0x7F, w >> 7 & 0x1F]
        to = w >> 21 & 0x1F
        if op in ONE:
            src = src[:1]
        if op & ~1 == CMP or op == MOVA:
            to = None
    mask = [i for i in range(4) if d >> (3 - i) & 1]
    wants = {DP3: [0, 1, 2], DP4: [0, 1, 2, 3]}.get(op, [0] if op in FIRST else mask)
    if op & ~1 == CMP:
        wants = [0, 1]
    reads = []
    for k, r in enumerate(src):
        turn = d >> (5 + 9 * k) & 0xFF                  # two bits for each component, x in the highest
        reads.append((r, sorted({turn >> (6 - 2 * i) & 3 for i in wants})))
    return to, mask, reads


def check(name, code, how, p):
    faults = []

    def fault(at, what):
        line = f'{name}: at {at:#x}: {what}'
        if line not in faults:
            faults.append(line)

    every = frozenset((r, i) for r in p.outputs for i in range(4))
    seen = set()
    todo = [(p.main, frozenset(), frozenset(), False)]
    while todo:
        state = todo.pop()
        if state in seen:
            continue
        seen.add(state)
        at, out, work, moved = state
        if at >= len(code):
            fault(at, 'path leaves the program without an end')
            continue
        w = code[at]
        op = w >> 26
        there = w >> 10 & 0xFFF
        if op == END:
            for r, i in sorted(every - out):
                fault(at, f'o{r}.{"xyzw"[i]} was never written: the chip would wait for it for ever')
            continue
        if op == NOP:
            todo.append((at + 1, out, work, False))
        elif op in (JMPC, JMPU):
            todo.append((at + 1, out, work, False))
            if there <= at:
                fault(at, 'a backward jump may never reach an end')
            else:
                todo.append((there, out, work, False))
        elif op in (IFC, IFU):
            # what follows the if comes after the else, which this walk would have to remember: nobody has needed one yet
            fault(at, 'this check knows no "if"; use jmpc, or teach it')
        elif op in (BREAK, BREAKC, CALL, CALLC, CALLU, LOOP, EMIT, SETEMIT):
            fault(at, f'this check does not know the order {op:#x}; teach it before it goes to a console')
        else:
            if op == MOVA and moved:
                fault(at, 'two mova in a row freeze the chip')
            to, mask, reads = operands(op, w, how)
            if len({r for r, _ in reads if r < WORK}) > 1:
                fault(at, 'reads two inputs at once; copy one of them first')
            for r, comps in reads:
                if WORK <= r < 2 * WORK:
                    for i in comps:
                        if (r, i) not in work:
                            fault(at, f'r{r - WORK}.{"xyzw"[i]} is read and was never written')
            if to is not None and to < WORK:
                if len(mask) not in (1, 4):
                    fault(at, f'o{to} is written in pieces; put it together in a register for work')
                for i in mask:
                    if (to, i) in out:
                        fault(at, f'o{to}.{"xyzw"[i]} is written a second time')
                    if to not in p.outputs:
                        fault(at, f'o{to} is written, but the program does not name it')
                out = out | {(to, i) for i in mask}
            elif to is not None:
                work = work | {(to, i) for i in mask}
            todo.append((at + 1, out, work, op == MOVA))
    return faults


def main(path):
    code, how, programs = load(open(path, 'rb').read())
    faults = []
    if len(code) > 512:
        faults.append('libctru sends only the first 512 vertex instructions')
    for i, p in enumerate(programs):
        faults += check(f'program {i}', code, how, p)
    for f in faults:
        print(f, file=sys.stderr)
    if not faults:
        print(f'{len(programs)} programs for the picture chip: every output is written once')
    return 1 if faults else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1]))
