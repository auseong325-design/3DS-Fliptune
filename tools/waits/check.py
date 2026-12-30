#!/usr/bin/env python3
"""Every wait in the finished program is known, or the build stops.
    python3 tools/waits/check.py            our sources
    python3 tools/waits/check.py app.elf    everything that was linked together
Emulators answer always and at once. On a console somebody may never answer (the graphics processor can stall), and the
thread that waits for him takes HOME and POWER with it. So this looks for all calls of functions that wait as long as it takes,
also those inside libctru, citro3d and OpenDSP. KNOWN says for each caller who ends the wait, SERVICES who answers our orders, and
LOOPS is about our own sources: loops that look again until somebody else has done something. Whoever adds one either gives it an
end or answers that question, here and in chapter 14 of docs/HARDWARE.md. What it cannot see is a loop that neither sleeps nor has
the look in its head."""
import pathlib, re, subprocess, sys

BELOW = "its callers are looked at instead"
SHORT = "a lock that is held for a few lines, and nobody sleeps inside"
NAP = "whoever holds it may wait for the DSP: 0.1 s in the thread of NDSP, 0.2 s in opendsp_request"
KNOWN = {
    "svcWaitSynchronization": {
        "ndspExit": "the handle of the NDSP thread, which checks the stop request every 0.1 s",
        "sys_thread_over": "has a time", "colour": "0.1 s", "eye_shoot": "0.15 s for each of the pictures it lets go by", "ndspInitialize": "2 s", "ndspThreadMain": "0.1 s, round and round",
        "aptExit": "3 s", "aptSendCommand": "the lock of APT, which every program holds for one order",
        "gspEventThreadMain": "rests until the screens or the picture chip have something to tell; gspExit wakes it", "threadJoin": BELOW},
    "svcWaitSynchronizationN": {
        "wait_for": "has a time", "csndAddCmd": "the lock of the sound process, which holds it for one list",
        "aptEventHandler": "rests until the system has something to tell; aptExit wakes it"},
    "svcArbitrateAddress": {"LightEvent_WaitTimeout": "has a time"},
    "syncArbitrateAddress": {"gspEventThreadMain": "only wakes others", "gspWaitForAnyEvent": BELOW},
    "svcArbitrateAddressNoTimeout": {n: BELOW for n in (
        "LightEvent_Clear", "LightEvent_Signal", "LightEvent_Wait", "LightLock_Lock", "LightLock_Unlock", "RecursiveLock_Unlock", "syncArbitrateAddress")},
    "LightEvent_Wait": {
        "begin": "the creator signals after copying the handle, without waiting for the child",
        "aptHandleSleep": "the console sleeps", "aptReceiveParameter": "HOME or another program has the screens",
        "gspWaitForEvent": BELOW},
    "threadJoin": {
        "aptExit": "that thread has just been woken to end", "gspExit": "that thread has just been woken to end",
        "opendsp_codec_events_stop": "that thread is never begun here"},
    "gspWaitForEvent": {"__wrap_gspWaitForEvent": "not for the beat of the screens, and nobody asks for another one"},
    "gspWaitForAnyEvent": {
        "gxCmdQueueWait": "not with a time of 0, and __wrap_gxCmdQueueWait gives it no other",
        "C3D_FrameBegin": "only with C3D_FRAME_SYNCDRAW, which nobody gives"},
    "gxCmdQueueWait": {
        "__wrap_gxCmdQueueWait": "asks with a time of 0, ten thousand times", "gfx_back": "the same, once"},
    "csndExecCmds": {"csnd_start": "called without waiting", "csnd_close": "called without waiting", "csnd_runs": "called without waiting", "run_commands": "called without waiting"},
    "aptJumpToHomeMenu": {"aptMainLoop": "HOME is open"},
    "aptLaunchLibraryApplet": {"errorDisp": BELOW},
    "errorDisp": {"sys_say": "until somebody presses A; only when the program cannot begin"},
    "LightLock_Lock": {n: SHORT for n in (
        "LightEvent_Clear", "LightEvent_Signal", "RecursiveLock_Lock", "__syscall_lock_acquire", "gxCmdQueueAdd", "gxCmdQueueInterrupt", "gxCmdQueueRun", "gxCmdQueueStop", "ndspChnReset",
        "ndspChnSetInterp", "ndspChnSetMix", "ndspChnSetRate", "ndspChnSetFormat", "ndspChnWaveBufAdd", "ndspChnWaveBufClear",
        "ndspSetClippingMode", "ndspSetMasterVol", "ndspSetOutputMode", "ndspUpdateMaster",
        "ndspiReadChnState", "ndspiUpdateChn")} | {n: NAP for n in (
        "aac_backend_close", "aac_backend_release_idle", "ndspFinalize", "ndspInitialize", "ndspThreadMain", "opendspGetCapabilities",
        "opendsp_aac_release", "opendsp_request")},
    "RecursiveLock_Lock": {"__syscall_lock_acquire_recursive": SHORT},
    # Whoever sleeps mostly does it to look again, so this finds the waits that are loops.
    "svcSleepThread": {
        "sys_loop": "2 s, a sleep that is played in the careful program", "go_away": "the same",
        "asked": "a card that never answers, played in the careful program",
        "sys_pause": "its callers count or look at the clock", "enter": "the lock of the memory: lends its rank to whoever holds it",
        "__wrap_gxCmdQueueWait": "counts to its end", "ndspFinalize": "0.5 s",
        "ndspInitialize": "0.5 s", "ndspThreadMain": "once, then it looks whether it shall end",
        "opendsp_mailbox_wait": "0.2 s, opendsp_request has the clock", "opendsp_request": "0.2 s",
        "mvdstdOpen": "0.2 s, for the session before to be over", "mvdstdFinish": "0.2 s", "ftv_y2r_open": "0.2 s",
        "ftv_nap": "its callers count or look at the clock",
        "power_hook": "until a piece of AAC or MP3 is back from the DSP; we never give it one",
        "aptEventHandler": "the main thread has not yet taken what came before",
        "aptScreenTransfer": "HOME and errorDisp: until the system's menu is there, as in every program"},
}
# An order to a service waits for the answer, without an end and without a way back. A new service is a new somebody: does it answer
# while HOME is open, the lid is closed, the card is out, another program has it? Who asks it is in the table of chapter 14.
SERVICES = {
    ("APT", "apt", "srv", "GSPGPU", "gsp"): "every program lives with these",
    ("HIDUSER", "hid", "irrst", "PTMU", "PTMSYSM", "CFGU", "GSPLCD"): "asked by the main thread; the checks that ran on both consoles asked the same services",
    ("sys_lit",): "one GetPowerState query on the same gsp::Lcd session as the backlight calls",
    ("FS", "fs"): "the card: Feeder and Worker, and the main thread before the first picture",
    ("DSP_", "dsp", "CSND", "csnd"): "Voice and the thread of NDSP; the main thread at HOME and sleep",
    ("CAMU", "cam", "Y2RU", "y2r"): "the thread of the cameras, or of the film",
    ("MVDSTD", "mvd"): "the thread of the film, on the New ones",
    ("MICU", "mic"): "Main, while a page listens or a connected remote is explicitly enabled",
    ("CDCCHK_ReadRegisters2", "CDCCHK_WriteRegisters2"): "Main, one byte at a time for the opted-in inline switch. No wait for a button or service slot",
    ("uds", "NDMU_"): "near.c, worker only, no event waits. Disabled until HOME and NDM release are verified on hardware",
    ("ACU_", "SOCU_", "soc", "sslc", "SSLC", "fcntl", "poll", "connect", "socket", "bind", "getsockopt", "getpeername", "recvfrom", "sendto"): "PC page on Worker only: status queries, nonblocking sockets and zero-time polls",
}
# In our own sources, by file and function
CLOCK, PC = "looks at the clock", "only on the PC"
LOOPS = {
    "app/csrc/card.c": {"asked": "a card that never answers, played in the careful program"},
    "app/csrc/eye.c": {"at_rest": "0.15 s", "comes_to_rest": "a time, 1.5 s at most", "pass": "two pictures, 0.23 s each at most", "colour": "0.05 s", "eye_take": "the other side changes it once for each picture"},
    "app/csrc/gfx.c": {"__wrap_gxCmdQueueWait": "ten thousand looks"},
    "app/csrc/out.c": {"dsp_waiting": "a frame of the DSP takes 4.9 ms, one look less than 0.1", "dsp_empty": "0.06 s",
                       "run_commands": "0.1 s", "stop": "ten looks"},
    "app/csrc/sys.c": {"go_away": "2 s, only in the careful program", "sys_vblank": "once", "sys_pause": BELOW,
                       "enter": "whoever holds it gets our rank"},
    "app/src/crew.rs": {"may_hang": "only in the careful program", "slower": "the same", "round": "at most one timed wait per step", "give_way": "once"},
    "app/src/eye.rs": {"hand_out": "the main thread holds it for a moment, or wants no camera any more", "look": "2 s"},
    "app/src/film.rs": {"run": "the life of a thread", "close": "0.1 s"},
    "codec/video/mvd.c": {"ftv_nap": BELOW, "whole": "ten looks", "tell": "0.05 s", "render": "0.05 s"},
    "codec/video/y2r.c": {"ftv_y2r_open": "0.2 s, for the film before to have closed it"},
    "app/src/os.rs": {"note": "twenty looks", "pause": "one nap of 4 ms, its callers count what they unpack"},
    "app/src/out.rs": {"wait_for_dsp": "NDSP wake or cancel; checks for shutdown every 100 ms", "wait_shut": CLOCK, "farewell": CLOCK, "play": "the main thread answers, or closes; the others go on"},
    "app/src/sys.rs": {"pause": BELOW, "home_ready": "polls in Lights::both for at most 500 ms or 100 pauses"},
    "app/src/lights.rs": {"both": "half a second"},
    "crates/base/src/files.rs": {"lock": PC},
    "crates/engine/src/shared.rs": {"read": "the writer goes before all readers, and writes four words"},
    "crates/video/src/reel.rs": {"tell": "the main thread, which goes before it, holds it for a moment"},
    "crates/table/src/mix/keep.rs": {"slot": "the worker waits for the main thread, which goes before it and only looks"},
    "crates/table/src/reader/find.rs": {"tell": "the same"},
    "crates/table/src/reader/open.rs": {"with": "the same; the page itself uses at_desk, which does not wait"},
    "crates/table/src/top/lists.rs": {"slot": "the same"},
    "crates/table/src/texts.rs": {"with": "only the worker: the page goes before it and only looks"},
    "crates/table/src/work.rs": {"hand_in": "the worker waits for the main thread, which goes before it and only looks", "slot": "the same"},
}
# Nobody calls these now.
KNOWN |= {n: {} for n in ("LightSemaphore_Acquire", "CondVar_Wait", "hidWaitForEvent", "irrstWaitForEvent", "C3D_FrameSync", "aptLaunchSystemApplet")}

