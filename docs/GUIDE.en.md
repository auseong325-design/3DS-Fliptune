# 3DS Fliptune guide

All 36 themes are included. Choose Settings → Screen → Theme on the console or F6 on Windows. If an old setting opens a different theme, select it again once.

## Cover view and clocks

During playback choose **Menu → Upper screen → Cover**. The square cover sits in the centre. Each of the 36 themes has new illustrations on either side, with the time, battery and volume beside the cover. Metro FM now has a single moon over the shelves and spectrogram. Several other themes have clearer spacing around the decorations.

Choose **Settings → Screen → Screen saver → Water clock** with or without a sleep timer. The upper glass starts at 60 each minute and releases a drop every second. A sleep timer shows the remaining time. When it finishes the same water clock returns to the time of day. The flip clock, water clock and analogue clock have newly drawn numerals.

## Tracks and covers

Tap **Select** in a list, then pick tracks in playback order. Tap **Play** to listen or **Save** to choose a playlist. Pick **New playlist** to name a new one. Press B while choosing the destination to return to the selection. Open a playlist for editing, then drag the handles or hold SELECT and press up or down to reorder it.

Open **Menu → Cover** for the playing song. Choose **Photos** for the song or album and select a photo. Choose **Auto** for that scope to remove the choice. Keep the image at the same location on the card. Fliptune leaves the original files untouched. The player now recognizes more FLAC covers, including front covers among multiple pictures, pictures in comments and progressive JPEGs.

In **Menu → Upper screen → Spectrogram**, the right edge is now. Each division is one second. Low frequencies are at the bottom, high frequencies at the top. Colour shows the strength of the signal. The last eight seconds freeze on pause. Each theme has its own backgrounds for the record shelves and the analyser.

**Dawn 2027** is a New Year postcard. A sailboat crosses the harbour at sunrise. Press the postage stamp to play. **Snowfall 2027** is a snow globe with a clock tower and a train crossing the bridge.

[Start](../README.en.md) · [한국어](GUIDE.ko.md)

