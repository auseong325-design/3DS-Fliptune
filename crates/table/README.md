# ft-table: what lies in the drawer beside the toys

Pages with the numbers 32 and up (`page` in `lib.rs`): notes, drawings, the diary, pictures, books, films, the link to the PC. A
page is a `ft_view::toy::Toy` like the cassette. The view asks `ft_table::page` for it, opens it over the drawer and gives it the
two screens, the pen and the buttons A, B, X, Y and the cross; L, R, START and SELECT stay with the player.

| Where | What |
|---|---|
| `src/<page>.rs`, `src/<page>/` | the pages. A page that is not made yet is a `stub::Stub`; replace the body of its `new`. |
| `src/kit/` | the stationery: `Pen`, mat, paper, erasers, labels, sheets of choices, keys, the editor, bar and tray, sounds |
| `src/drawer.rs`, `src/drawer/` | the drawer itself, a `ft_view::toy::Chest`: `push` its weight, `pile` the newest things loose in it, `today` the upper screen |
| `src/top/` | the long desk: calculator, clock, calendar, things to do, timer, stopwatch. `mod.rs` walks along it, every thing is a `Thing` in a file of its own, `lists.rs` has `Todo.txt`, `Days.txt` and the notes of a month. Pictures: `art/top/make.py`, looks: `--example top` |
| `src/{heap,search,bin}.rs` | what was made: the box, the magnifying glass, the tin. `spread.rs` lays things out by months, `browse.rs` adds the chosen one above and the slip, `made.rs` draws a made thing small and large |
| `src/work.rs` | the card: `load`, `read`, `write`, `Keeper` for a page that saves itself, `Small` for many little pictures |
| `examples/common/` | a made-up desk for one page: hand, card, worker, camera. `examples/kit.rs` shows how it is used. `pulled`: no card in the console, `refuses`: which calls it refuses, as a full one does |
| `src/art/` | written by `tools/pack.py` and `tools/sounds.py`, one group per page (`mod.rs` has their numbers) |
| `art/<group>/` | what the pictures and sounds are made by |

## What the frame does for a page

* It does not matter how a page was opened: over the drawer or over up to three other pages. The pictures it uploads are shifted
  by the view, `Tex::page(0..)` always means its own.
* `wants` opens something: `Want::Songs` the lists with `넣기` (the answer is `Given::Songs`), `Want::Picture` the pictures
  (`Given::File`), `Want::Page(number, with)` any page. The one that opens gets `given(with)`, the one below gets the `answer` of
  the page when it closes. `Given::Nothing`: nothing came of it.
* `back` closes a page. `hand_in` is asked before that, and also when the lid closes, HOME is pressed or the app ends: what is not
  on the card goes out now, but the page stays. The console stays awake as long as `unsaved` says so (five seconds at most).
  `leave` comes last, uploads are collected once more after it.
* `may_dim` false: the light stays on (a timer that runs, a film).
* Letters can be measured only while drawing (`Type` is not there in `step`). Whatever depends on the width of a text is laid
  out in `top` or `bottom` and kept for the next `step`; buttons get a fixed width out of `kit::WIDE` that has room for the
  longer language.
* `step` returns true only when something has changed. When it is false the screens are not drawn, and that is most of the time.

## A page

