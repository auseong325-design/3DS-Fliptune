"""Drive the 3DS binary with the desk script vocabulary."""
import argparse
from collections import deque
import hashlib
import json
import math
from pathlib import Path
import re
import sys
import shutil
import subprocess
import time

import soak

from observe import Clock, FPS, HZ, fields, look, shot, symbols


def duration(value):
    m = re.fullmatch(r"(\d+(?:\.\d+)?)(ms|s|f)", value)
    if not m:
        raise ValueError(f"bad time: {value}")
    n = float(m[1]) * {"ms": FPS / 1000, "s": FPS, "f": 1}[m[2]]
    if not 0 <= n <= 3600 * FPS:
        raise ValueError("time out of range")
    return round(n) if m[2] == "f" else math.ceil(n)


def action(words):
    op, *args = words
    hold = duration("60ms")
    if len(args) >= 2 and args[-2] == "for":
        hold = duration(args[-1])
        args = args[:-2]
    if op == "touch" and len(args) == 2:
        x, y = map(int, args)
        if 0 <= x < 320 and 0 <= y < 240:
            return hold, dict(touch=(x, y))
    if op == "pad" and len(args) == 2:
        xy = list(map(float, args))
        if all(-1 <= v <= 1 for v in xy):
            return hold, dict(circle_pad=tuple(round(v * 154) for v in xy))
    if op == "press" and len(args) == 1:
        return hold, dict(buttons=args[0].upper().split("+"))
    if op in ("home", "back") and not args:
        return hold, dict(home=True)
    raise ValueError("unsupported input: " + " ".join(words))


def way(words):
    """The places of the pen, one for each frame: `stroke 60 80 200 90 120 150 for 500ms`"""
    hold, words = (duration(words[-1]), words[:-2]) if len(words) > 2 and words[-2] == "for" else (30, words)
    at = [tuple(map(int, words[i:i + 2])) for i in range(0, len(words), 2)]
    if len(at) < 2 or not all(len(p) == 2 and 0 <= p[0] < 320 and 0 <= p[1] < 240 for p in at):
        raise ValueError("a stroke has two places or more on the lower screen")
    for n in range(hold + 1):
        leg, part = divmod(n * (len(at) - 1) / hold, 1)
        a, b = at[int(leg)], at[min(int(leg) + 1, len(at) - 1)]
        yield tuple(round(p + (q - p) * part) for p, q in zip(a, b))


# Written into the memory of an app built with checks (`ft_poke` in app/csrc/sys.c): word, and 1 for no, 2 for yes
POKES = {("lid", "open"): (0, 1), ("lid", "close"): (0, 2), ("plug", "out"): (1, 1), ("plug", "in"): (1, 2)}
POKES |= {("battery", str(n)): (2, n + 1) for n in range(6)} | {("charging", str(n)): (2, n + 9) for n in range(6)}
POKES |= {("volume", str(n)): (3, n + 1) for n in range(64)} | {("slider", str(n)): (4, n + 1) for n in range(101)}
POKES |= {("remote", event): (5, n) for n, event in enumerate(("real", "up", "down", "missing"))}
# Simulator in app/csrc/sys.c, opt-in and absent from the normal build.
POKES |= {("lcd", cmd): (0, i) for cmd, i in (("model", 1), ("miss", 2), ("stuck", 4))}
STATE_FIELDS = {"away": "ft_away:u32", "exposures": "ft_exposures:u32",
                "lcd": "ft_lcd+4:u32", "lost_wakes": "ft_lcd+8:u32", "full_wakes": "ft_lcd+12:u32"}
# `ft_wish` in app/src/look.rs: what a page might want
WISHES = {("camera", w): i + 1 for i, w in enumerate(("off", "outer", "both", "inner"))}
WISHES |= {("photograph", "grey"): 5, ("photograph", "picture"): 6, ("microphone", "off"): 7, ("microphone", "on"): 8}
WISHES |= {("chip", "late"): 9, ("chip", "stops"): 10, ("chip", "comes"): 19}
WISHES |= {("hang", w): n for w, n in (("decoder", 11), ("reader", 12), ("screens", 13), ("sound", 16), ("worker", 17), ("card", 18))}
WISHES |= {("card", "full"): 20, ("card", "out"): 21, ("card", "in"): 22, ("camera", "refuses"): 23, ("camera", "obeys"): 24}
WISHES |= {("headset", "off"): 25, ("headset", "on"): 26, ("autopause", "off"): 27, ("autopause", "on"): 28}
WISHES |= {("sound", "late", str(n)): 100 + n for n in range(1, 301)}  # ms by which its thread comes too late, once
WISHES |= {("slower", w, str(n)): at + n for w, at in (("pictures", 500), ("decoder", 600)) for n in range(100)}  # ms
WISHES |= {("away", "home"): 14, ("away", "asleep"): 15}  # two seconds each; "close" within them is "close" in the HOME menu
ORDER_TO_CLOSE = 1 << 9  # FLAG_ORDERTOCLOSE of libctru's apt.c: what "close" in the HOME menu does


