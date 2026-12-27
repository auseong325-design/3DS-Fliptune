"""ELF32 symbols, libctru HID time and optional application counters."""
import re
import struct
import time

from PIL import Image

TYPES = dict(u8="B", u16="H", u32="I", u64="Q", i8="b", i16="h", i32="i", i64="q", f32="f")
LOOK = "frames page song position_ms gaps free_bytes trouble playing heartbeat".split()
HZ = 268123480
FPS = 59.8261


def symbols(elf):
    data = elf.read_bytes()
    if data[:6] != b"\x7fELF\x01\x01" or len(data) < 52:
        raise ValueError("need ELF32 little endian")
    table, = struct.unpack_from("<I", data, 32)
    stride, count = struct.unpack_from("<HH", data, 46)
    sections = [struct.unpack_from("<10I", data, table + stride * i) for i in range(count)]
    result = {}
    for _, kind, _, _, start, size, link, _, _, step in sections:
        if kind != 2:
            continue
        base, length = sections[link][4:6]
        names = data[base:base + length]
        for offset in range(start, start + size, step):
            name, addr, span, info, _, section = struct.unpack_from("<IIIBBH", data, offset)
            if section and name and addr and (info & 15) <= 2:
                key = names[name:names.index(b"\0", name)].decode("utf-8", "replace")
                result[key] = addr, span
    return result


def read(rpc, addr, size):
    data = rpc.read_memory(addr, size)
    if data is None or len(data) != size:
        raise RuntimeError(f"ReadMemory failed at {addr:#x}")
    return data


def fields(rpc, syms, specs):
    values = {}
    for spec in specs:
        name, _, kind = spec.partition(":")
        sym, _, delta = name.partition("+")
        if sym not in syms or kind not in TYPES:
            raise ValueError(f"unknown symbol or type: {spec}")
        addr, size = syms[sym]
        fmt = "<" + TYPES[kind]
        offset = int(delta or "0", 0)
        n = struct.calcsize(fmt)
        if offset < 0 or (size and offset + n > size):
            raise ValueError(f"outside {sym}")
        values[name], = struct.unpack(fmt, read(rpc, addr + offset, n))
    return values


def look(rpc, syms):
    if "ft_look" not in syms:
        return {}
    addr, size = syms["ft_look"]
    n = min(len(LOOK), size // 4)
    data = read(rpc, addr, min(size, 36 + 128 + 12))
    result = dict(zip(LOOK, struct.unpack_from(f"<{n}I", data)))
    if len(data) > 36:
        result["title"] = data[36:164].split(b"\0", 1)[0].decode("utf-8", "replace")
    if len(data) == 176:
        result |= zip(("seen", "shots", "heard"), struct.unpack_from("<3I", data, 164))
    return result


class Clock:
    def __init__(self, rpc, syms):
        self.rpc = rpc
        self.addr = 0
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            # libctru maps HID first in the diagnostic build without symbols.
            self.addr = fields(rpc, syms, ["hidSharedMem:u32"])["hidSharedMem"] if (
                "hidSharedMem" in syms) else 0x10000000
            if self.addr:
                try:
                    a = self.ticks()
                    time.sleep(.05)
                    if 0 < self.ticks() - a < HZ:
                        return
                except (ValueError, RuntimeError):
                    pass
            time.sleep(.05)
        raise TimeoutError("no advancing HID clock; supply the matching ELF")

    def ticks(self):
        t, previous, index = struct.unpack("<QQI", read(self.rpc, self.addr, 20))
        period = HZ // 234
        if index >= 8 or abs(t - previous - period * 8) > period:
            raise ValueError("invalid HID timestamp")
        return t + index * period

    def wait(self, frames):
        start = last = self.ticks()
        goal = start + round(frames * HZ / FPS)
        deadline = time.monotonic() + 6
        while last < goal:
            time.sleep(min(.025, (goal - last) / HZ / 2))
            now = self.ticks()
            if now < last or time.monotonic() > deadline:
                raise TimeoutError("HID clock stalled or reset")
            if now > last:
                deadline = time.monotonic() + 6
            last = now


def screens(rpc, depth):
    w, h, data = rpc.screenshot_raw(2 if depth else 1)
    image = Image.frombytes("RGB", (w, h), data)
    if depth:
        if image.size != (800, 960):
            raise ValueError(f"unexpected stereo layout {image.size}")
        # Half-width side-by-side at 2x has two identical rows per scanline.
        image = image.resize((800, 480), Image.Resampling.NEAREST)
    elif image.size != (400, 480):
        raise ValueError(f"unexpected layout {image.size}")
    parts = {"top": image.crop((0, 0, 400, 240)), "bottom": image.crop((40, 240, 360, 480))}
    if depth:
        parts["right"] = image.crop((400, 0, 800, 240))
    return parts


def shot(rpc, depth, out, name):
    if not re.fullmatch(r"[\w.-]+", name):
        raise ValueError("invalid shot name")
    for side, image in screens(rpc, depth).items():
        image.save(out / f"{name}-{side}.png")
