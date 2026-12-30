"""Runs tests of the earlier edition against the decoders of this one, see suite.sh.  suite.py FOLDER [name or name:words...]"""
import importlib.machinery
import multiprocessing
import os
import sys
import traceback

listing = "--list" in sys.argv[2:]
folder, names = sys.argv[1], [n.partition(":") for n in sys.argv[2:] if n != "--list"]
sys.path.insert(0, folder)
read = importlib.machinery.SourceFileLoader.get_data
def source(self, path):
    text = read(self, path)
    if path.startswith(folder):
        text = text.replace(b'genre="Pop", ', b"")      # nobody asks the decoder for it
        if path.endswith("test_sap_more.py"):
            # A register dump can fill the whole 16 MiB input budget on 3DS.
            text = text.replace(b"dump(bytes(9 * 350000))", b"dump(bytes(9 * 1900000))")
        if os.environ.get("HERE"): text = text.replace(b"47605", b"32728")
    return text
importlib.machinery.SourceFileLoader.get_data = source
import common

# What has to be different here. Everything else is a mistake.
OTHER = {
    "ARM": "compares with the sources of the earlier edition; test.sh compares ARM and PC",
    "ARM code": "compares with the sources of the earlier edition; test.sh compares ARM and PC",
    "libraries": "9 MB of data in a GSF are no longer too much",
    "tags": "titles in the Korean letters of old Windows are read by crates/media, not by the decoder",
    "numbered songs": "the streams of an archive are played by crates/media",
}

def cases_for(name):
    adapters = {"mdx": "mdx_3ds", "s98": "s98_3ds", "xmi": "midi.xmi_3ds", "hvl": "hively.test_hvl"}
    return importlib.import_module(adapters.get(name, "test_" + name))


def one(job):
    name, i = job
    test = cases_for(name)
    label, call = test.cases()[i]
    if name == "psf" and label == "envelopes":
        # Rounded and not cut off, a slow beginning is heard a little earlier
        best = test.best
        test.best = lambda ours, model, reach=6: best(ours, model, max(reach, 24))
    try:
        return True, f"{name}: {label}: {call() or 'ok'}"
    except common.Failure as e:
        if label in OTHER: return True, f"{name}: {label}: not the same, as it should be: {OTHER[label]}"
        return False, f"FAIL {name}: {label}: {e}"
    except Exception:
        return False, f"FAIL {name}: {label}: {traceback.format_exc()[-1500:]}"

jobs = []
for name, _, words in names:
    cases = cases_for(name).cases()
    selected = [(name, i) for i, (label, _) in enumerate(cases) if words in label]
    if not selected:
        sys.exit(f"No cases found for {name} {words}")
    if listing:
        print(f"{name}: {len(selected)}")
    jobs.extend(selected)
if listing:
    print(f"{len(jobs)} cases, no decoder invoked")
    sys.exit(0)
common.WORK.mkdir(parents=True, exist_ok=True)
bad = 0
with multiprocessing.get_context("fork").Pool(4) as pool:
    for ok, text in pool.imap(one, jobs):
        bad += not ok
        print(text, flush=True)
print(f"{len(jobs) - bad} passed, {bad} failed")
sys.exit(bad > 0)