def poke(rpc, syms, words):
    name = "aptFlags" if words == ("close",) else "ft_wish" if words in WISHES else "ft_poke"
    if words[0] == "lcd":
        name = "ft_lcd"
    if name not in syms:
        raise ValueError(f"no {name} in the ELF; this needs an app built with ./build-app.sh careful")
    addr = syms[name][0]
    if words == ("close",):
        value = fields(rpc, syms, ["aptFlags:u32"])["aptFlags"] | ORDER_TO_CLOSE
    elif words in WISHES:
        value = WISHES[words]
    else:
        place, value = POKES[words]
        if 4 * (place + 1) > syms[name][1]:
            raise ValueError(f"{name} in this ELF predates {words[0]}")
        addr += 4 * place
    rpc.write_memory(addr, value.to_bytes(4, "little"))


def ended(rpc, proc):
    """Seconds until the app has gone; Azahar goes with it."""
    start = time.monotonic()
    while time.monotonic() - start < 15:
        try:
            if not proc.alive() or not rpc.process_list():
                return round(time.monotonic() - start, 2)
        except OSError:
            return round(time.monotonic() - start, 2)
        time.sleep(.05)
    raise RuntimeError("the app did not end within 15 s")


def expect(values, args):
    if args == ["playing"]:
        args = ["playing", "1"]
    elif args in (["paused"], ["stopped"]):
        args = ["playing", "0"]
    if len(args) < 2 or args[0] not in values:
        raise ValueError("cannot check this expectation without matching ft_look fields")
    if str(values[args[0]]) != " ".join(args[1:]):
        raise AssertionError(f"expected {' '.join(args)}, got {values[args[0]]}")


def state(rpc, syms, key):
    if key in STATE_FIELDS:
        field = STATE_FIELDS[key]
        return {key: fields(rpc, syms, [field])[field.split(":")[0]]}
    return look(rpc, syms)


def until(rpc, syms, clock, limit, words):
    key, *args = words
    frames = duration(limit)
    deadline = clock.ticks() + round(frames * HZ / FPS)
    if args == ["changes"]:
        before = state(rpc, syms, key)[key]
    for frame in range(frames + 1):
        values = state(rpc, syms, key)
        try:
            if args == ["changes"]:
                if values[key] == before:
                    raise AssertionError(f"{key} stayed at {before}")
            elif key == "position_ms" and len(args) == 1 and (args[0] == "start" or args[0].startswith(("+", "-"))):
                if args[0] == "start":
                    if values[key] >= 3000:
                        raise AssertionError(f"still at {values[key]} ms")
                else:
                    if not hasattr(clock, "mark_ms"):
                        raise ValueError("a relative position needs a mark")
                    target = clock.mark_ms + int(args[0])
                    if values[key] < target:
                        raise AssertionError(f"expected {target} ms, got {values[key]}")
            else:
                expect(values, words)
            return
        except AssertionError as e:
            if frame == frames or clock.ticks() >= deadline:
                raise TimeoutError(f"after {limit}: {e}") from e
        clock.wait(1)


def ground(words):
    xyz = [float(w) for w in words]
    if len(xyz) != 3 or not all(abs(v) <= 1 for v in xyz) or not any(xyz):
        raise ValueError("expected ground x y z, nonzero direction with components in -1..1")
    r = math.hypot(*xyz)
    return sum((round(v / r * 511) & 1023) << (10 * k) for k, v in enumerate(xyz))


