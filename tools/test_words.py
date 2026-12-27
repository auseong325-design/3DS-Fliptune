#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""python -m unittest tools/test_words.py"""
import os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import words


def table(*lines):
    return "\n".join(["key\tEnglish\tGerman", *lines]) + "\n"


class Words(unittest.TestCase):
    def test_key(self):
        """The same numbers as in crates/text/src/words.rs"""
        self.assertEqual(words.key("곡", "Songs"), 0x40F520F0)
        self.assertEqual(words.key("5월", "May"), 0xCD07294D)
        self.assertEqual(words.key("5월", "May", "short"), 0xB87E6BE0)

    def test_two_workers(self):
        before = table("# term: song = Lied", "01\tSong\tLied", "02\tAlbum\t", "03\tQueue\tSchlange", "04\tStar\tStern")
        # one repairs a word and has a new one; the other translates what was missing and repairs another
        one = table("# term: song = Lied", "01\tSong\tTitel", "02\tAlbum\t", "03\tQueue\tSchlange", "04\tStar\tStern", "05\tBook\tBuch", "06\tPen\t")
        other = table("# term: song = Lied", "# term: pen = Stift", "01\tSong\tLied", "02\tAlbum\tAlbum", "03\tQueue\tWarteliste", "04\tStar\t", "05\tBook\t", "06\tPen\tStift")
        both = table("# term: song = Lied", "# term: pen = Stift", "01\tSong\tTitel", "02\tAlbum\tAlbum", "03\tQueue\tWarteliste", "04\tStar\tStern", "05\tBook\tBuch", "06\tPen\tStift")
        self.assertEqual(words.settled(before, one, other), both)
        self.assertEqual(words.settled(before, before, before), before)

    def test_a_sentence_that_begins_with_a_button(self):
        self.assertEqual(words.sided("A מתחבר ל־TENA"), "\u200fA מתחבר ל־TENA")
        for same in ("לחיצה על A", "B  ביטול", "X rotates", "Aを押す", "3DS", ""):
            self.assertEqual(words.sided(same), same)

    def test_search_fits_a_whole_row_in_one_language(self):
        a, b, *rest = [words.key(*w) for w in words.KINDS]
        good = {"de": {a: "Notizzettel", b: "Z"}, "fr": {a: "N", b: "Papier"}}
        row = words.search_row(good, (), "small")
        self.assertEqual((row[a], row[b]), ("Notizzettel", "Z"))
        self.assertEqual(row[rest[0]], "Draw")
        self.assertEqual(words.search_row(good, ["fr"], "small")[a], "N")

    def test_no_page_is_exempt_from_fit_checks(self):
        for _, (page, word, *_) in words.rows(os.path.join(words.ROOT, "tools/fits.tsv")):
            self.assertNotIn("*", (page, word))

    def test_kinds_too_long_together(self):
        """The kinds of the search page are wrong only together: the longest is left out, and the build goes on."""
        wrong = []
        found = words.collect(wrong)
        kinds = {f"{words.key(*w):08x}": w[1] for w in words.KINDS}
        lines = [f"{k}\t{en}\t{'Notizzettelchen' if en == 'Sticky' else 'Zettel' + 'abcdefg'[i]}" for i, (k, en) in enumerate(kinds.items())]
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "de.tsv"), "w", encoding="utf-8") as f:
                f.write(table(*lines))
            before, words.LANG = words.LANG, folder
            try:
                good = words.packable(wrong, found)["de"]
            finally:
                words.LANG = before
        self.assertEqual(len(wrong), 1)
        self.assertEqual(sorted(set(kinds.values()) - {found[k].en for k in good}), ["Sticky"])


if __name__ == "__main__":
    unittest.main()