```rust
// inside the crate: `use crate::{art, kit, work}` and `alloc::`
use ft_table::{art, kit, work};
use ft_draw::{Font, List, Rect, Type};
use ft_drawer::store::Kind;
use ft_view::{scene::Moment, toy::Toy, Input, Intent, Keys};

#[derive(Clone, Copy, PartialEq)]
enum Thing {
    Star,
    More,
}
const STAR: Rect = Rect::new(20.0, 168.0, 64.0, kit::HIGH);
const MORE: Rect = Rect::new(236.0, 168.0, 64.0, kit::HIGH);

pub struct Page {
    hand: kit::Hand,
    bar: kit::Bar,
    press: kit::Press<Thing>,
    sheet: Option<kit::Sheet>,
    noise: kit::Noise,
    keep: work::Keeper,
    text: String,
    fresh: bool,
}
impl Page {
    pub fn new() -> Page {
        Page {
            hand: Default::default(),
            bar: Default::default(),
            press: Default::default(),
            sheet: None,
            noise: Default::default(),
            keep: work::Keeper::new(Kind::Memo, "txt"),
            text: String::new(),
            fresh: true,
        }
    }
    /// The page is saved three seconds after the last touch, and when it is left.
    fn save(&mut self, ms: u32, out: &mut Vec<Intent>) -> bool {
        let text = &self.text;
        self.keep.step(ms, out, || (Box::new(text.clone().into_bytes()), None))
    }
}
impl Toy for Page {
    fn group(&self) -> u16 {
        art::NOTE // the page's own pictures
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO // the stationery and the bar
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let mut draw = core::mem::take(&mut self.fresh);
        if let Some(s) = &mut self.sheet {
            // what lies on top has the pen
            match s.step(m.dt, &self.hand) {
                kit::Picked::One(0) => self.text.clear(),
                kit::Picked::Gone => self.sheet = None,
                _ => {}
            }
            draw |= self.sheet.as_ref().is_none_or(|s| s.moves());
            // the clock of the song goes on under it
            draw |= self.bar.waits(m);
        } else {
            let hit = |(x, y)| [(Thing::Star, STAR), (Thing::More, MORE)].into_iter().find(|t| t.1.has(x, y)).map(|t| t.0);
            match self.press.step(&self.hand.finger, hit) {
                kit::Did::Down(_) => self.noise.make(m, i, out, kit::Sound::Rubber),
                kit::Did::Tap(Thing::Star) => {
                    self.text.push('*');
                    self.keep.touched();
                }
                kit::Did::Tap(Thing::More) => self.sheet = Some(kit::Sheet::new(MORE, vec![kit::Choice::new("비우기")])),
                _ => {}
            }
            draw |= self.bar.step(m, &self.hand, out);
            if self.bar.back || self.hand.keys.down.has(Keys::B) {
                self.bar.back = false;
                self.keep.leave();
            }
        }
        // an eraser comes up again also while a note lies over it
        draw | self.press.moves(m.dt) | self.save(i.dt, out)
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Top);
        kit::label(p, (200.0, 120.0), 200.0, "2025.12.25", -0.02);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Bottom);
        kit::paper(p, Rect::new(20.0, 16.0, 280.0, 140.0), kit::Stock::Cream, kit::Ruling::Lines(18.0), 26.0);
        let (font, star, more) = (p.font(), p.tr("별", "Star"), p.tr("더", "More"));
        p.write(font, (32.0, 28.0), 0.0, kit::INK, &self.text);
        kit::button(p, STAR, star, self.press.feel(Thing::Star));
        kit::button(p, MORE, more, self.press.feel(Thing::More));
        self.bar.draw(p);
        if self.keep.failed().is_some() {
            let s = p.tr("저장하지 못함", "Not saved");
            p.write(Font::Body, (32.0, 138.0), 0.0, kit::RED, s);
        }
        if let Some(s) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.keep.is_gone()
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {}
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.keep.now();
        self.save(0, out);
    }
    fn unsaved(&self) -> bool {
        self.keep.unsaved()
    }
}
```

`Asked::is_over()`: the job has ended or was stopped. When it is true and `take()` still gives `None`, no answer will come: ask again. `Glance` and `Loader` set pictures upright that a camera held sideways has taken. How a page shows a picture over the whole screen and gives each eye its own (z must fit `Moment::depth` exactly) is in `src/photos/look.rs`.

## The stationery

Everything lies on the mat of the two screens; the light comes from the upper left. The kit draws the shadows. What is in the
hand of the page: where things lie, what they are called, what happens.

| | |
|---|---|
| `mat(p, side)` | the desk, first of all on both screens. On the upper one inches are printed at its left edge: sheets begin at x 18 |
| `paper`, `askew`, `sheet_of` | a sheet: `Stock` White, Cream, Kraft, Black; `stock.ink()` writes on it; `Ruling` Plain, Lines, Grid, Squares (원고지). `askew` lies turned and gives back an `Askew`: `on.at(x, y)` is a place on it seen from its middle, `on.from(pen)` the way back |
| `button`, `button_with`, `width`, `row` | an eraser with a name. Four widths (`WIDE`), 28 high. `row` lays them side by side. `box_button` has a ticked box instead of a name |
| `Press`, `Feel` | what the pen holds, what was let go; `press.feel(thing)` goes into `button` |
| `Chosen`, `circle`, `stroke` | the chosen one of several has a pencil circle that is drawn in 0.18 s: `chosen.set(Some(x))`, `chosen.moves(dt)`, `button_with(p, at, name, feel, chosen.round(x))`. `stroke` is one line of the same pencil. Never choose by colour or frame |
| `Sheet`, `Choice` | the note in a clip for Y and for every choice of more than four things. `Picked::One(i)` comes at once, it closes itself; `stay()` keeps it. With the buttons it begins at the choice that is `on`, or at the first one, and leaves out what is `off`. While it is open the page calls `bar.waits(m)` and `board.moves(dt)` instead of their `step` |
| `label` | a name label with a red border: headings |
| `tape`, `corners`, `date_stamp` | how pictures are held, and the red date |
| `Board` | the keyboard, letters or telephone (`board.kind`), with signs, long presses, shift, repeat. It types into an `Editor`. Letters cover y 55 to 201, the telephone y 38 to 204: erasers above them at y 14 and 5 |
| `Editor`, `Writing` | a text of up to 64 KB and how it stands on paper |
| `Bar`, `Tray` | the lower edge: the song and the way back; or the tray with tools, the way back at its left end |
| `Noise`, `Sound` | sounds. `noise.make(m, i, out, Sound::Rubber)` when an eraser goes down, `Clip` for a sheet of choices, `Paper` for sheets that come and go, `Pencil` for circles and ticks. The board makes its own |

