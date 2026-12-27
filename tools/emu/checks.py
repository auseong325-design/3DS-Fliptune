"""Offline checks for ft-soft screens and Azahar PCM. No playback."""
import json
from pathlib import Path
import subprocess
import wave

import numpy as np
from PIL import Image


def compare(args):
    out = args.out or args.emu.parent / (args.emu.name + "-diff")
    if out.exists() and any(out.iterdir()):
        raise ValueError("diff directory must be empty")
    out.mkdir(parents=True, exist_ok=True)
    found = {}
    for name in sorted({p.name for root in (args.desk, args.emu) for p in root.glob("*.png")}):
        a, b = args.desk / name, args.emu / name
        if not a.exists() or not b.exists():
            found[name] = dict(missing="desk" if b.exists() else "emu")
            continue
        with Image.open(a) as ref, Image.open(b) as actual:
            if ref.size != actual.size:
                found[name] = dict(size=[ref.size, actual.size])
                continue
            diff = np.abs(np.asarray(ref.convert("RGB"), dtype=np.int16)
                          - np.asarray(actual.convert("RGB"), dtype=np.int16))
        Image.fromarray(diff.astype(np.uint8)).save(out / name)
        found[name] = dict(changed=int(np.any(diff, axis=2).sum()), max=int(diff.max()),
                           mean=round(float(diff.mean()), 5))
    if not found:
        raise ValueError("no PNGs")
    report = json.dumps(found, ensure_ascii=False, indent=2)
    (out / "diff.json").write_text(report + "\n", encoding="utf-8", newline="\n")
    print(report)
    if any("changed" not in v or v["max"] > args.tolerance for v in found.values()):
        raise SystemExit(1)


def runs(mask, minimum):
    edges = np.flatnonzero(np.diff(mask, prepend=False, append=False))
    return [(int(i), int(j)) for i, j in edges.reshape(-1, 2) if j - i >= minimum]


def faults(pcm, rate):
    width = round(rate / 200)
    silent = (pcm == 0).all(axis=1)
    for a, b in runs(silent, round(rate * 0.003)):     # one lost frame of the DSP is 4.9 ms
        yield "zero", a, b
    for lag in sorted({width, rate // 200, (rate + 199) // 200, 160 if rate == 32728 else width}):
        match = (pcm[lag:] == pcm[:-lag]).all(axis=1)
        for a, b in runs(match, lag):
            if not silent[a:b].all():
                yield "repeat", a + lag, b + lag
    # A sharp edge compared with other steps within the same 10 ms.
    jump = np.abs(np.diff(pcm.astype(np.int32), axis=0)).max(axis=1)
    block = width * 2
    if len(jump):
        padded = np.pad(jump, (0, -len(jump) % block), mode="edge").reshape(-1, block)
        cutoff = np.maximum(4096, 12 * np.median(padded, axis=1))
        for i, j in runs(jump > np.repeat(cutoff, block)[:len(jump)], 1):
            yield "click", i + 1, j + 1


def scan(reader):
    rate, ch = reader.getframerate(), reader.getnchannels()
    if reader.getsampwidth() != 2 or rate < 1000 or ch not in (1, 2):
        raise ValueError("need signed PCM16 mono/stereo WAV")
    result = {k: dict(count=0, examples=[]) for k in ("zero", "repeat", "click")}
    ends = {k: -1 for k in result}
    prev = np.empty((0, ch), "<i2")
    cursor = 0
    while raw := reader.readframes(3 * rate):
        new = np.frombuffer(raw, "<i2").reshape(-1, ch)
        pcm = np.concatenate((prev, new))
        offset = cursor - len(prev)
        for key, a, b in sorted(faults(pcm, rate), key=lambda x: x[1]):
            a, b = a + offset, b + offset
            if b <= cursor:
                continue
            item = result[key]
            if a > ends[key]:
                item["count"] += 1
                if item["count"] <= 40:
                    item["examples"].append([a, b])
            elif item["count"] <= 40:
                item["examples"][-1][1] = max(ends[key], b)
            ends[key] = max(ends[key], b)
        prev = pcm[-round(.03 * rate):].copy()
        cursor += len(new)
    return dict(rate=rate, frames=cursor, candidates=result)


def reference(name, manifest, rate):
    from session import wsl
    flags = dict(creationflags=subprocess.CREATE_NO_WINDOW, timeout=25)
    if manifest:
        title = wsl(manifest)
    else:
        home = subprocess.check_output(["wsl.exe", "-e", "printenv", "HOME"], **flags).decode().strip()
        title = home + "/ctr/clips/manifest.json"
    data = json.loads(subprocess.check_output(["wsl.exe", "-e", "cat", title], **flags))
    item = next((x for x in data["files"] if x["path"] == name), None)
    if item is None or ".." in Path(name).parts or Path(name).is_absolute():
        raise ValueError("clip not in manifest")
    trim = item["reference_start"]
    decoder = ["-c:a", "libopus"] if item.get("reference_decoder") == "libopus" else []
    cmd = ["wsl.exe", "-e", "ffmpeg", "-nostdin", "-v", "error", *decoder, "-i",
           title.rsplit("/", 1)[0] + "/" + name, "-af",
           f"atrim=start_sample={trim}:end_sample={trim + item['frames']}",
           "-ac", "1", "-ar", str(rate), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.check_output(cmd, **flags), "<f4")


def pitch(samples, rate):
    if np.max(np.abs(samples)) < 1e-5:
        return None
    spectrum = np.abs(np.fft.rfft((samples - samples.mean()) * np.hanning(len(samples)),
                                   n=len(samples) * 4))
    i = int(np.argmax(spectrum))
    if i < 2 or i == len(spectrum) - 1 or spectrum[i] < 10 * np.median(spectrum):
        return None
    a, b, c = spectrum[i - 1:i + 2]
    delta = .5 * (c - a) / max(1e-12, 2 * b - a - c)
    return float((i + delta) * rate / (4 * len(samples)))


def pitch_report(actual, expected, rate):
    size = rate // 8
    cents = []
    for start in range(0, min(len(actual), len(expected)) - size + 1, size):
        a = pitch(actual[start:start + size], rate)
        b = pitch(expected[start:start + size], rate)
        if a and b:
            cents.append(float(1200 * np.log2(a / b)))
    return dict(windows=len(cents), median_cents=round(float(np.median(cents)), 2) if cents else None,
                over_25_cents=sum(abs(x) > 25 for x in cents))


def listen(args):
    with wave.open(str(args.wav), "rb") as reader:
        report = scan(reader)
        if args.reference:
            rate = report["rate"]
            expected = reference(args.reference, args.manifest, rate)
            reader.setpos(round(args.at * rate))
            actual = np.frombuffer(reader.readframes(len(expected)), "<i2")
            actual = actual.reshape(-1, reader.getnchannels()).mean(axis=1) / 32768
            report["pitch"] = pitch_report(actual, expected, rate)
    print(json.dumps(report, indent=2))
    if not report["frames"] or ("pitch" in report and not report["pitch"]["windows"]):
        raise SystemExit(2)
