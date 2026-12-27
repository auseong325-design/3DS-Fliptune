# desk — the whole player on the PC, in made-up time

The real player (shell, engine, decoders, library, screens) in a made-up console: its threads, its slow card, its sound output, its lid, plug, HOME and sleep. The same seed gives the same run. After every step the laws in `src/trace.rs` are checked; the last lines of history are kept with everything that breaks one.

Build it so that whatever would only go wrong in silence on a console is a panic here:

```
RUSTFLAGS="-C force-frame-pointers=yes" CARGO_PROFILE_DESK_OVERFLOW_CHECKS=true CARGO_PROFILE_DESK_DEBUG_ASSERTIONS=true \
  cargo build --profile desk -p ft-desk        # then $CARGO_TARGET_DIR/desk/ft-desk
```

- `desk monkey --hours 2 --runs 10 --rough --cuts` — ten owners for two hours each, with a bad card and power cuts. `--storm`: hasty ones who go through all pages, themes and settings while the clock jumps and memory runs short.
- `desk every stall tools/desk/scripts/every.txt` — the same walk once for every single call of the card, and each time that call takes 4.8 s. `errors`, `gone`: it fails, the card is out. `cuts`: the power goes in the middle of every write. `memory`: every place that asks for 32 KB or more is refused once.
- `scripts/lists.txt` — the same for making, changing and throwing away lists and files (`change N`, see `World::edit`): `desk every cuts tools/desk/scripts/lists.txt`.
- `scripts/toys.txt` — the lid while the music box plays and while a photograph is taken, HOME with the key, the ring and the crank in the hand, toys put away while they fly: `desk play tools/desk/scripts/toys.txt`.
- `desk play X.txt`, `desk shorten X.txt Silence` — a script that broke a law again, and the shortest one that still does.
- `desk library --card FOLDER --out FOLDER` — what the player makes of a whole card: tables of songs, albums and covers, and what each file asked of the card. `others.py` compares them with what ffprobe and mutagen read. For somebody's own music, `--out` lies outside of this project.
- After a restart settings, song, place, queue and stars are compared with what was there before (`Lost`).

A mistake that was found gets a short test in the crate where it is; here stays only what needs the whole console.

**Scripts** are lines like `press A`, `touch 160 134 for 60ms`, `lid close`, `plug out`, `card stall 2700ms`, `cut junk`, `expect sound
within 1s`; all of them stand at the top of `src/hand.rs`. The scripts of the emulator (`tools/emu`) are understood too.

**Laws** (`src/trace.rs`) are watched in every step: gaps, silence, wrong joints between songs, sound from the speakers of a closed console,
music that begins by itself, HOME within 50 ms, answers within 50 ms, the main thread at the card, pictures for nothing, memory, writes while
little music is in hand, writes outside of `/3ds/Fliptune`, another place on the screen than in the ear. A run that breaks one prints the last
200 things that happened, and leaves its script behind.

**Songs** say which one they are and where in it one is: the two sides are sine and cosine of a slow angle (`src/made.rs`), so an ear hears a
missing frame. With `--coded FOLDER` they are real files of twelve kinds (`songs.py` makes them), and the ear is exact to milliseconds.
`--odd` gives them names in seventy languages, long ones, and one album in four no tags.
With another tone, or a piece from A to B repeated, joints and places are not judged.

**What it cannot tell**: how fast the console really is. `src/cost.rs` holds what was measured or counted; drawing is counted in corners and
orders. It has no graphics chip, no DSP, no real card, and only one kind of plug.

| file | |
|---|---|
| `sim.rs` | made-up time: who runs next |
| `world.rs` | the console: main thread, output, lid, laws |
| `card.rs`, `shelf.rs` | the card: speed, faults, power cuts, files in memory |
| `hand.rs`, `monkey.rs` | scripts, and random hands |
| `made.rs`, `codecs.rs`, `cost.rs` | songs and ear, slowed decoders, what work costs |
| `bare.rs`, `real.rs` | engine and rules alone; the whole player |
| `books.rs`, `others.py` | the library of a card as tables, and what others read |
| `runs.rs`, `report.rs`, `mem.rs` | the runs and their tests, the page at the end, counting memory |
