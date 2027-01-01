# 3DS Fliptune

![The music box opens beside the 3DS Fliptune wordmark](docs/images/opening.gif)

**1.1.27** · [QR install](#qr-install) · [Downloads](https://github.com/auseong325-design/3DS-Fliptune/releases) · [Guide](docs/GUIDE.en.md) · [Changes](CHANGELOG.md) · [한국어](README.md)

A homebrew music player for the Nintendo 3DS that plays the songs on your SD card and keeps playing with the lid closed when headphones are in. The drawer holds toys to play with while you listen, along with photos, books and films. The player has 36 themes, and the menus come in 58 languages.

## QR install

Connect your 3DS or 2DS running Luma3DS to the internet. Open **FBI → Remote Install → Scan QR Code**, scan the code below and confirm the installation. Launch Fliptune from the HOME Menu.

![Scan with FBI to install 3DS Fliptune 1.1.27](docs/images/install/fliptune-1.1.27.png)

[Download fliptune.cia](https://github.com/auseong325-design/3DS-Fliptune/releases/download/v1.1.27/fliptune.cia) · 95.2 MiB · The installer may show **1088 (1.4.0)**. The app version is **1.1.27**.

## Choose a download

For the Homebrew Launcher or manual SD card installation, download [fliptune-3ds-1.1.27.zip](https://github.com/auseong325-design/3DS-Fliptune/releases/download/v1.1.27/fliptune-3ds-1.1.27.zip). The original 3DS, 3DS XL and 2DS recognize **374 music extensions**. New 3DS, New 3DS XL and New 2DS XL recognize **383**. See [formats and limits](docs/FORMATS.md#english) for companion files and playback conditions.

For the optional Windows x64 app, extract all of **`fliptune-3ds-windows-1.1.27-x64.zip`** and open `Fliptune-3DS.exe`. Keep the `Support/` folder beside it.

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

During playback choose **Menu → Upper screen → Cover**. The square cover sits in the centre. Each of the 36 themes has new illustrations on either side, with the time, battery and volume beside the cover. Metro FM now has a single moon over the shelves and spectrogram. Several other themes have clearer spacing around the decorations.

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

The distribution plays the AAC-LC core of HE-AAC. High frequencies are reduced and HE-AAC v2 can sound mono. H.264 playback requires a compatible file and the video hardware of a New model. See [additional audio formats](docs/FORMATS.md#additional-3ds-audio-formats) for model and companion file requirements.

## The drawer

Tap **Drawer** at the top of the lower screen and a wooden drawer opens. In it are sixteen toys, among them a cassette, a floppy disk, a disposable camera, a music box and a snow globe, along with crayons, a voice recorder, an envelope of photos, a book, a video tape and a calendar. Tap one to pick it up. Press B to go back. The drawings, photos and mixtapes you make are kept there too.

| Drawer | Cassette | Book |
| :---: | :---: | :---: |
| ![The wooden drawer with its toys](docs/images/en/drawer.png) | ![The cassette with a pencil in its reel](docs/images/en/cassette.png) | ![A book across both screens](docs/images/en/book.png) |

## Installing

All 36 themes are included. Choose Settings → Screen → Theme on the console or F6 on Windows. If an old setting opens a different theme, select it again once.

You need a console with [Luma3DS](https://github.com/LumaTeam/Luma3DS). Pick one of the two files.

- **To start it from the Homebrew Launcher**, copy `fliptune.3dsx` to `/3ds/fliptune/` on the card.
- **To start it from the HOME Menu**, [scan the QR code](#qr-install) or copy `fliptune.cia` to the card and install it with FBI or a similar installer.

Put an album in `Music` at the top of the card. Choose the cover and a song in **Library → Albums** and press A. When updating, keep the `/3ds/Fliptune` folder with your settings and drawer. The app doesn't need a DSP firmware dump (`dspfirm.cdc`).

I’ve used Fliptune on both an original Nintendo 3DS XL and a New Nintendo 3DS XL. In everyday use, including a playback session of over 10 hours, I haven’t encountered any crashes or playback issues. I haven’t run formal performance benchmarks or tested every feature and file format.

Some installers show **1088 (1.4.0)** for the CIA. This keeps the update newer than earlier previews with the same title ID. The application displays **1.1.27**.

## Building

Use **`fliptune-3ds-1.1.27-source.zip`** from [Releases](https://github.com/auseong325-design/3DS-Fliptune/releases) for the console build with its offline inputs. Extract the complete ZIP on a Linux filesystem, including under WSL. Follow the top-level `BUILD.md` to prepare the toolchain. In `w/fliptune/` run `FT_CODECS=free bash tools/rebuild.sh`. It writes `dist/fliptune.3dsx` and `dist/fliptune.cia`.

For a Git clone, use `BUILD.md` at the repository root. The Windows app has a separate **`fliptune-3ds-windows-1.1.27-source.zip`**. See also the [architecture](docs/ARCHITECTURE.md) and [emulator guide](tools/emu/README.md).

## License

[GPL-3.0-only](LICENSE). The decoders, fonts and sounds by other people, and their licenses, are in [NOTICES.md](NOTICES.md). This is a hobby project and has no connection with Nintendo.