def perform(args, rpc, syms, clock, line):
    op, *words = line.split()
    if op == "wait" and len(words) == 1:
        clock.wait(duration(words[0]))
    elif op == "shot" and len(words) == 1:
        shot(rpc, args.depth, args.out, words[0])
    elif op == "expect" and len(words) >= 3 and words[-2] == "within":
        until(rpc, syms, clock, words[-1], words[:-2])
    elif op == "expect" and words:
        expect(state(rpc, syms, words[0]), words)
    elif op == "mark" and not words:
        clock.mark_ms = look(rpc, syms)["position_ms"]
        return {"mark_ms": clock.mark_ms}
    elif op == "look":
        values = fields(rpc, syms, words) if words else look(rpc, syms)
        if not values:
            raise ValueError("no ft_look in ELF; specify symbol:type")
        return values
    elif op == "ground":
        if "ft_ground" not in syms:
            raise ValueError("ground needs an app built with ./build-app.sh careful")
        rpc.write_memory(syms["ft_ground"][0], ground(words).to_bytes(4, "little"))
        clock.wait(1)
    elif (op, *words) in POKES or (op, *words) in WISHES:
        poke(rpc, syms, (op, *words))
        for _ in range(60):  # there is room for one word, and the app looks once for each picture
            clock.wait(1)
            if (op, *words) not in WISHES or not fields(rpc, syms, ["ft_wish:u32"])["ft_wish"]:
                break
        else:
            raise TimeoutError(f"the app did not take {line}")
    elif line.startswith("stroke "):
        places = list(way(line.split()[1:]))
        try:
            for at in places:
                rpc.set_input(touch=at)
                clock.wait(1)
        finally:
            rpc.set_input()
        clock.wait(2)
    else:
        hold, inputs = action(line.split())
        try:
            rpc.set_input(**inputs)
            clock.wait(hold)
        finally:
            rpc.set_input()
        clock.wait(2)


def drive(args, ctx, syms):
    rpc, proc, sd, log = ctx
    clock = Clock(rpc, syms)
    if args.command == "monkey":
        lines = soak.monkey(args, ctx, clock, syms)
    elif args.command == "run":
        lines = args.script.read_text(encoding="utf-8-sig").splitlines()
    else:
        lines = ["wait " + args.at, "look " + " ".join(args.fields)]
    start = clock.ticks()
    history = deque(maxlen=200)
    with (args.out / "events.jsonl").open("w", encoding="utf-8", newline="\n") as events:
        try:
            for line in lines:
                line = line.split("#", 1)[0].strip()
                if not line:
                    continue
                if not proc.alive():
                    raise RuntimeError("emulator exited")
                event = dict(frame=round((clock.ticks() - start) * FPS / HZ), input=line)
                print(json.dumps(event, ensure_ascii=False), file=events, flush=True)
                if line == "checkpoint":
                    soak.checkpoint(rpc, log)
                    saved = sd / "3ds/Fliptune"
                    if saved.is_dir():
                        snapshot = args.out / "saved"
                        if snapshot.exists() and snapshot.resolve().parent == args.out.resolve():
                            shutil.rmtree(snapshot)
                        shutil.copytree(saved, snapshot)
                    history.clear()
                    continue
                history.append(line)
                if line == "close":
                    last = look(rpc, syms)
                    poke(rpc, syms, ("close",))
                    print(json.dumps(dict(last=last, closed_after=ended(rpc, proc))), file=events)
                    return
                result = perform(args, rpc, syms, clock, line)
                if result is not None:
                    print(json.dumps(result, ensure_ascii=False))
                    print(json.dumps(result, ensure_ascii=False), file=events)
            print(json.dumps(dict(last=look(rpc, syms), perf=rpc.perf_stats())), file=events)
        except Exception as e:
            print(json.dumps(dict(failure=str(e))), file=events, flush=True)
            if proc.alive() and not isinstance(e, OSError):
                try:
                    shot(rpc, args.depth, args.out, "failure")
                except Exception:
                    pass
            raise
        finally:
            (args.out / "last.txt").write_text("\n".join(history) + "\n", encoding="utf-8",
                                              newline="\n")