`Font::Body` for what is printed, `p.font()` for names and texts (it follows the size in the settings), `Font::Pen` for what a hand
has written (`p.hand(place, angle, room, ink, s)` writes smaller and then cuts, so that it stays on its paper), `Font::Small` for notes at the edge. `kit::INK`, `FAINT`, `RED`, `BLUE`, `PENCIL` are the only colours of letters; `kit::day_ink` has the one of a day of the week (Friday is the red one in Arabic and Persian, Saturday in Hebrew).

### Writing

```rust
use ft_draw::{Font, Rect};
use ft_table::kit::{self, Board, Editor, Writing};

/// The sheet on the upper screen and the room for letters on it
const PAGE: Rect = Rect::new(36.0, 10.0, 328.0, 216.0);
const TEXT: Rect = Rect::new(52.0, 30.0, 296.0, 180.0);

struct Letter {
    editor: Editor,   // Editor::new(kit::LIMIT), then `set` with the text
    writing: Writing, // Writing::lines(TEXT, Font::Body, 18.0) or Writing::squares(TEXT, Font::Body, 16.0)
    board: Board,     // Board::new(kit::tongue(m))
}
impl Letter {
    fn draw(&mut self, p: &mut kit::Pen) {
        self.writing.font = p.font();
        let (ruling, from) = self.writing.ruling(PAGE);
        kit::paper(p, PAGE, kit::Stock::Cream, ruling, from);
        self.writing.fit(p, &mut self.editor); // lays out what has changed and follows the cursor
        self.writing.draw(p, &self.editor, kit::INK, true);
    }
}
```

* In `step`: `board.step(…, &mut editor)`; the cross with `editor.go(Way::Left, marking)` and then `board.rest()`; the pen on the
  paper with `writing.touch(&mut editor, &hand.finger, i.now)` (one touch places the cursor, two take a word, a stroke marks, a touch
  on a box ticks it) and `writing.moves(dt)`.
* The board notices by itself when the cursor or the text was changed by somebody else: the next key begins a new letter.
* `editor.changes()` is another number after every change: call `keep.touched()` then, and draw.
* `undo` and `redo` go back to the text as it was opened, however long somebody has been writing; the oldest changes are put
  together when they take more than 64 KB.
* `Font::Pen` in squares is handwriting: each letter stands in its square a little differently. `writing.size` is how large the hand
  writes; with `step` and `size` times 0.7 the same text has the same lines on a smaller picture of the paper.
* A box is `[ ] ` or `[x] ` at the beginning of a line, like in the notes of the DSi edition. `give_box` gives or takes one.
* The text is UTF-8 with `\n`. Other line ends and encodings are the business of whoever opens the file.

## Drawing

Paper, tools and crayons of the drawing board (`src/paint/`) are for every page on which somebody draws. `paint/mod.rs` uses all of
it; a page with a smaller sheet needs this much:

* `easel::sheet(w, h, paper, page)` gives an `Easel`: the paper on both screens, 1 to 8 times. It has three textures of the page
  (`page`, `page + 1`, `page + 2`). Give on `uploads` and `leave`, call `moves(dt)` in `step`, `draw_below` and `draw_above` in the
  drawing. `on(pen)` is the place on the paper.
* `easel::Nib` between the pen and the paper takes away the dot at the beginning and the jump at the end:
  `nib.begin(at)`, then `nib.go(at, |p, first| …)` with `canvas.stroke(&tools.pen(), x, y)` for the first and `stroke_to` for the
  others, `nib.end(…)` and `canvas.stroke_ends()`; `nib.rests` when the pen has not moved for three pictures, so that a dot is
  there before it is lifted. A stroke is one step to undo by itself.
* An undo far back, or a long line that comes again, takes some pictures: `canvas.work()` in every `step`. While `is_behind()`
  the canvas takes nothing. Do not throw away what the hand does then, but keep it in a list and do it afterwards (`Act` and
  `go_on` in `mod.rs`).
