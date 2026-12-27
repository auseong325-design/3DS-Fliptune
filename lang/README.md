# Words of the screens

`words.tsv` is made from the source by `tools/words.py list`: never edit it. Each line is one word or sentence: key, Korean, English, kind, where it is seen, a note. Translate the **meaning**: the Korean is the original, the English shows how short it can be said, and the note says what neither of them tells.

`<code>.tsv` is one language: **key, English, translation**, separated by tabs, UTF-8, one line each, the first line is the heading. `python tools/words.py new de` writes the file with all words that are still missing and keeps those that are there. The codes and names of the languages are in `crates/text/src/tongue.rs`. Do not change the first two columns: the English column is how the tool sees that the source has changed.

**Tone.** A music player of its own, calm and exact. Names and values, not sentences: no advertising, no exclamation marks, no "please", no jokes. Take the words that the 3DS itself and the music programs of the language use (playlist, shuffle, queue, equalizer). Buttons: the form that is usual for buttons in the language (infinitive, noun or polite imperative), the same everywhere. Address nobody; where it cannot be avoided, politely. Capital letters as the language writes them: not Every Word. The same thing has the same name everywhere, also between Drawer and the pages in it.

**Length.** Screens are 320 and 400 points wide, a letter about 6. Aim at the length of the English word, at most 1.6 times that; tabs, keys, days and everything marked *short* or *narrow* stay as short as English. A shorter usual word is better than an exact long one, an abbreviation with a full stop is the last way out. `python tools/words.py fits de` measures the words in points beside Korean and English and names the widest first.

**Places.** `{0}`, `{1}` are filled in by the program: keep each, in the order the language wants. `·`, `%`, arrows, `×` and names of buttons (A, B, X, Y, L, R, ZL, ZR, SELECT) stay. Two blanks after a button stay two.

**Numbers.** Lines of the kind `count` have the forms of the noun beside a number, separated by `|` without blanks, as many and in the order that `Plural` in `tongue.rs` names for the language: English `{0} song|{0} songs`, Russian `{0} песня|{0} песни|{0} песен`, Japanese one form `{0}曲`. All forms are written, also when two are equal. A form that stands for exactly one or two may leave out `{0}`.

**Not translated**: Fliptune, Wi-Fi, QR, SD, DSi, 3DS, MP3 and other names of formats, `A-B`. Typographic signs as the language uses them: its quotation marks, `…` as one sign, `’` as apostrophe where that is usual, a non-breaking blank (U+00A0) where the language wants one before a sign.

**Check**: `python tools/words.py check de` must say `complete` and nothing wrong. If a note is missing or misleading, correct the note in the source before translating.

**Letters.** All letters of the 58 languages are there. Only a new Chinese or Japanese character, or an Arabic form that no word had before, has to be moved into memory: when the test `words_of_the_screens` (`cargo test -p ft-draw`) names one, run `python3 tools/font.py`, once, after the last word.