BRANCH = re.compile(r"\tb(?:l|lx)?(?:eq|ne|cc|cs|mi|pl|vs|vc|lt|gt|le|ge|hi|ls)?\t[0-9a-f]+ <([^+>]+)>")
def calls(lines):
    """(caller, callee) of all branches from one function into another, without what the compiler hangs on the names of copies"""
    plain = lambda name: re.sub(r"\.(constprop|part|isra|cold)\b.*", "", name)
    here = ""
    for line in lines:
        if m := re.match(r"[0-9a-f]+ <(.+)>:$", line):
            here = plain(m[1])
        elif (m := BRANCH.search(line)) and plain(m[1]) != here:
            yield here, plain(m[1])

def unknown(pairs):
    served = tuple(p for names in SERVICES for p in names)
    return sorted({(by, wait) for by, wait in pairs if wait in KNOWN and by not in KNOWN[wait]
                   or wait == "svcSendSyncRequest" and not by.startswith(served)})

AGAIN = re.compile(r"\bsys_pause\(|\bftv_nap\(|\bsys::pause\(|(?<![\w:.])pause\(\d|\bspin_loop\(|\bsvcSleepThread\(|compare_exchange_weak"
                   r"|\bwhile\b.*(?:\.load\(|[tT]ick\(|\bwant\(|Count\()")