* `easel.smooth = true` draws the sheet reduced without hard edges, for a picture of the paper that is not 1:1.
* `tool.lies(p, at, colour, angle)` draws a tool that lies on the paper, with a narrow, dark shadow; `held` is for one in the hand.
* `tools::Tools::new(FEW)` is the tray at the lower edge, `step` says what was asked for as an `Order`. `tools::Crayons` is the box
  with the colours. `also` of the page must name `art::PAINT`. `Order::Look` (the lens is carried over the sheet: `easel.look`)
  and `Order::Dip` (the dish takes the colour of a place) belong to every page with the tray; `with_notes()` adds the pad of
  notes that opens the page's menu for the pen (`Order::Notes`).
* `Canvas::fill_slowly` is the paint tin as a step of its own: like an undo it goes on in `canvas.work()`. `fill` does it at once,
  which takes 50 ms and more on the old console.
* `easel.tool_above` shows the tool on the upper screen, at the end of the line or beside the board (`Laid` in `mod.rs`).
* `noise::Rustle` is the sound of each tool: `begin` when the pen comes down, `go` with the way it went.
* `files::Drawing::of(&canvas, depth)` is the `Body` that goes to the card (a PNG that the DSi edition opens too), `files::open`
  reads it. Do not save while `is_busy()`. When there is no memory for the copy, `begin_here()` gives back that of the undo.
* What is thrown away before it was saved: `Keeper::throw` puts it into the tin as soon as it is on the card, also when the page
  has gone.

## How a thing lies in the drawer

All pictures of the drawer are in one group, `things` (1.2 MB: 32 things in two languages, their shades, the wood). It is loaded
once with the drawer and stays, so that nothing comes late; a thing's own group is asked for when the pen comes down on it, and
has the 0.15 s until the thing is up. When the card is slower, the thing waits in the hand.

A finished toy is carried: when its picture is up, the toy itself takes its place, and the hand sets it down on the mat
(`crates/view/src/screens/carry.rs`). So its picture is a photograph of the toy: `cargo run --release -p ft-table --example photo`,
then `python art/things/make.py solid <name>`. `pic/solid.json` knows where the toy's origin is in it, `CM` in `layout.py` how many
points a centimetre has. What is written on it is written by the drawer (`toy::label`), with the title that plays.

For a thing whose page is a dissolve over its picture (the box, the lens, the paper), a better picture goes like this:

1. Put it to `art/things/pic/<name>.png` in the place of the one that is there (the names are `THINGS` in `art/things/make.py`): seen
   from above, one point to a point of the screen, about as large as the old one, turned by hand a little, light from the upper
   left, clear around it. With words on it: Korean there, English in `<name>.en.png`, same size and turn.
   A toy that can look otherwise when it is put back (`toy::look`): `<name>.1.png` and so on, all cut at the same place.
2. `<name>.shade.png` is the shade it throws, white is dark, 14 points larger on every side. Delete the old one, and it is made
   from the outline; that is enough for everything flat.
3. `python art/things/make.py`, then `cargo run --release -p ft-table --example drawer ko`. When it is turned otherwise than before,
   its model's `turn` says so (`art/things/{paperware,gear,made,toys,toys_b}.py`): with it the thing comes up straight.
4. Another place: `art/things/layout.py`. `cargo test -p ft-table drawer` says whether everything can still be touched and reached.

`shoot <name>` makes the picture again from the model in `art/things`; it writes over the one from step 1.

The drawer remembers places, not lists: each thing with its middle and turn, the lowest first (`Intent::Keep` under
`page::DRAWER`, at most 1 KB). Things that are not in there lie where `layout.py` has put them.

A long recording starts with `Intent::Say` (alone, speed 1). Queue one further piece of the same rate with
`Intent::SayMore` before it ends. `Model::said` counts from the first piece. Once it passes the join, offer the next.

### QR

`qr::new` reads the live camera. `Given::Choose` asks for text back with Add, `Given::File` supplies a picture, and
`Given::Text` prints a code. The volatile clipboard is `qr::copied()`. The camera example uses `Desk::camera` with a generated
400×240 grey image. The cross selects the same keys as the pen via `Board::places`. No URL or network operation follows a scan.

A wireless password is shown only while held. Note offers an explicit choice, initially without the password. Copy and Show QR use only the network name and security type. Shared camera buffers are overwritten and flushed when released, after the device has stopped using them. Buffers still owned by a stuck transfer stay quarantined under the camera driver's existing rules.

### Shared with the booth

Inside the crate, `paint::files::photo` loads a card picture upright as BGR555, `paint::stamps::printed()` supplies the printed
sheet in order, and `paint::letters::points` gives the coverage of a short inscription in the chosen font.

A new picture diary uses `Keeper::note.date` for its first file name when a day is set. Other pages use the clock as before.