def run(args):
    from session import session, wsl
    if args.installed:
        args.app = args.app.with_suffix(".cia")
    if not args.app.is_file() or args.app.suffix.lower() not in (".3dsx", ".cia"):
        raise ValueError("need a .3dsx or a .cia")
    if not args.card.is_dir() and not args.card.as_posix().startswith(("~/ctr/card", "~/ctr/real/")):
        raise ValueError("need a directory, or a card of WSL in ~/ctr/card* or ~/ctr/real")
    if args.command == "monkey" and not 0 < args.minutes <= 30:
        raise ValueError("minutes must be in (0, 30]")
    elf = args.elf or args.app.with_suffix(".elf")
    syms = symbols(elf) if elf.exists() or args.elf else {}
    wsl(args.out)
    if args.out.resolve().is_relative_to(args.card.resolve()):
        raise ValueError("output must be outside the card")
    if args.load:
        prior = args.load.parent / "run.json"
        if prior.is_file():
            old = json.loads(prior.read_text(encoding="utf-8"))
            args.copy = args.copy or old["copy"]
            if old["copy"] != args.copy or old["sha256"] != hashlib.sha256(args.app.read_bytes()).hexdigest():
                raise ValueError("use the same emulator copy and binary for replay")
    args.out.mkdir(parents=True, exist_ok=True)
    if args.after and not (args.after / "plain.txt").is_file():
        raise ValueError("no plain.txt there: the picture chip did not stop in that run")
    if any(args.out.iterdir()):
        raise ValueError("need an empty output folder")
    metadata = dict(vars(args), sha256=hashlib.sha256(args.app.read_bytes()).hexdigest())
    metadata.pop("func")

    def note():
        (args.out / "run.json").write_text(json.dumps(metadata, default=str, indent=2) + "\n",
                                           encoding="utf-8", newline="\n")
    note()
    try:
        with session(args.app, args.card, args.out, copy=args.copy, new=args.new, language=args.lang,
                     depth=args.depth, load=args.load, dsp=args.dsp, sees=args.sees, after=args.after,
                     model=args.model, keep=args.film) as ctx:
            metadata["copy"] = ctx[2].parents[1].name
            note()
            drive(args, ctx, syms)
    finally:
        failed = soak.diagnose(args.out, elf)
    if failed:
        raise RuntimeError("guest exception, see crash.txt")
    print(args.out)


def main():
    from session import MODELS, TONGUES
    # titles come in every script, and the console of a Korean Windows knows only some of them
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    for command in ("run", "look", "monkey"):
        p = sub.add_parser(command)
        if command == "run":
            p.add_argument("script", type=Path)
        elif command == "monkey":
            p.add_argument("--minutes", type=float, default=30)
            p.add_argument("--seed", type=int, default=1)
        else:
            p.add_argument("fields", nargs="*")
            p.add_argument("--at", default="1s")
        p.add_argument("--app", type=Path, default=Path("dist/fliptune.3dsx"))
        p.add_argument("--installed", action="store_true", help="install the .cia beside it and start that")
        p.add_argument("--elf", type=Path)
        p.add_argument("--load", type=Path)
        p.add_argument("--out", type=Path, default=Path("shots/emu"))
        p.add_argument("--card", type=Path, default=Path("~/ctr/card"))
        p.add_argument("--copy", choices=list("abc"), help="this copy of the emulator; otherwise the first that is free")
        p.add_argument("--lang", choices=list(TONGUES), default="ko", help="the language of the console")
        p.add_argument("--depth", type=int, choices=range(101), metavar="0..100", default=0)
        model = p.add_mutually_exclusive_group()
        p.add_argument("--sees", type=Path, help="a picture before the cameras, and noise before the microphone")
        p.add_argument("--after", type=Path, help="the output of a run in which the picture chip stopped: this is the start after it")
        p.add_argument("--film", action="store_true", help="keep every picture of the run as capture.mkv, for tools/emu/film.py")
        p.add_argument("--dsp", action="store_true", help="run the DSP program itself, slowly")
        model.add_argument("--new", action="store_true")
        model.add_argument("--old", dest="new", action="store_false")
        model.add_argument("--model", choices=MODELS, help="what the console says it is: 3ds, 3dsxl and 2ds are old ones")
        p.set_defaults(func=run, new=False)
    from checks import compare, listen
    p = sub.add_parser("compare")
    p.add_argument("desk", type=Path)
    p.add_argument("emu", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--tolerance", type=int, default=0)
    p.set_defaults(func=compare)
    p = sub.add_parser("listen")
    p.add_argument("wav", type=Path)
    p.add_argument("--reference")
    p.add_argument("--manifest", type=Path)
    p.add_argument("--at", type=float, default=0, help="reference start in WAV seconds")
    p.set_defaults(func=listen)
    args = parser.parse_args()
    if getattr(args, "model", None):
        args.new = args.model.startswith("new")
    args.func(args)


if __name__ == "__main__":
    try:
        main()
    except (KeyError, AssertionError, RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
        sys.exit(f"emu: {error}")
