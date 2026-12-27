#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""The whole player (tools/desk) on cards with damaged files. A panic, a hang or a broken law is printed, the card is kept.

  card.py own FROM TO       its own files (settings, queue, library, stars, drawer) damaged, half of them with right checksums
  card.py music FROM TO     damaged songs, cue sheets, lists, words and covers

Run it on Linux after building the desk as tools/desk/README.md says. FROM and TO are seeds. `Expect` and `Joint` in
the first kind are no mistakes: a queue or a length that is false but has the right checksum is believed."""
import os, random, re, shutil, struct, subprocess, sys, zlib

T = os.environ['CARGO_TARGET_DIR']
WORK, DESK = f'{T}/hostile-cards', f'{T}/desk/ft-desk'
CLIPS = os.path.expanduser('~/ctr/clips')
SMALL = ['--songs', '24', '--least', '9']
MAKE = """wait 60s\nplay songs\nwait 8s\npress R\nset Theme 1\nwait 12s\nagain\nwait 20s\npress A\nwait 15s\nagain\nwait 2s\n"""
OWN = """wait 3s\npress A\nwait 4s\nexpect sound within 3s\npress R\nwait 2s\ntouch 96 14\nwait 700ms
drag 100 180 to 100 60 for 200ms\nwait 500ms\ntouch 160 120\nwait 1s\nset Theme 1\nwait 1s\ntouch 224 14\nwait 500ms
touch 60 90\nwait 1s\npress B\ntouch 32 14\nwait 1s\nlid close\nwait 5s\nlid open\nwait 5s\nagain\nwait 3s\npress A\nwait 5s\n"""
MUSIC = 'wait 2s\nplay songs\n' + 'wait 2500ms\npress R\n' * 14 + """set Theme 1\nwait 1s\ntouch 96 14\nwait 1s\ntouch 160 120
wait 1500ms\ntouch 224 14\nwait 1s\npress L\nwait 40s\nset Theme 2\nwait 60s\nagain\nwait 10s\nplay songs\nwait 60s\npress R\nwait 5s\n"""

def hurt(r, b):
    b = bytearray(b)
    for _ in range(r.choice([1, 1, 2, 4])):
        at = r.randrange(len(b) + 1) if r.random() < .6 else r.randrange(min(len(b), 64) + 1)
        match r.randrange(9):
            case 0: del b[at:]
            case 1: del b[at:at + r.randrange(1, 40)]
            case 2: b[at:at] = b[at:at + r.randrange(1, 200)]
            case 3 if at + 4 <= len(b): b[at:at + 4] = r.choice([b'\0' * 4, b'\xff' * 4, b'\xff\xff\xff\x7f'])
            case 4: b[at:at + 512] = bytes(len(b[at:at + 512]))
            case _:
                if at < len(b): b[at] = r.randrange(256)
    return bytes(b)

def seal(name, b):
    """Makes the checksums right again, so that what is inside gets read."""
    b = bytearray(b)
    if b[:4] == b'FTS1' and len(b) >= 20:  # crates/base/src/slots.rs
        b[12:16] = struct.pack('<I', len(b) - 20)
        b[16:20] = struct.pack('<I', zlib.crc32(b[4:16] + b[20:]))
    if b[:4] == b'\x89PNG':
        at = 8
        while at + 12 <= len(b):
            n = struct.unpack_from('>I', b, at)[0]
            if at + 12 + n > len(b): break
            struct.pack_into('>I', b, at + 8 + n, zlib.crc32(b[at + 4:at + 8 + n]))
            at += 12 + n
    sizes = [1, 72, 8, 22, 28, 24, 8, 4] + [2] * 6  # crates/library/src/index.rs
    end = len(b) - (16 + 8 * len(sizes) + 4)
    if name.endswith('library.ftl') and end >= 0:
        at = 0
        for i, size in enumerate(sizes):
            n = struct.unpack_from('<I', b, end + 16 + 8 * i)[0] * size
            struct.pack_into('<I', b, end + 20 + 8 * i, zlib.crc32(b[at:at + n]))
            at += n
        struct.pack_into('<I', b, len(b) - 4, zlib.crc32(b[end:-4]))
    return bytes(b)

def desk(script, *more):
    with open(f'{WORK}/{os.getpid()}.txt', 'w') as f: f.write(script)
    return subprocess.run(['timeout', '200', DESK, 'play', f.name, '--out', f'{WORK}/{os.getpid()}.out', *more], capture_output=True, text=True)

def own(r, card):
    good = f'{WORK}/{os.getpid()}.good'
    if not os.path.exists(good): desk(MAKE, '--leave', good, *SMALL)
    shutil.copytree(good, card)
    files = sorted(os.path.join(d, f) for d, _, fs in os.walk(card) for f in fs)
    few = [f for f in files if '/Drawer/' not in f]
    for f in r.sample(few, r.choice([1, 2, 3, len(few)])) + r.sample(files, r.choice([0, 3, 20])):
        with open(f, 'rb') as x: b = hurt(r, x.read())
        with open(f, 'wb') as x: x.write(seal(f, b) if r.random() < .7 else b)
    return desk(OWN, '--over', card, *SMALL)

def music(r, card):
    songs = [f for f in sorted(os.listdir(CLIPS)) if os.path.isfile(f'{CLIPS}/{f}') and os.path.getsize(f'{CLIPS}/{f}') < 1500000]
    folders = ['crates/image/tests/data', 'crates/photo/tests/data']
    covers = [f'{d}/{f}' for d in folders for f in sorted(os.listdir(d)) if f.endswith(('jpg', 'png', 'gif', 'bmp'))]
    letters, listed = ['utf-8', 'cp949', 'utf-16'], []
    def put(name, b):
        os.makedirs(os.path.dirname(f'{card}/Music/{name}'), exist_ok=True)
        with open(f'{card}/Music/{name}', 'wb') as x: x.write(hurt(r, b) if r.random() < .6 else b)
    def read(path):
        with open(path, 'rb') as x: return x.read()
    for d in 'ABC':
        mine = r.sample(songs, 8)
        for n in mine:
            put(f'{d}/{n}', read(f'{CLIPS}/{n}'))
            listed.append(f'{d}/{n}')
            words = ''.join(f'[00:{i // 2:02}.{i % 2 * 5}0]줄 {i} words\r\n' for i in range(40))
            if r.random() < .5: put(f'{d}/{os.path.splitext(n)[0]}.lrc', words.encode(r.choice(letters), 'replace'))
        cue = f'PERFORMER "누구"\nTITLE "{d}"\nFILE "{mine[0]}" WAVE\n' + ''.join(
            f'  TRACK {i:02} AUDIO\n    TITLE "t{i}"\n    INDEX 00 00:{max(i - 2, 0):02}:50\n    INDEX 01 00:{i - 1:02}:{r.randrange(75):02}\n'
            for i in range(1, r.choice([3, 6, 99])))
        put(f'{d}/{os.path.splitext(mine[0])[0]}.cue', cue.encode(r.choice(letters), 'replace'))
        put(f'{d}/cover.jpg', read(r.choice(covers)))
        put(f'{d}/list.m3u8', ('#EXTM3U\n' + ''.join(f'#EXTINF:3,x\n{r.choice(["", "../", "/Music/", "C:" + chr(92)])}{p}\n' for p in listed)).encode())
    return desk(MUSIC, '--card', card)

def main():
    kind, a, b = {'own': own, 'music': music}[sys.argv[1]], int(sys.argv[2]), int(sys.argv[3])
    os.makedirs(WORK, exist_ok=True)
    bad = 0
    for seed in range(a, b):
        card = f'{WORK}/{sys.argv[1]}-{seed}'
        shutil.rmtree(card, ignore_errors=True)
        x = kind(random.Random(seed), card)
        text = x.stdout + x.stderr
        if x.returncode:
            bad += 1
            print(seed, x.returncode, sorted(set(re.findall(r'\*\* (\w+: .{0,90})', text)))[:3], re.findall('.*panicked.*', text)[:1])
        else:
            shutil.rmtree(card)
    print(f'{b - a} cards, {bad} with something to look at in {WORK}')

if __name__ == '__main__':
    main()
