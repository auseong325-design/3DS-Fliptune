# 3DS Fliptune

![The music box opens beside the 3DS Fliptune wordmark](docs/images/opening.gif)

**1.1.27** · [Downloads](https://github.com/auseong325-design/3DS-Fliptune/releases) · [Guide](docs/GUIDE.en.md) · [Changes](CHANGELOG.md) · [한국어](README.md)

A homebrew music player for the Nintendo 3DS that plays the songs on your SD card and keeps playing with the lid closed when headphones are in. The drawer holds toys to play with while you listen, along with photos, books and films. There are 28 themes, and the menus come in 58 languages.

![The cover on the upper screen, the song and its controls on the lower one](docs/images/en/play.png)

| Albums | Lyrics | Themes |
| :---: | :---: | :---: |
| ![An album taken out of the box, its songs below](docs/images/en/albums.png) | ![Lyrics with the line that is being sung](docs/images/en/lyrics.png) | ![Choosing a theme from small pictures](docs/images/en/themes.png) |

## Pair with a Windows PC

1. Connect the PC and console to the same private network. In **Fliptune-3DS.exe 1.1.27** on Windows, press **F5** and choose **QR / PIN**. Check the adapter address and PC name if several are in use.
2. On the 3DS, open **Drawer → PC**. To pair without a camera, choose your PC and press **A**. Enter all six digits shown on your PC, including any leading zeroes. Use the touch screen or the D-pad and A. **X** erases a digit. Confirm with **OK** or **START**.
3. To scan a QR code, press **X** on the PC list. While scanning, press **X** again or tap the camera button to switch between the inner and outer cameras. Press **B** to return to the list if the camera is unavailable or the code is hard to read.
4. Choose **Codes match** on the PC only if both screens agree and your console is waiting for approval. An invitation lasts two minutes, with up to 45 seconds to confirm. Open a new invitation after three mistakes or a timeout. Existing pairings carry over.

**PC remote** · Add music to the Windows 3DS Fliptune library in 1.1.27, connect, and press X on the console after any transfer. Play, pause, skip and adjust or mute Fliptune's own volume. Seek is available when the length is known. The level display reflects the value reported by the PC.

Under **Settings → Controls**, choose what happens when you unplug your headphones and whether to use a single-button headset remote. The remote starts off and depends on available system services.

## Cover view and clocks

During playback choose **Menu → Upper screen → Cover**. The square cover sits in the centre. Each of the 28 themes has new illustrations on either side, with the time, battery and volume beside the cover. Metro FM now has a single moon over the shelves and spectrogram. Several other themes have clearer spacing around the decorations.

Choose **Settings → Screen → Screen saver → Water clock** with or without a sleep timer. The upper glass starts at 60 each minute and releases a drop every second. A sleep timer shows the remaining time. When it finishes the same water clock returns to the time of day. The flip clock, water clock and analogue clock have newly drawn numerals.

## Tracks and covers

Tap **Select** in a list, then pick tracks in playback order. Tap **Play** to listen or **Save** to choose a playlist. Pick **New playlist** to name a new one. Press B while choosing the destination to return to the selection. Open a playlist for editing, then drag the handles or hold SELECT and press up or down to reorder it.

Open **Menu → Cover** for the playing song. Choose **Photos** for the song or album and select a photo. Choose **Auto** for that scope to remove the choice. Keep the image at the same location on the card. Fliptune leaves the original files untouched. The player now recognizes more FLAC covers, including front covers among multiple pictures, pictures in comments and progressive JPEGs.

In **Menu → Upper screen → Spectrogram**, the right edge is now. Each division is one second. Low frequencies are at the bottom, high frequencies at the top. Colour shows the strength of the signal. The last eight seconds freeze on pause. Each theme has its own backgrounds for the record shelves and the analyser.

**Dawn 2027** is a New Year postcard. A sailboat crosses the harbour at sunrise. Press the postage stamp to play. **Snowfall 2027** is a snow globe with a clock tower and a train crossing the bridge.

**New models only** · Play Nintendo 64 `.usf` and `.miniusf` tracks. Copy the matching `.usflib` alongside your miniUSF tracks and keep its original name. The library stays out of the song list. Long seeks may take a while.

## What it plays

- Audio files: MP3, AAC, FLAC, Ogg Vorbis, Opus, WMA, ALAC, APE, WavPack, Musepack, DSD, WAV
- Music that is performed by the console: MIDI, tracker modules (MOD, XM, S3M, IT and others), old game and computer music (NSF, SPC, VGM, SID, GSF, PSF and others), and streams taken from games (BRSTM, ADX and others)
- Whole albums in one file: CD images (CUE, CHD) and ZIP, 7Z or RAR. They appear as albums without unpacking anything onto the card.
- From the drawer: photos, books and documents (EPUB, PDF, HWP and others), comics (CBZ), films (MP4, MKV, AVI and others)

See [the end of the guide](docs/GUIDE.en.md#files-it-opens) for extensions and files that need conversion. Some heavy files skip on an old 3DS or won't play there. When a file won't play, the app says why and goes on to the next song.

The public build supports 289 audio extensions on New models and 287 on older models. For patent reasons, this build leaves out some decoders. HE-AAC files play but sound dull, because the treble is left out, and H.264 films play only on New models. [Formats](docs/FORMATS.md#public-and-full-builds) lists everything that is missing. The local `FT_CODECS=audio` option adds HE-AAC SBR and PS, WMA Pro and WMA Lossless. To build with every decoder, run `FT_CODECS=all bash build-app.sh`.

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

Some installers show **1088 (1.4.0)** for the CIA. This keeps the update newer than earlier previews with the same title ID. The application displays **1.1.27**.

## Building

Build on a Linux filesystem, including under WSL. For a fresh clone, follow `BUILD.md` from the root for the exact versions and setup commands. You need devkitARM, libctru 2.7.0, citro3d, zlib for 3DS and the Rust version named in [rust-toolchain.toml](rust-toolchain.toml). Also check out the [libctru](https://github.com/devkitPro/libctru) 2.7.0 source in `~/ctr/libctru`. The build reads `~/ctr/libctru/libctru/source/services/csnd.c`. Check out [OpenDSP](https://github.com/Cellenseres/OpenDSP) at commit `7302b7a` into `~/ctr/opendsp` and run `make` once in its `library` folder.

```sh
bash codec/fetch.sh        # sources of the decoders
./build-app.sh             # dist/fliptune.3dsx
bash tools/cia/get.sh      # the programs that pack a .cia, once
./build-app.sh cia         # dist/fliptune.cia as well
```

`cargo test` runs on the PC. Most developer documents are in Korean, including [ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the sources fit together, and [tools/emu](tools/emu/README.md) how to run the app in an emulator. [probe](probe/README.md) is the small app that measured what the consoles can do before the player was written.

## License

[GPL-3.0-only](LICENSE). The decoders, fonts and sounds by other people, and their licenses, are in [NOTICES.md](NOTICES.md). This is a hobby project and has no connection with Nintendo.
