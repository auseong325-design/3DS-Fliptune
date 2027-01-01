"""Azahar 2127.1 portable copies. Its RPC listener has one fixed port; in the copies b and c that number was changed in the
program (one byte at 0x63225b), so three runs have room beside each other."""
from contextlib import contextmanager
import importlib.util
import msvcrt
import os
from pathlib import Path
import re
import shutil
import struct
import time
import subprocess
import sys
import wave

from private import Private, owners

ROOT = Path(__file__).resolve().parents[2]
POOL = (ROOT.parent.parent if ROOT.parent.name == "w" else ROOT.parent) / "emu"
PORTS = dict(a=45987, b=45988, c=45989)
# The console's own languages: its number for each, and a region that has it
TONGUES = {"ja": (0, 0), "en": (1, 1), "fr": (2, 2), "de": (3, 2), "it": (4, 2), "es": (5, 2), "zh-Hans": (6, 4), "ko": (7, 5),
           "nl": (8, 2), "pt": (9, 2), "ru": (10, 2), "zh-Hant": (11, 6)}
# By the console's own number (CFG_SystemModel in libctru)
MODELS = ("3ds", "3dsxl", "new3ds", "2ds", "new3dsxl", "new2dsxl")


def config(raw, sd, new, language, depth, dsp, sees=None, *, nand):
    # A relocated portable copy may still point at the original copy's NAND.
    # Apply the model and language to the very same storage the process reads.
    settings = dict(output_type=1, output_format="matroska", video_encoder="mpeg4",
                    video_encoder_options="", audio_encoder="pcm_s16le",
                    enable_rpc_server=True, instant_debug_log=True,
                    firstStart=False, confirmClose=False, pauseWhenInBackground=False,
                    check_for_update_on_start=False, is_new_3ds=new,
                    region_value=TONGUES[language][1], use_custom_storage=True,
                    nand_directory=nand.resolve().as_posix() + "/",
                    sdmc_directory=sd.as_posix() + "/", resolution_factor=1,
                    filter_mode=False, layout_option=0, screen_gap=0, swap_screen=False,
                    render_3d=1 if depth else 0, factor_3d=depth, swap_eyes_3d=False,
                    enable_audio_stretching=False, audio_emulation=1 if dsp else 0, enable_realtime_audio=False, volume=1)
    if sees:
        # a still picture before every camera, and even noise before the microphone; never those of this PC
        settings |= {"input_type": 2}
        for eye in ("outer_right", "outer_left", "inner"):
            settings |= {f"camera_{eye}_name": "image", f"camera_{eye}_config": sees.resolve().as_posix()}
    text = raw.decode("utf-8")
    for key, value in settings.items():
        for suffix, v in [(r"\default", "false"), ("", str(value).lower() if isinstance(value, bool) else str(value))]:
            pattern = "^" + re.escape(key + suffix) + "=.*$"
            text, n = re.subn(pattern, lambda _: key + suffix + "=" + v, text, flags=re.M)
            if n != 1:
                raise ValueError(f"unexpected Azahar config: {key}{suffix}")
    return text.encode("utf-8")


def localize(data, language, model=None):
    """The console's settings with another language, and with the number of another model of the family"""
    buf, want = bytearray(data), {0xa0002: TONGUES[language][0]} | ({} if model is None else {0xf0004: MODELS.index(model)})
    for i in range(struct.unpack_from("<H", data)[0]):
        pos = 4 + i * 12
        key, _, size, _ = struct.unpack_from("<IIHH", data, pos)
        if key in want and size <= 4:
            buf[pos + 4] = want.pop(key)
    if want:
        raise ValueError(f"CFG block missing: {', '.join(map(hex, want))}")
    return buf


