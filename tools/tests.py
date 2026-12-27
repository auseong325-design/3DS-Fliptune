# SPDX-License-Identifier: GPL-3.0-only
"""Run the release test binaries from this build in each package's directory."""
from concurrent.futures import ThreadPoolExecutor, as_completed
import json
import os
from pathlib import Path
import re
import subprocess
import sys

# The standalone console probe has its own main and panic handler, and no tests.
CARGO = ["cargo", "test", "--release", "--workspace", "--exclude", "fliptune-probe"]
SUMMARY = re.compile(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;", re.M)
FAILED = re.compile(r"^test (.+) \.\.\. FAILED$", re.M)


def jobs():
    # Allow one GiB per process, including tests that start threads of their own.
    cpus = len(os.sched_getaffinity(0))
    available = re.search(r"MemAvailable:\s+(\d+)", Path("/proc/meminfo").read_text())
    gib = int(available[1]) // 2**20 if available else 1
    return max(1, min(4, cpus, gib))


def run(folder, cmd):
    return subprocess.run(cmd, cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, errors="replace")


def main():
    os.environ.setdefault("RUST_TEST_THREADS", "3")
    build = subprocess.run([*CARGO, "--tests", "--no-run", "--message-format=json-render-diagnostics"],
                           stdout=subprocess.PIPE)
    if build.returncode:
        print("0 passed, 0 failed, 0 ignored (build failed)")
        return build.returncode
    targets = []
    for line in build.stdout.splitlines():
        item = json.loads(line)
        if item.get("executable") and item["profile"]["test"]:
            folder = Path(item["manifest_path"]).parent
            label = f'{folder.relative_to(Path.cwd())}/{item["target"]["name"]}'
            targets.append((label, folder, [item["executable"]]))
    if not targets:
        raise RuntimeError("Cargo reported no test binaries")
    # Start the larger suites first. Rustdoc builds and runs examples itself.
    targets.sort(key=lambda t: Path(t[2][0]).stat().st_size, reverse=True)
    targets.append(("doc", ".", [*CARGO, "--doc", "--no-fail-fast", "--"]))
    passed = failed = ignored = 0
    failures = []
    with ThreadPoolExecutor(jobs()) as pool:
        runs = {pool.submit(run, folder, [*cmd, "--format=pretty", "--color=never"]): label
                for label, folder, cmd in targets}
        for future in as_completed(runs):
            label = runs[future]
            try:
                p = future.result()
            except OSError as e:
                print(label, e, file=sys.stderr)
                failures.append(label)
                continue
            totals = SUMMARY.findall(p.stdout)
            for ok, bad, skip in totals:
                passed += int(ok)
                failed += int(bad)
                ignored += int(skip)
            if p.returncode or not totals or any(int(row[1]) for row in totals):
                print(label, p.stdout, sep="\n", file=sys.stderr)
                names = FAILED.findall(p.stdout)
                failures.extend([f"{label}::{name}" for name in names] or [label])
            else:
                print(f"{label} ok", flush=True)
    detail = " - " + ", ".join(sorted(failures)) if failures else ""
    print(f"{passed} passed, {failed} failed, {ignored} ignored{detail}")
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())