RUST, C = re.compile(r"\s*(?:pub(?:\(.*?\))? )?(?:(?:const|unsafe|async) )*fn (\w+)"), re.compile(r"(?!typedef|#)[A-Za-z_].*?\b(\w+)\(")
def looks(text, rust):
    """The functions of one source that look again and again, without its tests"""
    here, found = "", set()
    text = re.split(r"#\[cfg\(test\)\]\n(?:pub(?:\(crate\))? )?mod ", re.sub(r"/\*.*?\*/|//[^\n]*|__attribute__\(\(.*?\)\)", "", text, flags=re.S))[0]
    for line in text.splitlines():
        if m := (RUST if rust else C).match(line):
            here, line = m[1], line[m.end():]
        if AGAIN.search(line):
            found.add(here)
    return found

def ours(root):
    files = [*root.glob("app/csrc/*.c"), *root.glob("codec/video/*.c"), *root.glob("app/src/*.rs"), *root.glob("crates/*/src/**/*.rs"), *root.glob("link/*.c"), root / "link/dial.h"]
    for f in sorted(files):
        name = f.relative_to(root).as_posix()
        if "/tests" not in name and not name.endswith("test.c"):
            for by in sorted(looks(f.read_text(encoding="utf-8"), f.suffix == ".rs") - set(LOOPS.get(name, ()))):
                yield name, by

    # srvSetBlockingPolicy(true) does not cover a missing service (Luma SM services.c:178-190).
    text = (root / "link/ctr.c").read_text(encoding="utf-8")
    for call, services in [("acInit", ("ac:i", "ac:u")), ("socInit", ("soc:U",)), ("sslcInit", ("ssl:C",))]:
        for match in re.finditer(r"\b" + call + r"\s*\(", text):
            before = text[text.rfind("\n}", 0, match.start()):match.start()]
            if not all(f'sys_offered("{s}")' in before for s in services) or "srvSetBlockingPolicy(true)" not in before:
                yield "link/ctr.c", f"{call} without checking registration and capacity"
    if "acWaitInternetConnection(" in text:
        yield "link/ctr.c", "acWaitInternetConnection"

if __name__ == "__main__":
    if len(sys.argv) > 1:
        p = subprocess.run(["arm-none-eabi-objdump", "-d", "--no-show-raw-insn", sys.argv[1]], capture_output=True, text=True, check=True)
        bad = [f"{by} calls {wait}, which may wait for ever" for by, wait in unknown(calls(p.stdout.splitlines()))]
    else:
        bad = [f"{name}: {by} looks again and again" for name, by in ours(pathlib.Path(__file__).resolve().parents[2])]
    for line in bad:
        print(f"{line}: who ends it? (tools/waits/check.py)", file=sys.stderr)
    sys.exit(bool(bad))