def connect(folder, proc):
    port = PORTS[folder.name]
    spec = importlib.util.spec_from_file_location("azahar", folder / "scripting/AzaharRPC.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    rpc = module.AzaharRPC(port=port, timeout=.4, retries=1)
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline and proc.alive():
        if owners(port) == {proc.info.pid}:
            try:
                games = rpc.process_list()
                if len(games) == 1:
                    rpc.set_process(next(iter(games)))
                    # A busy computer can leave the emulator without a turn for seconds; that is no reason to give the run up.
                    rpc.timeout, rpc.retries = 1, 14
                    return rpc
            except OSError:
                pass
        time.sleep(.1)
    raise TimeoutError("Azahar startup / RPC failed")


def wsl(path):
    p = path.resolve()
    if p.drive.lower() != "c:":
        raise ValueError("expected a local C: path")
    return "/mnt/" + p.drive[0].lower() + p.as_posix()[2:]


def install(folder, cia, sd):
    """Puts a .cia on the card that is only there for this run, as an installer on the console does, and names what to start."""
    proc = Private(folder / "azahar.exe", cia.resolve(), None, "-i")
    deadline = time.monotonic() + 60
    while proc.alive() and time.monotonic() < deadline:
        time.sleep(.2)
    proc.close(force=True)
    found = list(sd.glob("Nintendo 3DS/*/*/title/00040000/*/content/*.app"))
    if len(found) != 1:
        raise RuntimeError("the emulator has not installed the .cia")
    return found[0]


def record(raw, out):
    if not raw.is_file() or not raw.stat().st_size:
        return False
    with (out / "audio.log").open("wb") as log:
        job = subprocess.run(["wsl.exe", "-e", "ffmpeg", "-nostdin", "-loglevel", "error",
                              "-i", wsl(raw), "-map", "0:a", "-c:a", "copy",
                              wsl(out / "audio.wav")], stderr=log, timeout=80,
                             creationflags=subprocess.CREATE_NO_WINDOW)
    if job.returncode:
        return False
    with wave.open(str(out / "audio.wav"), "rb") as wav:
        if not wav.getnframes():
            (out / "audio.log").write_text("No PCM frames emitted.\n", encoding="utf-8", newline="\n")
    return True


@contextmanager
def scratch(folder):
    # Save states contain absolute SD paths, so the name is always the same. A run that was killed leaves its folder; the
    # lock is ours here, so nobody uses it any more: it is put aside, not reused and not erased.
    work = folder.resolve() / "fliptune-session"
    if work.exists():
        aside = next(p for n in range(1, 1000) if not (p := work.with_name(f"fliptune-left-{n}")).exists())
        work.rename(aside)
        print(f"emu: a run that was cut off lies in {aside}", file=sys.stderr)
    work.mkdir()
    try:
        yield work
    finally:
        if work.resolve() == work and not work.is_junction():
            shutil.rmtree(work)


def listed(card):
    """Every file and folder of a card in WSL, with size and time"""
    raw = subprocess.run(["wsl.exe", "-e", "bash", "-c", 'cd "$HOME/${1#??}" && find . -mindepth 1 -printf "%y\\t%s\\t%T@\\t%P\\0"',
                          "list", card.as_posix()], check=True, timeout=120, stdout=subprocess.PIPE,
                         creationflags=subprocess.CREATE_NO_WINDOW).stdout.decode("utf-8")
    found = {}
    for line in filter(None, raw.split("\0")):
        kind, size, when, name = line.split("\t", 3)
        found[name] = None if kind == "d" else (int(size), int(when.split(".")[0]))
    return found


def bring(card, store):
    if store.exists():
        shutil.rmtree(store)
    store.parent.mkdir(exist_ok=True)
    subprocess.run(["wsl.exe", "-e", "bash", "-c", 'cp -r --preserve=timestamps -- "$HOME/${1#??}" "$2"', "copy",
                    card.as_posix(), wsl(store)], check=True, timeout=900, creationflags=subprocess.CREATE_NO_WINDOW)


def lay(card, sd):
    """Lays out a card for one run. Thousands of small files take a minute through the bridge to WSL, so they come over once,
    and each run gets links to them. The player only ever writes below 3ds/, and those files are copied."""
    want, store = listed(card), POOL / "cards" / card.name

    def whole():
        try:
            for name, what in want.items():
                got = (store / name).stat()
                if what and what != (got.st_size, int(got.st_mtime)):
                    return False
            return sum(len(d) + len(f) for _, d, f in os.walk(store)) == len(want)
        except OSError:
            return False

    with (POOL / "cards.lock").open("a+b") as lock:
        # two runs that begin together must not both bring the card over
        for _ in range(900):
            try:
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                break
            except PermissionError:
                time.sleep(1)
        else:
            raise RuntimeError("somebody has been copying a card for a quarter of an hour")
        if not whole():
            bring(card, store)
        if not whole():
            raise RuntimeError(f"the copy of {card} is not like the original")
    sd.mkdir()
    for name, what in want.items():
        if what is None:
            (sd / name).mkdir(parents=True, exist_ok=True)
        else:
            (sd / name).parent.mkdir(parents=True, exist_ok=True)
            (shutil.copy2 if name.lower().startswith("3ds/") else os.link)(store / name, sd / name)


@contextmanager
def session(app, card, out, load=None, keep=False, **how):
    film, recorded = out / "capture.mkv", False
    try:
        with alone(app, card, out, film, load=load, **how) as run:
            yield run
    finally:
        # the next run has its turn already
        recorded = record(film, out)
        if not keep:
            film.unlink(missing_ok=True)
    if not recorded and not load:
        raise RuntimeError("PCM recording missing, see audio.log")


@contextmanager
def turn(copy):
    """The first copy nobody works with, or the one that is asked for"""
    for name in copy or "abc":
        with (POOL / name / "fliptune.lock").open("a+b") as lock:
            try:
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            except PermissionError:
                continue
            if owners(PORTS[name]):
                raise RuntimeError(f"UDP {PORTS[name]} already occupied")
            yield POOL / name
            return
    raise PermissionError("Permission denied: others are using the emulators, try again in a minute")


@contextmanager
def alone(app, card, out, film, copy=None, new=False, language="ko", depth=0, load=None, dsp=False, sees=None, after=None, model=None):
    with turn(copy) as folder:
        with started(folder, app, card, out, film, new, language, depth, load, dsp, sees, after, model) as run:
            yield run


@contextmanager
def started(folder, app, card, out, film, new, language, depth, load, dsp, sees, after, model):
    user = folder / "user"
    ini = user / "config/qt-config.ini"
    cfg = next((user / "nand/data").glob("*/sysdata/00010017/00000000/config"))
    log = user / "log/azahar_log.txt"
    if card.resolve() in (folder.resolve(), *folder.resolve().parents):
        raise ValueError("card cannot contain the emulator")
    with scratch(folder) as tmp:
        sd, raw = Path(tmp) / "sd", Path(tmp) / "capture.mkv"
        if card.as_posix().startswith(("~/ctr/card", "~/ctr/real/")):
            lay(card, sd)
        else:
            shutil.copytree(card, sd)
        if after:
            (sd / "3ds/Fliptune").mkdir(parents=True, exist_ok=True)
            shutil.copyfile(after / "plain.txt", sd / "3ds/Fliptune/plain.txt")
        # Azahar names a state after the title; a .3dsx has none.
        title = "000400000FBEA700" if app.suffix.lower() == ".cia" else "0" * 16
        slot = user / f"states/{title}.00.cst"
        backup = Path(tmp) / "old.cst"
        if slot.exists():
            shutil.copy2(slot, backup)
        original, nand = ini.read_bytes(), cfg.read_bytes()
        proc = rpc = None
        try:
            ini.write_bytes(config(original, sd, new, language, depth, dsp, sees, nand=user / "nand"))
            cfg.write_bytes(localize(nand, language, model))
            if load:
                saved = load.parent / "saved"
                if saved.is_dir():
                    shutil.copytree(saved, sd / "3ds/Fliptune", dirs_exist_ok=True)
                slot.parent.mkdir(exist_ok=True)
                shutil.copyfile(load, slot)
            start = install(folder, app, sd) if app.suffix.lower() == ".cia" else app.resolve()
            proc = Private(folder / "azahar.exe", start, None if load else raw)
            rpc = connect(folder, proc)
            if load:
                time.sleep(1)
                if not rpc.load_state(0):
                    raise RuntimeError("state load rejected")
                rpc.socket.close()
                deadline = time.monotonic() + 12
                while proc.alive() and time.monotonic() < deadline:
                    if b"Load completed" in log.read_bytes():
                        break
                    time.sleep(.1)
                else:
                    raise RuntimeError("state load not confirmed")
                rpc = connect(folder, proc)
            yield rpc, proc, sd, log
        finally:
            if rpc:
                rpc.socket.close()
            if proc:
                proc.close()
            ini.write_bytes(original)
            cfg.write_bytes(nand)
            if proc and log.exists():
                shutil.copyfile(log, out / "azahar.log")
            if slot.exists() and (not backup.exists() or
                                  slot.stat().st_mtime_ns != backup.stat().st_mtime_ns):
                # A replay only borrowed the supplied state.
                if load and slot.stat().st_size == load.stat().st_size:
                    slot.replace(tmp / "loaded.cst")
                else:
                    slot.replace(out / "checkpoint.cst")
            if backup.exists():
                backup.replace(slot)
            for name in ("trouble.log", "measured.log", "chip.bin", "plain.txt"):
                if (sd / "3ds/Fliptune" / name).is_file():
                    shutil.copyfile(sd / "3ds/Fliptune" / name, out / name)
            if raw.is_file():
                raw.replace(film)
