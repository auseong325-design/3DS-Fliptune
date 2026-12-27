"""Deterministic input stream, bounded history and guest crash evidence."""
import os
from pathlib import Path
import random
import re
import subprocess
import time

from observe import HZ, look

FATAL = re.compile(r"(?i)\b(?:prefetch abort|data abort|undefined instruction|"
                   r"unhandled exception|fatal error|panic(?:ked)?|svcBreak|"
                   r"unmapped (?:execute|fetch)|invalid mount point|exception type)\b")
REGISTER = re.compile(r"(?i)\b(pc|lr|sp|cpsr|r1[0-5]|r\d)\s*[:= ]\s*(?:0x)?([0-9a-f]{6,8})\b")


def crash(text, elf):
    lines = text.splitlines()
    hits = [i for i, line in enumerate(lines) if FATAL.search(line)]
    if not hits:
        return ""
    i = hits[0]
    excerpt = "\n".join(lines[max(0, i - 4):i + 32])
    addresses = sorted({int(addr, 16) & ~1 for _, addr in REGISTER.findall(excerpt)
                        if 0x100000 <= int(addr, 16) < 0x8000000})
    if addresses and elf.is_file():
        from session import ROOT, wsl
        bash = str(Path(os.environ["ProgramFiles"]) / "Git/bin/bash.exe")
        cmd = [bash, "tools/w.sh", "emu", "arm-none-eabi-addr2line", "-a", "-f", "-p",
               "-C", "-i", "-e", wsl(elf), *map(hex, addresses)]
        try:
            excerpt += "\n" + subprocess.check_output(cmd, cwd=ROOT, timeout=60,
                                                       creationflags=subprocess.CREATE_NO_WINDOW,
                                                       stderr=subprocess.STDOUT).decode("utf-8", "replace")
        except (subprocess.SubprocessError, OSError) as err:
            excerpt += f"\naddr2line: {err}"
    return excerpt


def diagnose(out, elf):
    text = ""
    for path in (out / "trouble.log", out / "azahar.log"):
        if path.exists():
            text += path.read_text(encoding="utf-8", errors="replace") + "\n"
    report = crash(text, elf)
    if report:
        (out / "crash.txt").write_text(report + "\n", encoding="utf-8", newline="\n")
    return bool(report)


def gestures(seed):
    rng = random.Random(seed)
    while True:
        n = rng.random()
        hold = rng.choice([55, 70, 80, 90, 110, 140, 350, 850])
        if n < .40:
            button = rng.choice("A A B X Y L R UP DOWN DOWN LEFT RIGHT SELECT".split())
            yield f"press {button} for {hold}ms"
        elif n < .87:
            x, y = rng.choice([(32 + rng.randrange(5) * 64, 15), (160, 134), (56, 134),
                               (264, 134), (rng.randrange(20, 300), rng.randrange(43, 231))])
            yield f"touch {x + rng.randrange(-6, 7)} {y + rng.randrange(-6, 7)} for {hold}ms"
        else:
            pad = rng.choice(["0.8 0", "-0.6 0", "0 0.9", "0 -0.7"])
            yield f"pad {pad} for {hold * 2}ms"
        yield f"wait {rng.choice([55, 100, 140, 230, 400, 630, 1200])}ms"


def checkpoint(rpc, log):
    offset = log.stat().st_size
    if not rpc.save_state(0):
        raise RuntimeError("state rejected")
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        with log.open("rb") as src:
            src.seek(offset)
            if b"Save completed" in src.read():
                return
        time.sleep(.1)
    raise TimeoutError("state not confirmed")


def monkey(args, ctx, clock, syms):
    rpc, proc, _, log = ctx
    start = changed = clock.ticks()
    next_shot = 0
    last = None
    with log.open("r", encoding="utf-8", errors="replace") as src:
        for line in gestures(args.seed):
            if not proc.alive() or FATAL.search(src.read()):
                raise RuntimeError("guest exception or exit")
            now = clock.ticks()
            elapsed = (now - start) / HZ
            if elapsed >= next_shot:
                yield f"shot minute-{next_shot // 60:02d}"
                if elapsed < args.minutes * 60:
                    yield "checkpoint"
                next_shot += 60
            if elapsed >= args.minutes * 60:
                yield "shot end"
                return
            # Drawing can sleep indefinitely; only the main-loop heartbeat is required.
            heartbeat = look(rpc, syms).get("heartbeat")
            if heartbeat is not None:
                if heartbeat != last:
                    changed, last = now, heartbeat
                elif now - changed > 8 * HZ:
                    raise TimeoutError("main-loop heartbeat stopped for 8 guest seconds")
            yield line
