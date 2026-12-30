#!/bin/bash
# Runs one command in the project folder inside WSL with the right tools, few threads and low priority.
#   in.sh [--heavy] <name> <command...>
# <name> picks a private build folder, ~/ctr/build/t/<name>, so that two workers never wait for each other's cargo.
# --heavy: builds for the console, link steps, long tests. At most four of those run at once, the lead's two among them, and five
# others beside them; the rest wait for their turn. All together get twelve of the sixteen processors (the PC has switched itself off under full
# load before). What still runs after two minutes gives its turn to the next one and goes on beside it, on four of the twelve.
set -uo pipefail
heavy=0; [ "${1:-}" = --heavy ] && { heavy=1; shift; }
name=${1:?name}; shift
export DEVKITPRO=${DEVKITPRO:-/opt/devkitpro}; export DEVKITARM=${DEVKITARM:-$DEVKITPRO/devkitARM}
export PATH=$HOME/.cargo/bin:$HOME/qemu/root/usr/bin:$DEVKITPRO/tools/bin:$DEVKITARM/bin:$PATH
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/ctr/build/t/$name} CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} CARGO_TERM_COLOR=never
export RUST_TEST_THREADS=${RUST_TEST_THREADS:-3}
mkdir -p "$CARGO_TARGET_DIR"; cd "$(dirname "$0")/.."
# counted once in ten minutes: walking through all build folders costs a second
sum=$HOME/ctr/build/used; [ -n "$(find "$sum" -mmin -10 2>/dev/null)" ] || { touch "$sum"; du -s -BG "$HOME/ctr" 2>/dev/null | cut -f1 | tr -dc 0-9 > "$sum.new"; mv "$sum.new" "$sum"; }
free=$(df --output=avail -BG / | tail -1 | tr -dc 0-9); used=$(cat "$sum" 2>/dev/null)
[ "${free:-99}" -lt 40 ] && { echo "disk: less than 40 GB free, stop and tell the lead" >&2; exit 75; }
[ "${used:-0}" -gt 17 ] && echo "disk: ~/ctr holds ${used} GB, more than was planned. Run tools/clean.sh $name when you are done." >&2
[ $heavy = 1 ] && { kind=heavy; turns="1 2 3 4"; } || { kind=light; turns="1 2 3 4 5"; }
# the lead builds what goes to the consoles: it has places of its own, for the program and for the careful one
case $name in lead|lead-c|start) kind=lead; turns="1 2";; *) taskset -cp 0-11 $$ >/dev/null;; esac
# The third and the fourth heavy place are for the time in which the lead builds nothing and 6 GB of memory are free.
more() { [ "$(awk '/^MemAvailable/{print int($2 / 1048576)}' /proc/meminfo)" -ge 6 ] && for l in 1 2; do flock -n "$HOME/ctr/build/lead.$l" true || return 1; done; }
while :; do for i in $turns; do [ $kind$i = heavy3 ] && { more || break; }; exec 9>"$HOME/ctr/build/$kind.$i"; flock -n 9 && break 2; done; sleep 0.5; done
[ $kind = light ] && (
  for i in $(seq 120); do sleep 1; kill -0 $$ 2>/dev/null || exit; done
  for p in $(ps -o pid= -s "$(ps -o sid= $$)"); do taskset -acp 8-11 "$p"; done
  flock -u 9
) >/dev/null 2>&1 </dev/null &
exec nice -n 10 "$@"
