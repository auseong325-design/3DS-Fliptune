#!/bin/bash
# Windows Git Bash: one whole run of the stand-in build in one emulator copy.
# usage: tools/flow.sh copy name "script lines, ; between them" ["seconds for pictures"] ["lines of a state file left by an earlier run"]
D=$(cd "$(dirname "$0")/.." && pwd -W); E=$D/../emu/$1; S=$E/user/sdmc/3ds; mkdir -p "$S/fliptune-check" "$D/../out/flow"
tr ';' '\n' <<< "$3" > "$S/fliptune-sim.txt"; if [ -n "$5" ]; then tr ';' '\n' <<< "$5" > "$S/fliptune-check/unfinished.txt"; elif [ -e "$S/fliptune-check/unfinished.txt" ]; then mv "$S/fliptune-check/unfinished.txt" "$D/../out/flow/$2.before.txt"; fi
export ALSOFT_CONF="$D/../out/flow/quiet.ini"; printf "[general]\ndrivers = null\n" > "$ALSOFT_CONF"
touch "$S/fliptune-check/.start"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$D/tools/shot.ps1" -App "$D/dist/fliptune-3ds-check-sim.3dsx" -Out "$D/../out/flow/$2" -At "${4:-150}" -Until "$S/fliptune-check" -Emu "$E/azahar.exe" | tail -1
for f in $(find "$S/fliptune-check" -name 'result-*' -newer "$S/fliptune-check/.start"); do cp "$f" "$D/../out/flow/$2.txt"; done
echo "== $2"; grep -A40 '추천 출력' "$D/../out/flow/$2.txt" | grep -E '추천|덮고|주의|출력 |이어폰' ; head -2 "$D/../out/flow/$2.txt" | tail -1; sed -n '/재지 않은 것과/,$p' "$D/../out/flow/$2.txt" | head -8; echo "state: $(cat "$S/fliptune-check/unfinished.txt" 2>/dev/null | tr '\n' ';')"