[Installing](#installing) · [Files on the card](#files-on-the-card) · [Buttons](#buttons) · [Playing](#playing) · [With the lid closed](#with-the-lid-closed) · [Library and queue](#library-and-queue) · [Search](#search) · [Lyrics and sound](#lyrics-and-sound) · [Themes and screens](#themes-and-screens) · [The drawer](#the-drawer) · [Toys](#toys) · [Photos and books](#photos-and-books) · [Films](#films) · [Connecting a PC](#connecting-a-pc) · [What it keeps on the card](#what-it-keeps-on-the-card) · [When something is wrong](#when-something-is-wrong) · [Files it opens](#files-it-opens)

## Installing

The console needs Luma3DS. Back up the card before updating and keep your settings and drawer in `/3ds/Fliptune/`. The app shows **1.1.27** and the CIA installer can show **1088 (1.4.0)**.

To install directly to the HOME Menu, connect the console to the internet. Open **FBI → Remote Install → Scan QR Code**, scan the code below and confirm the installation.

![Scan with FBI to install 3DS Fliptune 1.1.27](images/install/fliptune-1.1.27.png)

For manual installation, download [fliptune.cia](https://github.com/auseong325-design/3DS-Fliptune/releases/download/v1.1.27/fliptune.cia) or get `fliptune-3ds-1.1.27.zip` from [Releases](https://github.com/auseong325-design/3DS-Fliptune/releases) and pick one of the two files below. For Windows sync, extract all of `fliptune-3ds-windows-1.1.27-x64.zip` and open `Fliptune-3DS.exe`.

| | `fliptune.3dsx` | `fliptune.cia` |
|---|---|---|
| Installation | Copy it to `/3ds/fliptune/` | Install it with FBI or a similar installer |
| Launch from | Homebrew Launcher | HOME Menu |
| On closing | Back to the Homebrew Launcher | Back to the HOME Menu |
| Updating | Copy the new file over the old one | Install the new `.cia` on top |

Both are the same player. They share the folder `/3ds/Fliptune`, so your settings, favorites and drawer are there whichever one you start. Once it is installed, the `.cia` file itself can go.

Back up `/3ds/Fliptune/` before installing. Keep that folder when updating. Replace only the file `/3ds/fliptune/fliptune.3dsx` for the Homebrew Launcher edition.

I’ve used Fliptune on both an original Nintendo 3DS XL and a New Nintendo 3DS XL. In everyday use, including a playback session of over 10 hours, I haven’t encountered any crashes or playback issues. I haven’t run formal performance benchmarks or tested every feature and file format.

## Files on the card

**New models only** · Play Nintendo 64 `.usf` and `.miniusf` tracks. Copy the matching `.usflib` alongside your miniUSF tracks and keep its original name. The library stays out of the song list. Long seeks may take a while.

```text
top of the card/
├─ 3ds/fliptune/fliptune.3dsx
├─ Music/
│  └─ The Way Home/
│     ├─ 01 The Last Bus of Summer.flac
│     ├─ 01 The Last Bus of Summer.lrc
│     └─ cover.jpg
├─ Books/Last Ferry.epub
├─ Pictures/trip.jpg
└─ Videos/
   ├─ rooftop.avi
   └─ rooftop.srt
```

To try one album, make a `Music` folder at the top of the card and put the album in it. Start the app and choose its cover in **Library → Albums**. Pick a song on the lower screen and press A. Tap the title at the foot of the screen to go to **Play**.

The app checks for changed folders each time it starts. You can listen to the first songs it finds while it reads the rest.

- It looks outside `Music` too. It skips files and folders starting with a dot and some folders at the top of the card, including `Nintendo 3DS`, `luma`, `DCIM`, `cias`, `gm9`, `private` and `_nds`. For music or films inside `/3ds`, use `/3ds/Fliptune/music` or `/3ds/Fliptune/video`.
- It searches up to 12 levels deep and 8,000 folders in all. It lists up to 20,000 songs, 256 playlists and 2,000 films.
- For the cover it takes the picture inside the song first. Then it looks in the same folder for a picture with `cover`, `folder`, `front`, `album`, `표지`, `앨범` or `커버` in its name. If there's just one picture, any name will do.
- MIDI files play with the instruments that come with the app. Put `song.sf2` beside `song.mid` for one song, `soundfont.sf2` in the same folder for a set of songs, or `/3ds/Fliptune/soundfont.sf2` for all songs. `.sf3` works too.

## Buttons

These are the defaults. The slider on the side of the console sets the volume.

| Button | Play | Library |
|---|---|---|
| A | Play or pause | Open or play |
| B | Go to Library | Back one step |
| X | Menu | Choose a list |
| Y | Search | Search |
| Left, right | Previous or next song | One album or screen at a time |
| Up, down | Queue | One line at a time |
| SELECT | Add to or remove from Favorites | Play next or undo that choice |

- **L and R** go to the previous and next songs. Hold to skip in steps of 5 seconds, increasing to 30 seconds. When choosing a theme or a button assignment, L and R turn pages.
- On a **New 3DS**, ZL and ZR work like L and R. Push the C Stick left or right on Play to skip 5 seconds, or up and down in Library to scroll.
- Tap **START** to turn both screens off. The first touch or press of A just wakes them. Hold START for a second to lock the buttons and again for a second to unlock them.
- Press **HOME** to leave or close the app. Music pauses on the HOME Menu and resumes when you return if you leave the headphones as they were.

**Settings → Controls** lets you change the Play screen buttons and shoulder buttons. B and START stay the same. With **Main hand → Left**, L plays or pauses. In Library, left goes back and right opens the selection.

## Playing

![The play screen](images/en/play.png)

- Tap the star beside the title to add or remove a favorite. **Repeat** cycles through **Off → All → One**. **Shuffle** mixes up the order.
- Drag the bar under the title to move through the song. To cancel, slide the stylus well above or below the bar before lifting it.
- **Previous** restarts the song. Press it in the first 3 seconds to go back a song if there is one.
- Choose **Menu → A-B repeat** once at the start and again at the end of the part you want to hear. Leave at least a quarter of a second between them. Choose it a third time to stop looping.
- Under **Menu → Sleep timer**, choose **After this song**, 15, 30, 60 or 90 minutes. Drag along the scale to set any time from 1 to 90 minutes.
- In **Menu → Song info**, tap the artist, album or folder to open that list. Renaming under **File** changes the actual file on the card and the matching `.lrc` beside it.
- The app remembers where you stopped. To hear music as soon as it opens, turn on **Settings → Controls → Play on startup**.

## With the lid closed

Plug in your headphones, **wait at least a second** and close the lid while music is playing. L and R still work. If they get pressed in your bag, turn off **Settings → Controls → L/R when closed**.

**Settings → Controls → Pause on unplug** is on by default. Unplugging your headphones pauses playback. Plugging them back in never resumes it automatically. Turn this setting off to keep listening through the speakers while the lid is open. Closing the lid without headphones or unplugging them with the lid closed always pauses playback. Open the lid and press A on the Play screen to listen again.

**Settings → Controls → Headset remote** is off by default. Plug in a compatible wired headset with a single button and turn this setting on. The app powers the microphone to detect button presses. The console samples sound into temporary memory. The app never reads those samples or saves a recording.

- Press once to play or pause. Press twice quickly for the next track or three times for the previous track, even in the middle of a song.
- If you pause with the remote while the lid is closed, press again within 60 seconds to resume. After that, the usual sleep rules apply.
- The remote does not control music during recordings, videos, alarms or the credits. Your console and launch environment must support the `cdc:CHK` and `mic:u` services. Compatibility on real hardware is still unverified.

## Library and queue

![Choosing what to hear next in Albums](images/en/albums.png)

Tap **Library** again or press X to choose **Albums, Songs, Artists, Genres, Folders, Playlists, Favorites** or **Recent**. The Circle Pad flips through albums quickly.

- Start a song and its list becomes the **Queue**. To put a song just after the current one, tap **Next** on its row or press SELECT. Tap **Added** to undo.
- In **Queue**, drag the handle on the right to move a song. Swipe left to remove any song except the one playing. You can also tap **Remove** above the selected song. In Queue or an open playlist, hold SELECT and press up or down to move a song, or left to remove it (right in right-to-left languages). In Queue, moves land after the playing song. Tap SELECT alone for **Next**. **Save** makes a playlist of up to 5,000 songs.
- Start a fresh list with **Playlists → New playlist**. Open a list, choose **Edit → Add**, pick songs and press **Done**. New lists go into `/3ds/Fliptune/lists` as `.m3u8`. Existing playlists such as `.m3u`, `.pls` and `.wpl` appear alongside them.
- In **Folders**, swipe a song left and confirm **Throw away?** to move the actual song and its matching `.lrc` to the bin. Use **Drawer → Bin → Restore** to get them back.

### Play a selection

1. Tap **Select** above a song list or search results. With buttons, press **X**, highlight **Select** and press **A**. This also works on the wheel.
2. Tap songs once or use the D-pad and **A**. The numbers show playback order. Tap again to unselect. **All** appends this list, skipping duplicates and unreadable songs. Use X to switch shelves or Y to search. Pick up to 5,000 songs.
3. Press **Play** or **SELECT** to open the queue and start with the first pick. This replaces the queue, including Play Next. Shuffle and repeat-one switch off. Repeat-all stays as set. **Cancel** keeps the old queue.
4. Use **Save** in the queue to name a playlist under `/3ds/Fliptune/lists/`. Save long lists before leaving the app.

## Search

![Finding a song by part of its title](images/en/search.png)

Press Y and type part of a title, artist or album. Try `bus` for The Last Bus of Summer. You can search Japanese kana in romaji, Chinese characters in pinyin and Korean by initial consonants (`ㅇㄹ` for 여름).

Results appear on the upper screen. Move with up and down. Press A to open or play, X or SELECT to play next. Tap **Show** to pick directly on the lower screen.

## Lyrics and sound

![Lyrics following the song](images/en/lyrics.png)

Put a matching `.lrc` beside the song and tap **Lyrics** on Play. The app also reads lyrics inside the song. If only some lines have times, only those lines appear. Tap a timed line to jump to it. Four seconds after you scroll by hand, the words follow the song again.

For CD+G, put `song.cdg` next to `song.mp3` or put both in the same folder inside a ZIP. Open **Lyrics**. The picture follows the sound on the upper screen, including after a jump. If you also have `song.lrc`, its lines remain on the touch screen. Keep the names together when renaming or moving the files. The picture file can run for up to ten minutes.

- In **Menu → Equalizer**, press X to choose **Bass, Treble, Vocal, Late night, Headphones** or **Speakers**. Drag the ten bars for **Custom**. A switches the equalizer on or off.
- Set **Settings → Sound → Volume leveling** to **Song** or **Album** to even out loud and quiet music. The app uses ReplayGain values when present. Otherwise it measures songs as you listen all the way through. For an album it needs every song.
- **Settings → Sound → Sound mode** offers **Radio, Tape, 8-bit** and **Karaoke**. Karaoke turns down sounds shared by the two channels. Some recordings keep much of the voice.
- **Settings → Sound → Output** starts at 32 kHz. A change to 47 kHz takes effect next time you open the app.
- In **Settings → Sound → Credits Room**, the sleeve with the bus slides in beside a fixed turntable. The record spins at 33⅓ rpm and the arm tracks the song. Tap the record or press A to pause or resume. Turn the pages with left and right, or press X to follow the music again. Drag the record up or down to seek and press Y to start over. Press B to return to the previous song.

## Themes and screens

![Choosing a theme](images/en/themes.png)

Choose from 36 themes in **Settings → Screen → Theme**. Some change how you pick songs.

- You start in **Record Shop**. Flip through the sleeves in the crate.
- In Settings → Screen → Theme, **Wheel Black** is next to **Wheel Classic** in the second row on the first page. On either wheel, turn the wheel to browse and press the center to open. On the player, turn to preview five seconds per notch and lift to seek. The center reveals the wide timeline and playback keys. Tap the playback tab again to restore the wheel. MENU opens the browser.
- Open Albums in **SilverMix 7** to browse a row of reflected covers. Use Left/Right or the Circle Pad, then pick a track on the touch screen.
- In **Diner 45**, press a letter and a number from A1 to K9, then A to play.

Under **Menu → Upper screen**, choose **Scene, Cover, Spectrum** or **Spectrogram** by tapping a line or pressing A. For a song with lyrics, choose **Lyrics** from the same list. B brings back your picture. Raise the 3D slider for depth.

Both screens go dark after a minute of inactivity. **Settings → Screen → Screen off** offers **30s, 1m, 3m** and **Never**. **Screen saver** has seven choices and starts off. Tap to dismiss a saver or press X to turn it off in settings too.

Under **Settings → Screen → Language**, keep **Console language** or pick one of 58 languages.

## The drawer

![The drawer](images/en/drawer.png)

Slide the drawer sideways with the stylus or Circle Pad. Tap an object or choose it with the D-Pad and press A. To rearrange things, hold one for half a second before dragging it. B takes you back one step. Y searches what you've made.

The upper screen shows something you made earlier. If you stuck a note to the drawer, it appears first. Press X to open it or SELECT to play the song shown with it if there is one.

![Notepad, picture diary, flipbook, photo booth, sticky notes and lyrics sheet](images/en/pages.png)

- **Notepad** opens the sheet you left during this session. Tap **+** for a new sheet. In languages with long words, use **New sheet** under **More**. It has buttons above the keyboard to insert a tick box, the date or the current song. X brings the page down so you can place the cursor or select text with the stylus. Y has undo, find, paper, attaching a photo and **Show QR**. You can also set **Keyboard** to **Phone**. To edit a text file up to 64 KB, open it on the bookshelf and choose Y → **Edit**.
- In the **Crayon tin**, press X for colors, up and down for line width, left to undo and right to redo. Draw on two layers for depth on the upper screen. Press Y to change paper or layers or replay your drawing. Save the replay as a GIF or use the picture as an album cover. The song files stay as they were.
- The **Picture diary** has one page a day. X moves between the picture on the left and the writing on the right. On the picture side, left and right change days. Tap a line for the keyboard or write directly with the pencil. Y adds weather, stamps and photos. The diary notes the song you heard as you wrote. The calendar marks the days you filled in.
- In **Flipbook**, run the pen along the page edges to flip back and forth. A plays, left and right turn a page and X shows the neighboring pages through the paper. Press Y to add or copy pages or set the speed. When taking a frame at a time with the camera, X switches cameras. Use two colors a page and up to 300 pages. The book saves as an animated GIF. Pick an animated DSi note (`.ppm`) in **Photos** to watch it here.
- In **Photo booth**, choose one shot or four with left and right. Y switches cameras. Press A to shoot or X to open a photo from the card. Decorate it with pens, lettering, glitter and frames. Crayon cutouts work as stickers. While decorating, X undoes and Y lets you reshoot or discard the print.
- Put **Sticky notes** on songs, moments in a song, albums, photos, book pages and the drawer. Each place holds eight. In a book, choose Y → **Add a note**, then tap the colored strip at the edge to read it. On Play, choose **Menu → Add a note**. When the song plays, the note unfolds and then folds away. **Settings → Screen → Sticky notes** lets you keep notes folded or hide them.
- Open the **Lyrics sheet** here or through **Menu → Lyrics timing**. If there are no words yet, tap **Keyboard** and type them first. Press A or the stamp as each line begins. Left and right adjust by 0.1 seconds. X goes back 5 seconds. Press Y to edit words or erase times. The times go in the `.lrc` beside the song. The previous file stays as `.lrc.bak`.
- Make a mixtape in the **Cassette case**. Fill sides A and B and write a title. Songs that run past the end appear in red.
- On the **Recorder**, A starts and stops recording and X plays it back. Music pauses during recording. Trim the ends, change the speed or listen in reverse or in a robot voice.
- Move sideways with the Circle Pad from the **Desk calendar** to a to-do list, timer, stopwatch, calculator and alarm clock. The timer and alarm ring **only while the app is open**. Press Y when the alarm rings for five more minutes.
- **QR** reads codes with the camera or from a photo and makes them from text or the current song. It never opens an address by itself.
- On **Songs of the month**, press X to turn on **Count plays**. A play counts after 30 seconds or halfway through a song shorter than a minute. Y makes a mixtape.
- Drawings, recordings, tapes and photos gather in **the pile**. Search with **the magnifier**. Once the **Bin** holds 30 items, throwing another away permanently deletes the oldest. Songs and playlists from Library stay separately until you delete them yourself.

The photo envelope, book, video tape and router with a PC tag are covered below.

## Toys

![The cassette](images/en/cassette.png)

All 16 toys work while music plays. A leaflet appears the first time you take one out. Use **Settings → Screen → Toy leaflets → Show again** to bring the leaflets back.

- **Cassette**. Draw circles on a hub to wind the tape and move through the song. Press B once after winding to go back to where you were. X flips the tape. Tap the pencil to take it out and a hub to put it back.
- **CD**. Tap the case to open it and turn the disc to move through the song.
- **Floppy disk**. Tap the label to insert the disk. Slide the tab on the back to lock the label.
- **Flip phone**. Dial 116 for the time. Hold the star key for silent mode.
- **Sideways phone**. Push the screen sideways or press X, then press A to get the paper plane game.
- **Disposable camera**. Hold X until winding stops before each shot, then press A. Left and right switch cameras. A roll holds 27 shots. Tap the window to look through it or the body to switch to the inner camera. The inner camera takes 2D photos. Prints go into the photo envelope.
- **Stereo viewer**. Raise the 3D slider and tap a lens. Pull down the lever for the next picture or pull out the disc at the top for the next disc. The last one holds your disposable camera photos.
- **Music box**. Wind the key or turn the crank. Tap the name to pick a tune or the cylinder to unroll it and punch your own.
- **Capsule machine**. Turn the crank all the way around. If the slip names a song, tap it to listen. Some say to try again.
- **Snow globe**. Shake the console or press Y to turn it over. Wind the key at the bottom to hear it play. A drawer sticker can take the snowman's place.
- **Key switches**. Try the four switches. Tap a name to swap one out. Drag the ring or the key to swing it.
- **Pinwheel**. Blow into the microphone. The mark at the lower left adjusts sensitivity.
- **Water ring toss**. Press the pumps to float the rings onto the pegs. Tilt the console or turn it upside down.
- **Rainbow spring**. Swing one end over. Tap the box or press X to move to the stairs. Swing the spring one step to the right and let go while moving, or press A for eight steps down. Y stops the spring when it lands. Press X again to move into two hands.
- **Tilt card**. Lean it to see the other picture. Hold one side down to see the next song's cover and press A while holding to play.
- **Kaleidoscope**. Turn the ring or tilt the console to tumble the glass into another pattern.

## Photos and books

![A page of a book](images/en/book.png)

**Photos** come in one envelope per folder, including the console's camera folder (`DCIM`). Stereo photos appear in 3D. Browse with left and right. X shows the back of the print. Press A to enlarge it, then use up and down to zoom and X to rotate. Y has a slide show, scissors for cutting stickers and notes. Originals from the console's camera stay untouched.

**Books** use both screens as one tall page. Left, right or A turn pages. Up and down change chapters. X changes the type size in text-only books. In illustrated books it enlarges the picture and B takes you back. Tap the lower right corner to fold it down. Each book remembers your place.

Press Y for **Contents, Paper, Hold sideways** and **Auto page turn**. Books with text also have **Find** and **Text size**. In **Hold sideways**, choose which side the upper screen will be on, then turn the console to read two pages side by side.

Scanned PDFs open like comics, including pages wrapped in forms or assembled from inline image strips. Press X to enlarge a page, A to move across it and B to return. Turn to a page with visible text to read it as a book. Encrypted PDFs and scores drawn as vector paths are unsupported.

Choose **800** under **Settings → Screen → Upper screen** for sharper photos, comics and book text. These pages lose their 3D effect in that mode. The original 2DS does not have this setting.

The shelf holds up to 4,000 books. Put `.zip` or `.tar` comics and text files with unusual endings in folders such as `Books` or `Comics`. Comics packed with RAR or 7z (including `.cbr` and `.cb7`) can appear on the shelf but need conversion. On a PC, zip the pictures and use the ending `.cbz`.

## Films

![The shelf of films](images/en/films.png)

Put a film in `Videos` at the top of the card and take the video tape out of the drawer. Pick the film and press A. Music pauses while you watch and resumes when you leave with B.

- Press A to pause or play, left or right to skip 10 seconds, X to dim or brighten the lower screen and Y for subtitles, sound, picture and 3D.
- Put a matching `.srt`, `.smi`, `.ass`, `.ssa` or `.vtt` beside the film. `rooftop.en.srt` works too. Press Y to shift the subtitles in half-second steps.
- For a demanding file, press Y on the shelf and try **Play anyway** if it's available. If the sound falls behind or the picture skips, shrink the film on a PC.

On an old 3DS try 400×240 MPEG-4 at 24 frames per second. If that skips, try 320×240. This [ffmpeg](https://ffmpeg.org) command keeps the proportions and fills the spare space with black. Give the copy a different name from the original.

```sh
ffmpeg -n -i film.mkv -map 0:v:0 -map "0:a:0?" -vf "fps=24,scale=400:240:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=400:240:(ow-iw)/2:(oh-ih)/2,setsar=1" -pix_fmt yuv420p -c:v mpeg4 -vtag XVID -q:v 5 -bf 0 -g 24 -c:a libmp3lame -ar 48000 -ac 2 -b:a 128k rooftop.avi
```

On a New 3DS with the hardware decoder available, try 854×480 H.264 at 30 frames per second. Results depend on the file. [VIDEO.md](VIDEO.md) (in Korean) gives commands for New and for 3D.

Open stereo films from the console's camera as they are. For other 3D films put `.SBS.` in the name for side-by-side pictures or `.TAB.` for one above the other.

## Connecting a PC

Connect the PC and 3DS to the same router. Open **3DS Fliptune** (`Fliptune-3DS.exe`) on Windows. Press **F5** for **Link** and select the adapter on that network. The 3DS has its own pairing even on cards shared with a DS or DSi. If the card is already paired for 3DS, skip to **Reconnecting** below.

**First pairing**

You can give the PC a nickname on the **Link** tab. The console shows this name beside its IP address. Use up to 16 characters within 32 UTF-8 bytes. Pick a name you are comfortable sharing on the local network while an invitation is open. Clearing the nickname keeps the pairing.

1. Connect the PC and console to the same private network. In **Fliptune-3DS.exe 1.1.27** on Windows, press **F5** and choose **QR / PIN**. Check the adapter address and PC name if several are in use.
2. On the 3DS, open **Drawer → PC**. To pair without a camera, choose your PC and press **A**. Enter all six digits shown on your PC, including any leading zeroes. Use the touch screen or the D-pad and A. **X** erases a digit. Confirm with **OK** or **START**.
3. To scan a QR code, press **X** on the PC list. While scanning, press **X** again or tap the camera button to switch between the inner and outer cameras. Press **B** to return to the list if the camera is unavailable or the code is hard to read.
4. Choose **Codes match** on the PC only if both screens agree and your console is waiting for approval. An invitation lasts two minutes, with up to 45 seconds to confirm. Open a new invitation after three mistakes or a timeout. Existing pairings carry over.

**Pairing by SD card**

If the PC has no **QR / PIN** button or you prefer to use the card, press **Y  SD** on the pairing screen for directions. Run the app once on the 3DS, close it and turn off the console. Put the card in the PC, select **Link → Pair SD** and choose the root of the FAT32 card. Return the card to the console and start the app again.

![Steps for pairing by SD card](images/en/pc.png)

**Reconnecting**

On the PC, select **Listen**. On the 3DS, take the router out of **Drawer** and press A to **Connect**. Leave the card in the console for future connections.

Music, photos, books and films arrive under `/3ds/Fliptune` and appear in the library and drawer. Once transfers finish, press X for **PC remote** and X or B to go back. If the PC has sent a position and the song is also on the card, press Y on the connection screen to **Resume** it on the 3DS. Putting the router away or closing the lid disconnects.

**PC remote** · Add music to the Windows 3DS Fliptune library in 1.1.27, connect, and press X on the console after any transfer. Play, pause, skip and adjust or mute Fliptune's own volume. Seek is available when the length is known. The level display reflects the value reported by the PC.

Choose **F5 → Share song** on the PC to include the title, lyrics and artwork. **Windows media** is a separate option that uses the current media session and its available playback controls. Audio stays on the PC. Older PC tools require Share song for remote control.

If a PC is missing during first pairing, keep **QR / PIN** open on the PC and select **Retry** or **X  QR** on the 3DS. When looking for an already paired PC, press Y to enter its address. Move with left and right, change numbers with up and down and press A.

If the connection fails, check whether the firewall lets Fliptune use UDP and TCP port 47731. To resume an interrupted transfer, reconnect and choose **File sync** on the PC.

## What it keeps on the card

The app uses `/3ds/Fliptune`. Keep a separate copy of originals before renaming or discarding songs. Edited text and lyrics also go back to their original folders.

| Name | Contents |
|---|---|
| `state.a`, `state.b` | Settings, queue and listening position |
| `marks.a`, `marks.b` | Favorites and play history |
| `lists/` | Playlists you made |
| `Drawer/` | Drawings, photos, recordings, mixtapes and other creations |
| `Drawer/Trash/` | The bin |
| `book-…` | Your place in each book |
| `music/`, `photo/`, `video/`, `books/`, `documents/`, `inbox/` | Files from the PC |
| `link/pairing.dat` | Your PC pairing. Keep it private |
| `library.ftl`, `covers.fcv` | Song list and small covers. Rebuilt if removed |
| `trouble.log`, `measured.log` | Problem and performance logs |

When moving to another card, copy this whole folder. Also copy music, lyrics, books, photos and other files kept elsewhere to the same places on the new card.

## When something is wrong

| What happens | What to do |
|---|---|
| A song is missing | Run **Settings → Card → Rescan card** and check **Skipped files** if it appears after the scan. Look for duplicates or short sound effects in **Library → Folders**. If still missing, try `Music` at the top of the card |
| Sound skips | Try an MP3 or 16-bit FLAC copy. Keep the original separately |
| It skips a song | The name and reason appear when the skipped song is due. Choosing another song first cancels the message. The file may be password-protected, damaged or too heavy. Five failures in a row stop playback |
| One theme misbehaves | Try **Settings → Screen → Theme → Record Shop** |
| You want the original settings back | Close the app, turn off the console and move `state.a` and `state.b` to a PC. This also resets your queue and position. Favorites and drawer contents stay |
| The screen freezes | Try closing from HOME. If no button works, hold POWER until the console turns off, then restart |

When reporting a problem, include your console model, app version, what you did and any message on screen. `/3ds/Fliptune/trouble.log` may give more clues. Check for private information before sharing a log.

## Files it opens

The public build opens 383 audio extensions on New models and 374 on older models. It also opens 55 film extensions. HE-AAC files play but sound dull, because the treble is left out. H.264 films play only if the video chip of a New model accepts them. If it refuses one, convert it with the MPEG-4 settings above. If only the sound is unsupported, the picture still plays. See [build differences](FORMATS.md#public-and-full-builds).

Files with the same extension can use different formats inside. See [FORMATS.md](FORMATS.md#english) for details. Some rare formats have only been tried with made-up samples.

- Copy-protected files, password-protected files and split archives won't open. Playlists skip web addresses.
- APE Extra High and 24-bit 192 kHz ALAC or WavPack may skip on an old 3DS. FLAC works up to 24-bit 192 kHz. Neither model opens APE Insane.
- The player reads DSD64 and DSD128. DSD packed in WavPack requires a New model.
- Keep an integer hybrid WavPack file and its matching `.wvc` together. For DTS-HD it shows `DTS core` when playing only the compatible core.
- For additions to the basic list below, see [additional 3DS audio formats](FORMATS.md#additional-3ds-audio-formats). It covers new modules, mobile and game music and their companion files.
- Put `album.cue` beside `album.flac` to see individual tracks. Keep `.bin`, `.img` or `.raw` CD data beside the sheet that describes it. Keep `_lib` files with 2SF, NCSF, GSF and PSF songs, and `.sbnk` and `.swar` with SSEQ.
- On a PC, convert the pictures marked below to JPG and RAR or 7z comics to CBZ.

**Recorded music** mp3 mp2 mp1 mpa m2a m1a aac adts m4a m4b m4r mp4 mov alac flac ogg oga opus spx wma asf wmv wav wave w64 aif aiff aifc au snd voc caf 8svx svx 16sv ircam htk avr hcom nist sph pvf paf fap wve mka mkv webm weba dfpwm 3ga 3gp 3g2 latm loas

**Lossless, Musepack and DSD** tta wv ape mac tak shn osq rka wa bonk mpc mp+ mpp dsf dff

**Sound of films** ac3 dts dtshd thd truehd mlp ra rm rmvb

**Phones, MiniDisc, recorders** amr awb qcp gsm g722 g723 g723_1 tco rco g728 g729 vox lbc ilbc oma aa3 at3 aea dss acm vqf qoa sbc msbc aptx aptxhd mmf mld mfi rtttl rttl rtx imy imelody emy ott

**Recordings from games** brstm bcstm bfstm brwav bcwav bfwav bwav strm swav dsp adx vag ast hca xwma xwm iss xa xai aud adp lopus nop idsp hps bns mca str ads ss2 vgs msf xvag ktss kns rwsd brwsd fsb bank fev afs aax acb bcsar bfsar brsar rwar bcwar bfwar xwb sgxd sgd sgh sgb kvs nus3bank bnk pck wem thp sadl sad mdsp ste mpdsp ddsp dspw iadp csmp g1l dtk svag kwa itl lstm mcadpcm ndp adpcmx wsd was isws trk switch_audio bms txtp

**Tracker modules** mod xm s3m it mtm 669 med stm amf gdm ult uni asy imf okt stx far ptm dbm mmd mmd0 mmd1 mmd2 mmd3 nst wow psm mdl umx rtm liq sfx dsm mt2 ahx hvl ims digi dtm mptm mo3 plm c67 dmf ams gt2 j2b symmod fc fc13 fc14 smod hip hipc mdat tfx oxm m15 stk gtk ice st26 dsym 667 fmt sfx2 mms pt36 puma xmf itp cba etx ftm gmc mmcmp pp pp20 xpk

**MIDI** mid midi rmi kar rcp r36 g36 g18 mus xmi hmi hmp

**Music of consoles and computers** nsf nsfe gbs spc hes ay sap kss vgm vgz gym s98 mdx ym vtx sndh sc68 pt3 psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr ts rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad dro cmf sid psid rsid sdat sseq ncsf minincsf 2sf mini2sf gsf minigsf psf minipsf usf miniusf bcseq cseq brseq rseq bfseq fseq bcwsd cwsd ssar cmc cm3 cmr cms dmc dlt mpt mpd rmt tmc tm8 tm2 md1 md2 ssf minissf minidsf psf2 minipsf2 qsf miniqsf

**CD images** chd cue ccd nrg mds toc cdi gdi

**Packed albums** zip 7z rar rsn lzh lha tar tgz txz tbz tbz2 gz xz bz2 iso

**Packed tracker songs** mdz mdr s3z xmz itz

**Playlists** m3u m3u8 wpl asx pls xspf jspf b4s zpl aimppl4

**Photographs and pictures** jpg jpeg jpe jfif mpo jps png apng gif webp bmp dib tif tiff dspg qoi wbmp ico cur tga icb vda vst pcx psd dds ppm pgm pbm pnm xbm xpm sgi rgb rgba bw sun ras dng arw sr2 cr2 nef nrw pef srw rw2 orf raf cr3 kra ora xcf jp2 j2k j2c jpc jpf jpx ilbm lbm iff pict pct mac macp pntg xwd ani hdr rgbe pfm fits fit fts dpx pcd ktx jls avif avifs jxl

**Books and documents** epub kepub fb2 fbz mobi azw azw3 kf8 prc pdb pdf hwp hwt hwpx hml docx odt fodt rtf tcr pptx pptm ppsx xlsx xlsm txt text md markdown mdown html htm xhtml xht csv tsv

**Comics** cbz cbt dspg

**Also in book folders** log nfo srt vtt ass lrc ini json xml yaml yml toml rst zip tar

**Comics needing conversion** cbr cb7 rar 7z

**Pictures needing conversion** heic heif hif icns exr jxr wdp hdp djvu djv

**Films** mp4 m4v mov mkv webm avi divx xvid mpg mpeg vob ts mts m2ts 3ga 3gp 3g2 dpg flv f4v ivf wmv asf rm rmvb rv ogv ogm smk bik thp roq cin cpk film str xa mve vqa 4xm vmd anm rpl cmv mad tgq tgv tqi wve cdxl xl fli flc flx amv

Game movies include Interplay MVE, Westwood VQA, Sierra VMD, 4XM, Escape 124 and 130 in RPL, Delphine CIN, Deluxe Paint ANM, EA CMV, MAD, TGQ, TGV and TQI, and AVI with TrueMotion 1 or 2 or Wing Commander IV Xan. Movies with a single starting palette or codebook can take longer to seek.

PlayStation STR plays MDEC with the first 4-bit XA sound channel. Sega FILM uses Cinepak with PCM. Screen recordings in AVI (DOSBox, CamStudio, Camtasia TSCC) and Flash Screen Video in FLV depend on size and frame rate.

**Subtitles** srt smi ass ssa vtt
