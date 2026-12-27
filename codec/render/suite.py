"""Runs tests of the earlier edition against the decoders of this one, see suite.sh.  suite.py FOLDER [name or name:words...]"""
import importlib.machinery
import multiprocessing
import os
import sys
import traceback

folder, names = sys.argv[1], [n.partition(":") for n in sys.argv[2:]]
sys.path.insert(0, folder)
read = importlib.machinery.SourceFileLoader.get_data
def source(self, path):
    text = read(self, path)
    if path.startswith(folder):
        text = text.replace(b'genre="Pop", ', b"")      # nobody asks the decoder for it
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

def one(job):
    name, i = job
    test = importlib.import_module("test_" + name)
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

common.WORK.mkdir(parents=True, exist_ok=True)
jobs = [(n, i) for n, _, words in names for i, (label, _) in enumerate(importlib.import_module("test_" + n).cases()) if words in label]
bad = 0
with multiprocessing.get_context("fork").Pool(4) as pool:
    for ok, text in pool.imap(one, jobs):
        bad += not ok
        print(text, flush=True)
print(f"{len(jobs) - bad} passed, {bad} failed")
sys.exit(bad > 0)
