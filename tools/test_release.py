# SPDX-License-Identifier: GPL-3.0-only
"""python3 -m unittest discover -s tools -p test_release.py"""
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import release
import rights
import source


class Release(unittest.TestCase):
    def test_no_private_inputs(self):
        for name in (".git/logs/HEAD", "docs/TASTE.md", "docs/STATUS.md", "docs/CHECK.md",
                     "tools/pub.sh", "tools/public.py", "tools/mine.sh", "docs/reports/results.md", "lang/example.md", "art/viewer/card/DCIM/1.MPO",
                     "tools/desk/drawer/voice.wav", "crates/books/Resume.md", "dist/fliptune.elf"):
            self.assertFalse(source.project(Path(name)), name)
        for name in ("crates/photo/native/wuffs.inc", "codec/arm.sh", "codec/render/gme/LICENSE",
                     "art/keys/sounds.py", "docs/GUIDE.ko.md", "lang/ja.tsv", "tools/chip/build.rs",
                     "tools/codecs/psf2_vectors.py", "tools/codecs/bench.c", "crates/media/src/stream/bank/nw/tests/jaudio.rs"):
            self.assertTrue(source.project(Path(name)), name)

    def test_reproducible_zip_and_fat_names(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            path = root / "original"
            path.write_bytes(b"input")
            for name in ("one", "two"):
                release.bundle({"dir/file": path}, root / (name + ".zip"), root / name)
                self.assertEqual((root / name / "dir/file").read_bytes(), b"input")
            self.assertEqual((root / "one.zip").read_bytes(), (root / "two.zip").read_bytes())
            with self.assertRaises(ValueError):
                release.bundle({"A": path, "a": path}, root / "fat.zip", root / "fat")

    def test_account_without_a_path(self):
        with patch.dict("os.environ", FT_PRIVATE_ACCOUNT="example_user"):
            for codec in ("utf-8", "utf-16-le"):
                self.assertTrue(rights.private_paths(b"!" + "Example_User".encode(codec)))

    def test_reading_outlines(self):
        import hashlib
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            face = folder / "Serif.otf"
            face.write_bytes(b"original")
            digest = hashlib.sha256(face.read_bytes()).hexdigest()
            with patch("batang.FACES", [(face.name, digest)]):
                self.assertEqual(source.reading_fonts(folder), {"fonts/reading/Serif.otf": face})
                face.write_bytes(b"changed")
                with self.assertRaises(ValueError):
                    source.reading_fonts(folder)
                face.unlink()
                with self.assertRaises(FileNotFoundError):
                    source.reading_fonts(folder)

    def test_user_guides_match_format_tables(self):
        # The scanner checks FORMATS.md in ft-library. Keep the short lists in sync.
        formats = Path("docs/FORMATS.md").read_text(encoding="utf-8")

        def column(start):
            rows = formats.split(start, 1)[1].splitlines()[2:]
            return [row.split("|")[2].split() for row in rows[:rows.index("")]]

        rest = column("| Other files | Endings |")
        additions = column("| Additional audio | Endings |")
        music = set(sum(column("| Kind | Endings |") + rest[:2] + additions, []))
        movies = set(rest[3])
        for code, readme in [("ko", "README.md"), ("en", "README.en.md")]:
            guide = Path(f"docs/GUIDE.{code}.md").read_text(encoding="utf-8")
            rows = re.findall(r"^\*\*[^*]+\*\* ([a-z0-9_+ ]+)$", guide, re.M)
            by_first = {row.split()[0]: row.split() for row in rows}
            groups = "mp3 tta ac3 amr brstm mod mid nsf".split()
            self.assertCountEqual(sum((by_first[k] for k in groups), []), music)
            self.assertCountEqual(by_first["mp4"], movies)
            self.assertCountEqual(by_first["mdz"], column("| One file, one album |")[2])
            self.assertIn(str(len(music)), Path(readme).read_text(encoding="utf-8"))
            for count in (len(music), len(movies)):
                self.assertIn(str(count), guide)

    def test_stars_from_included_extract(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for name in ("art/savers/hyg.csv", "art/savers/stars.py"):
                self.assertTrue(source.project(Path(name)))
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(name, root / name)
            table = Path("crates/view/src/scene/saver/stars.rs")
            (root / table).parent.mkdir(parents=True)
            subprocess.run([sys.executable, "art/savers/stars.py"], cwd=root, check=True)
            self.assertEqual((root / table).read_bytes(), table.read_bytes())

    def test_fits_samples(self):
        self.assertEqual(len(dict(source.samples())), 82)
        for path in ("crates/video/tests/made/mod.rs", "crates/books/tests/data/hwp-copy.hwp",
                     "crates/books/tests/data/hwp-password.hwp"):
            self.assertTrue(source.project(Path(path)))
        self.assertFalse(source.project(Path("crates/books/tests/data/stray.pdf")))

    def test_local_links(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            guide = root / "page.md"
            guide.write_text("[other](../other.md#title) [web](https://example.org) ![cover](pictures/1.png)")
            files = {"docs/page.md": guide, "other.md": root / "other.md"}
            files["other.md"].write_text("[here](#title)")
            with self.assertRaisesRegex(ValueError, "docs/pictures/1.png"):
                release.check_links(files)
            files["docs/pictures/1.png"] = root / "1.png"
            release.check_links(files)

    def test_no_page_leads_out_of_the_archive(self):
        with tempfile.TemporaryDirectory() as d:
            files = release.readable(Path(d))
            self.assertIn("docs/GUIDE.ko.md", files)
            name = "docs/images/opening.gif"
            self.assertTrue(source.project(Path(name)))
            self.assertIn(name, files)
            for readme in ("README.md", "README.en.md"):
                self.assertEqual(files[readme].read_text(encoding="utf-8").count(name), 1)
            from PIL import Image
            with Image.open(files[name]) as opening:
                self.assertEqual(opening.size, (512, 336))
                self.assertEqual(opening.n_frames, 78)
                opening.seek(opening.n_frames - 1)
                opening.load()
            self.assertIn("tools/usf/README.md", files)
            self.assertIn("codec/render/hively/README.md", files)
            for engine in ("atari", "psf2", "sega", "qsf"):
                self.assertIn(f"codec/render/{engine}/README.md", files)
            for upstream, name in rights.AUDIO_NOTICES.items():
                self.assertEqual(files["licenses/" + name].read_bytes(), (Path("codec") / upstream).read_bytes())
            self.assertEqual(files["licenses/HivelyTracker.txt"].read_bytes(),
                             Path("codec/render/hively/LICENSE").read_bytes())

    def test_public_architecture(self):
        with tempfile.TemporaryDirectory() as d:
            docs = release.documents(Path(d))
            text = docs["docs/ARCHITECTURE.md"].read_text(encoding="utf-8")
            self.assertIn("## 6. ", text)
            for private in ("TASTE.md", "STATUS.md", "tools/pub.sh"):
                self.assertNotIn(private, text)

    def test_missing_titles(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "bad.3dsx"
            path.write_bytes(b"3DSX" + bytes(40))
            with self.assertRaises(ValueError):
                release.check_titles(path)
