# SPDX-License-Identifier: GPL-3.0-only
"""python -m unittest discover -s tools -p test_rights.py"""
import hashlib
import tempfile
import unittest
from unittest.mock import patch
from pathlib import Path

import rights


class Rights(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.notices = rights.read(rights.ROOT / "NOTICES.md")

    def test_codec_credits_match_the_settings(self):
        prefix = "credit missing in notices or settings for "
        def missing(notices):
            return [s[len(prefix):] for s in rights.inventory(rights.ROOT, notices) if s.startswith(prefix)]
        self.assertEqual(missing(self.notices), [])
        self.assertIn("missing licence or reference Codec-127.md",
                      list(rights.inventory(rights.ROOT, self.notices.replace("licenses/Codec-127.md", ""))))
        for key in ("HVL", "MDX", "vgmstream", "ASAP", "QSound HLE", "libmpegh"):
            self.assertIn(key, missing(self.notices.replace(key, "")))

    def test_new_link_inputs(self):
        path = self.root / "link.map"
        path.write_text("LOAD libother.a\n0x00100000 ff_other_decoder\nlibfliptune_app.a(another.o)\n",
                        encoding="utf-8", newline="\n")
        issues = list(rights.link(rights.ROOT, self.notices, path))
        self.assertIn("check linker input libother.a", issues)
        self.assertIn("check decoder ff_other_decoder", issues)
        self.assertIn("unreviewed archive member libfliptune_app.a(another.o)", issues)

    def test_decoder_inventory_matches_the_edition(self):
        path = self.root / "link.map"
        path.write_text("0x00100000 ff_wmapro_decoder\n0x00100004 ftv_ff_h264_decoder\n", encoding="utf-8")
        for choice in ["free", "audio", "all"]:
            with patch.dict("os.environ", FT_CODECS=choice):
                issues = set(rights.link(rights.ROOT, self.notices, path))
            self.assertEqual("check decoder ff_wmapro_decoder" in issues, choice == "free")
            self.assertEqual("check decoder ff_wmalossless_decoder" in issues, choice != "free")
            self.assertEqual("check decoder ftv_ff_h264_decoder" in issues, choice != "all")
            for symbol in ["ff_eac3_decoder", "ftv_ff_vc1_decoder"]:
                self.assertEqual("check decoder " + symbol in issues, choice == "all")
            self.assertIn("check decoder ff_aac_decoder", issues)

    def test_new_crate_and_art(self):
        for lock in ("Cargo.lock", "tools/clips/Cargo.lock"):
            p = self.root / lock
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text('[[package]]\nname="ft-extra"\nversion="1"\n', encoding="utf-8", newline="\n")
        for name in ("licenses/Inputs.md", "crates/view/src/sheets.rs", "codec/build.sh", "codec/video/build.sh"):
            p = self.root / name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.touch()
        (self.root / "art/new-page").mkdir(parents=True)
        (self.root / "assets").mkdir()
        (self.root / "assets/extra.fts").touch()
        issues = list(rights.inventory(self.root, self.notices))
        self.assertIn("unlisted crate ft-extra", issues)
        self.assertIn("missing lazyusf2 source or input NOTICE.txt", issues)
        self.assertIn("missing licence or reference lazyusf2.txt", issues)
        self.assertIn("missing licence or reference Codec-127.md", issues)
        for name in rights.AUDIO_NOTICES.values():
            self.assertIn("check additional audio notice " + name, issues)
        self.assertIn("check art directory new-page", issues)
        self.assertIn("check asset assets/extra.fts", list(rights.assets(self.root, self.notices, None)))

    def test_theme_packs_and_romfs(self):
        romfs = self.root / "romfs"
        notices = "`art: wheel`"
        for root, fonts in ((self.root, "assets/fonts"), (romfs, "fonts")):
            (root / "assets").mkdir(parents=True)
            (root / fonts).mkdir()
            (root / "assets/credits").mkdir()
            for letter in "ABCDEF":
                (root / "assets/credits" / f"{letter}.mp3").touch()
            for font in rights.FONTS:
                (root / fonts / f"{font}.ftf").touch()
            for name in ("midi.bank", "han.bin", "kana.bin", "strokes.bin", "wheel.ftg", "wheel.fts"):
                (root / "assets" / name).touch()
        self.assertEqual(list(rights.assets(self.root, notices, romfs)), [])
        (self.root / "assets/wheel.fts").unlink()
        (romfs / "assets/wheel.ftg").unlink()
        (romfs / "assets/credits/F.mp3").unlink()
        (romfs / "assets/other.ftg").touch()
        (romfs / "assets/stamp-001.png").touch()
        self.assertCountEqual(rights.assets(self.root, notices, romfs), [
            "check asset assets/wheel.fts",
            "check packaged RomFS file assets/wheel.ftg",
            "check packaged RomFS file assets/credits/F.mp3",
            "check packaged RomFS file assets/other.ftg",
            "check packaged RomFS file assets/stamp-001.png",
        ])

    def test_example_card_inputs(self):
        # A different file in an existing card directory needs its own review.
        inputs = rights.read(rights.ROOT / "licenses/Inputs.md")
        for path in rights.ROOT.glob("art/*/card/**/*"):
            if path.is_file():
                name = path.relative_to(rights.ROOT).as_posix()
                if rights.private_example(name, path.read_bytes()):
                    self.assertNotIn(name, inputs)
                    self.assertFalse(rights.private_example(name, b"changed"))
                    continue
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                self.assertIn(f"| `{name}` | {digest} |", inputs)

    def test_private_examples(self):
        (self.root / "w/fliptune/art/globe/card").mkdir(parents=True)
        self.assertIn("private example card in export", list(rights.public_tree(self.root)))

    def test_private_paths(self):
        for path in ("/" + "home/example", "C:" + chr(92) + "Users" + chr(92) + "example", "/mnt/" + "c/example"):
            for encoding in ("utf-8", "utf-16-le"):
                self.assertTrue(rights.private_paths(b"!" + path.encode(encoding)))
        self.assertFalse(rights.private_paths(b"sdmc:/3ds/Fliptune"))
        self.assertFalse(rights.private_paths(b"http://sourceforge.net/" + b"users/benjihan"))
        self.assertTrue(rights.private_paths(b"/" + b"Users/other"))
        (self.root / "TASTE.md").touch()
        self.assertEqual(len(list(rights.public_tree(self.root))), 1)

    def test_languages(self):
        rom = self.root / "romfs"
        (self.root / "assets").mkdir()
        (rom / "words").mkdir(parents=True)
        (rom / "words/all.txt").write_text("en\nko\nunknown\n", encoding="ascii")
        (rom / "words/extra.ftw").touch()
        issues = list(rights.assets(self.root, "`words: fr`", rom))
        self.assertIn("check language index", issues)
        self.assertIn("check packaged RomFS file words/fr.ftw", issues)
        self.assertIn("check packaged RomFS file words/extra.ftw", issues)
