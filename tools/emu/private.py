"""Run only our Azahar on an invisible Windows desktop; never switch desktops."""
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import socket
import subprocess
import time
import uuid

kernel = c.WinDLL("kernel32", use_last_error=True)
user = c.WinDLL("user32", use_last_error=True)


def api(lib, name, ret, *args):
    f = getattr(lib, name)
    f.restype, f.argtypes = ret, args
    return f


P, D, S = c.c_void_p, w.DWORD, w.LPWSTR
close = api(kernel, "CloseHandle", D, P)
create_desktop = api(user, "CreateDesktopW", P, S, P, P, D, D, P)
close_desktop = api(user, "CloseDesktop", D, P)
make_job = api(kernel, "CreateJobObjectW", P, P, S)
set_job = api(kernel, "SetInformationJobObject", D, P, D, P, D)
assign = api(kernel, "AssignProcessToJobObject", D, P, P)
create = api(kernel, "CreateProcessW", D, S, S, P, P, D, D, P, S, P, P)
resume = api(kernel, "ResumeThread", D, P)
wait = api(kernel, "WaitForSingleObject", D, P, D)
terminate = api(kernel, "TerminateProcess", D, P, D)
windows = api(user, "EnumDesktopWindows", D, P, P, P)
pid_of = api(user, "GetWindowThreadProcessId", D, P, P)
post = api(user, "PostMessageW", D, P, D, P, P)
udp_table = api(c.WinDLL("iphlpapi"), "GetExtendedUdpTable", D, P, P, D, D, D, D)


class Startup(c.Structure):
    _fields_ = [("size", D), ("reserved", P), ("desktop", S), ("title", P),
                ("coords", D * 7), ("flags", D), ("show", w.WORD),
                ("size2", w.WORD), ("reserved2", P), ("handles", P * 3)]


class Info(c.Structure):
    _fields_ = [("process", P), ("thread", P), ("pid", D), ("tid", D)]


def check(ok):
    if not ok:
        raise c.WinError(c.get_last_error())
    return ok


def owners(port):
    size = D()
    for _ in range(4):
        buf = c.create_string_buffer(size.value)
        code = udp_table(buf, c.byref(size), 0, socket.AF_INET, 1, 0)
        if code == 0:
            rows = (D * (size.value // 4)).from_buffer(buf)
            return {rows[i + 2] for i in range(1, 1 + 3 * rows[0], 3)
                    if socket.ntohs(rows[i + 1] & 65535) == port}
        if code != 122:
            raise c.WinError(code)
    raise OSError("UDP table keeps changing")


class Private:
    def __init__(self, exe, app, raw, *options):
        self.info = Info()
        self.job = self.desktop = None
        name = "fliptune-" + uuid.uuid4().hex
        try:
            self.desktop = check(create_desktop(name, None, None, 0, 0x1ff, None))
            self.job = check(make_job(None, None))
            # JOBOBJECT_EXTENDED_LIMIT_INFORMATION on Win64. Kill on last handle close.
            limits = (D * 36)()
            limits[4] = 0x2000
            check(set_job(self.job, 9, limits, c.sizeof(limits)))
            env = dict(os.environ, SDL_AUDIODRIVER="dummy",
                       QT_QPA_PLATFORM="windows")
            block = c.create_unicode_buffer("\0".join(f"{k}={env[k]}" for k in sorted(env)) + "\0")
            dump = ["--dump-video", str(raw)] if raw else []
            cmd = c.create_unicode_buffer(subprocess.list2cmdline([str(exe), *dump, *options, str(app)]))
            si = Startup(size=c.sizeof(Startup), desktop=name)
            check(create(str(exe), cmd, None, None, 0, 0x08000404, block,
                         str(Path(exe).parent), c.byref(si), c.byref(self.info)))
            check(assign(self.job, self.info.process))
            check(resume(self.info.thread) != 0xffffffff)
        except BaseException:
            self.close(force=True)
            raise

    def alive(self):
        return wait(self.info.process, 0) == 258

    def close(self, force=False):
        if self.info.process and self.alive():
            @c.WINFUNCTYPE(w.BOOL, P, P)
            def request(hwnd, _):
                pid = D()
                pid_of(hwnd, c.byref(pid))
                if pid.value == self.info.pid:
                    if stopping:
                        # F5 on our private desktop lets Qt flush the movie before exit.
                        post(hwnd, 0x100, 0x74, 0x3f0001)
                        post(hwnd, 0x101, 0x74, 0xc03f0001)
                    else:
                        post(hwnd, 0x10, None, None)
                return True

            if not force:
                stopping = True
                windows(self.desktop, request, None)
                time.sleep(.8)
                stopping = False
                windows(self.desktop, request, None)
            if force or wait(self.info.process, 3500) == 258:
                terminate(self.info.process, 1)
                wait(self.info.process, 1500)
        for handle in (self.info.thread, self.info.process, self.job):
            if handle:
                close(handle)
        if self.desktop:
            close_desktop(self.desktop)
