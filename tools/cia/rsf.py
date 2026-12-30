#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Fills in app/app.rsf from the finished program: the kernel calls it makes, the services it opens, the modules behind them.
rsf.py app.rsf app.elf out.rsf"""
import re
import subprocess
import sys

# Every service of the system that a player could want, and the modules without which it does not answer. The PM of the console
# starts what is missing before the program begins; a service whose module is not there would be waited for without end.
SERVICES = {
    "APT:U": "", "cfg:u": "", "fs:USER": "", "gsp::Gpu": "", "gsp::Lcd": "", "hid:USER": "", "ptm:u": "", "ptm:sysm": "",
    "mcu::HWC": "", "csnd:SND": "csnd", "dsp::DSP": "dsp", "mic:u": "mic", "cdc:CHK": "codec", "ndm:u": "ndm", "ldr:ro": "ro",
    "ir:rst": "ir", "ir:u": "ir", "ir:USER": "ir", "cam:u": "camera csnd", "y2r:u": "camera csnd", "qtm:u": "qtm",
    "ac:u": "ac nwm", "nwm::UDS": "nwm", "nwm::EXT": "nwm", "soc:U": "socket ac nwm", "ssl:C": "ssl socket ac nwm",
    "http:C": "http ssl socket ac nwm", "mvd:STD": "mvd", "nfc:u": "nfc", "frd:u": "friends",
}
ALWAYS = "gpio i2c pdn spi mcu ps cfg ptm codec hid gsp"
MODULES = dict(camera=0x16, cfg=0x17, codec=0x18, dsp=0x1A, gpio=0x1B, gsp=0x1C, hid=0x1D, i2c=0x1E, mcu=0x1F, mic=0x20, pdn=0x21,
               ptm=0x22, spi=0x23, ac=0x24, csnd=0x27, http=0x29, ndm=0x2B, nwm=0x2D, socket=0x2E, ssl=0x2F, ps=0x31, friends=0x32,
               ir=0x33, ro=0x37, nfc=0x40, mvd=0x200041, qtm=0x200042)
# libctru asks for these, too, and takes one of the above when they are refused, as they are under the Homebrew Launcher. hb: is
# what that launcher hands over; the installed version finds nothing there and does without.
REFUSED = {"APT:S", "APT:A", "hid:SPVR", "cfg:s", "cfg:i", "ac:i", "nfc:m", "frd:a", "hb:ldr", "hb:ndsp"}
# Everything else that the console has (3dbrew, Services API). The emulator lets every program in, a console does not: whoever begins
# to use one of these has to say above what is behind it.
OTHERS = set("""
fs:LDR fs:REG ps:ps PxiFS0 PxiFS1 PxiFSB PxiFSR PxiPM pxi:am9 pxi:dev pxi:mc pxi:ps9 am:app am:net am:u am:sys am:pipe pm:app pm:dbg
nim:aoc nim:ndm nim:s nim:u cfg:nor ns:s ns:p ns:c cam:s cam:c cam:q cdc:HID cdc:MIC cdc:CSN cdc:DSP cdc:LGY dlp:CLNT
dlp:FKCL dlp:SRVR boss:U boss:P boss:M cecd:u cecd:s cecd:ndm i2c::MCU i2c::CAM i2c::LCD i2c::DEB i2c::HID i2c::IR i2c::EEP
i2c::NFC i2c::QTM gpio:CDC gpio:MCU gpio:HID gpio:NWM gpio:IR gpio:NFC gpio:QTM hid:NFC hid:QTM ptm:gets ptm:play ptm:plays ptm:s
ptm:sets nwm::CEC nwm::INF nwm::SAP nwm::SOC nwm::TST soc:P frd:n news:s news:u pdn:s pdn:d pdn:i pdn:g pdn:c SPI::NOR SPI::CD2
SPI::CS2 SPI::CS3 SPI::DEF mcu::CAM mcu::GPU mcu::HID mcu::RTC mcu::SND mcu::NWM mcu::PLS mcu::CDC act:a act:u mp:u nfc:dev nfc:p
nfc:r nfc:s qtm:s qtm:sp qtm:c srv:pm
""".split())


def tool(name, *args):
    return subprocess.run([f"arm-none-eabi-{name}", *args], check=True, capture_output=True).stdout


def calls(elf):
    """The numbers of all svc instructions, as the disassembler finds them in the code and not in the tables between it: with or
    without a condition, in ARM and in Thumb code."""
    text = tool("objdump", "-d", "--no-show-raw-insn", elf).decode()
    return sorted({int(n, 0) for n in re.findall(r"\tsvc\w*\t(\w+)", text)})


def services(elf):
    """Names of services stand among the constants and end with a zero. What stands before one says nothing: C has a zero or a table
    there, Rust the end of another text."""
    names = sorted((n.encode() for n in {*SERVICES, *REFUSED, *OTHERS}), key=len, reverse=True)
    with open(elf, "rb") as f:
        found = {n.decode() for n in re.findall(b"(?:" + b"|".join(names) + rb")(?=\0)", f.read())}
    if found & OTHERS:
        sys.exit(f"rsf.py: the program opens services without an entry in SERVICES: {', '.join(sorted(found & OTHERS))}")
    return sorted(found & SERVICES.keys())


def modules(names):
    return sorted({m for n in names for m in SERVICES[n].split()} | set(ALWAYS.split()), key=MODULES.get)


def title(module):
    return 0x0004013000000002 | MODULES[module] << 8


def main():
    source, elf, out = sys.argv[1:]
    numbers, names = calls(elf), services(elf)
    if len(names) > 32 or max(numbers) > 0x7F:
        sys.exit("rsf.py: more services or other kernel calls than every console allows")
    lists = {
        "calls": [f"    svc{n:02X}: {n}" for n in numbers],
        "services": [f"    - {n}" for n in names],
        "modules": [f"    {m}: 0x{title(m):016x}" for m in modules(names)],
    }
    text = open(source, encoding="utf-8").read()
    for name, lines in lists.items():
        text = text.replace(f"@{name}@", "\n".join(lines))
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"{len(numbers)} kernel calls; {' '.join(names)}")


if __name__ == "__main__":
    main()
