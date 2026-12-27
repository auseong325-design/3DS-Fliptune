# 3DS Fliptune

A homebrew music player for the Nintendo 3DS that plays the songs on your SD card and keeps playing with the lid closed when headphones are in. The drawer holds toys to play with while you listen, along with photos, books and films.

[Guide](docs/GUIDE.en.md) · [한국어](README.md)

![The cover on the upper screen, the song and its controls on the lower one](docs/images/en/play.png)

| Albums | Lyrics | Themes |
| :---: | :---: | :---: |
| ![An album taken out of the box, its songs below](docs/images/en/albums.png) | ![Lyrics with the line that is being sung](docs/images/en/lyrics.png) | ![Choosing a theme from small pictures](docs/images/en/themes.png) |

There are 26 themes, and the menus come in 58 languages.

## What it plays

- Audio files: MP3, AAC, FLAC, Ogg Vorbis, Opus, WMA, ALAC, APE, WavPack, Musepack, DSD, WAV
- Music that is performed by the console: MIDI, tracker modules (MOD, XM, S3M, IT and others), old game and computer music (NSF, SPC, VGM, SID, GSF, PSF and others), and streams taken from games (BRSTM, ADX and others)
- Whole albums in one file: CD images (CUE, CHD) and ZIP, 7Z or RAR. They appear as albums without unpacking anything onto the card.
- From the drawer: photos, books and documents (EPUB, PDF, HWP and others), comics (CBZ), films (MP4, MKV, AVI and others)

See [the end of the guide](docs/GUIDE.en.md#files-it-opens) for extensions and files that need conversion. Some heavy files skip on an old 3DS or won't play there. When a file won't play, the app says why and goes on to the next song.

The public build opens files with 286 audio extensions. For patent reasons, this build leaves out some decoders. HE-AAC files play but sound dull, because the treble is left out, and H.264 films play only on New models. [Formats](docs/FORMATS.md#public-and-full-builds) lists everything that is missing. To build with every decoder, run `FT_CODECS=all bash build-app.sh`.

## The drawer

Tap **Drawer** at the top of the lower screen and a wooden drawer opens. In it are sixteen toys, among them a cassette, a floppy disk, a disposable camera, a music box and a snow globe, along with crayons, a voice recorder, an envelope of photos, a book, a video tape and a calendar. Tap one to pick it up. Press B to go back. The drawings, photos and mixtapes you make are kept there too.

| Drawer | Cassette | Book |
| :---: | :---: | :---: |
| ![The wooden drawer with its toys](docs/images/en/drawer.png) | ![The cassette with a pencil in its reel](docs/images/en/cassette.png) | ![A book across both screens](docs/images/en/book.png) |

## Installing

You need a console with [Luma3DS](https://github.com/LumaTeam/Luma3DS). Pick one of the two files.

- **To start it from the Homebrew Launcher**, copy `fliptune.3dsx` to `/3ds/fliptune/` on the card.
- **To start it from the HOME Menu**, copy `fliptune.cia` anywhere on the card and install it with FBI or a similar installer.

Put an album in `Music` at the top of the card. Choose the cover and a song in **Library → Albums** and press A. When updating, keep the `/3ds/Fliptune` folder with your settings and drawer. The app doesn't need a DSP firmware dump (`dspfirm.cdc`).

A preview ran on an original 3DS XL and a New 3DS XL on 26 December 2026. The final builds have only been tested on PC and in Azahar. The 2DS family is untested, and the `.cia` has only been tried in the emulator. Copy anything important from the card to a PC first.

## Building

Build on a Linux filesystem, including under WSL. For a fresh clone, follow `BUILD.md` from the root for the exact versions and setup commands. You need devkitARM, libctru 2.7.0, citro3d, zlib for 3DS and the Rust version named in [rust-toolchain.toml](rust-toolchain.toml). Also check out the [libctru](https://github.com/devkitPro/libctru) 2.7.0 source in `~/ctr/libctru`. The build reads `~/ctr/libctru/libctru/source/services/csnd.c`. Check out [OpenDSP](https://github.com/Cellenseres/OpenDSP) at commit `7302b7a` into `~/ctr/opendsp` and run `make` once in its `library` folder.

```sh
bash codec/fetch.sh        # sources of the decoders
./build-app.sh             # dist/fliptune.3dsx
bash tools/cia/get.sh      # the programs that pack a .cia, once
./build-app.sh cia         # dist/fliptune.cia as well
```

`cargo test` runs on the PC. The documents for developers are mostly in Korean: [ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the sources fit together, and [tools/emu](tools/emu/README.md) how to run the app in an emulator. [probe](probe/README.md) is the small app that measured what the consoles can do before the player was written.

## License

[GPL-3.0-only](LICENSE). The decoders, fonts and sounds by other people, and their licenses, are in [NOTICES.md](NOTICES.md). This is a hobby project and has no connection with Nintendo.
