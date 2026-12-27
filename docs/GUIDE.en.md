# 3DS Fliptune guide

[Start](../README.en.md) · [한국어](GUIDE.ko.md)

[Installing](#installing) · [Files on the card](#files-on-the-card) · [Buttons](#buttons) · [Playing](#playing) · [With the lid closed](#with-the-lid-closed) · [Library and queue](#library-and-queue) · [Search](#search) · [Lyrics and sound](#lyrics-and-sound) · [Themes and screens](#themes-and-screens) · [The drawer](#the-drawer) · [Toys](#toys) · [Photos and books](#photos-and-books) · [Films](#films) · [Connecting a PC](#connecting-a-pc) · [What it keeps on the card](#what-it-keeps-on-the-card) · [When something is wrong](#when-something-is-wrong) · [Files it opens](#files-it-opens)

## Installing

The console needs Luma3DS. There are two files, and one of them is enough.

| | `fliptune.3dsx` | `fliptune.cia` |
|---|---|---|
| Installation | Copy it to `/3ds/fliptune/` | Install it with FBI or a similar installer |
| Launch from | Homebrew Launcher | HOME Menu |
| On closing | Back to the Homebrew Launcher | Back to the HOME Menu |
| Updating | Copy the new file over the old one | Install the new `.cia` on top |

Both are the same player. They share the folder `/3ds/Fliptune`, so your settings, favorites and drawer are there whichever one you start. Once it is installed, the `.cia` file itself can go.

The 3DS doesn't tell capital letters from small ones in folder names. `/3ds/fliptune` and `/3ds/Fliptune` are one folder. **Don't delete that folder when you update, or your settings and your drawer go with it.** For the Homebrew Launcher version, replace only `fliptune.3dsx`.

It has been used on an old 3DS XL and a New 3DS XL. The other models, the 2DS family included, are untested. The `.cia` has only been tried in an emulator.

## Files on the card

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

Closing the lid without headphones or pulling the plug out pauses the music. With playback paused, closing the lid lets the console sleep. Open it and press A on the Play screen to listen again.

## Library and queue

![Choosing what to hear next in Albums](images/en/albums.png)

Tap **Library** again or press X to choose **Albums, Songs, Artists, Genres, Folders, Playlists, Favorites** or **Recent**. The Circle Pad flips through albums quickly.

- Start a song and its list becomes the **Queue**. To put a song just after the current one, tap **Next** on its row or press SELECT. Tap **Added** to undo.
- In **Queue**, drag the handle on the right to move a song. Swipe left to remove any song except the one playing. You can also tap **Remove** above the selected song. In Queue or an open playlist, hold SELECT and press up or down to move a song, or left to remove it (right in right-to-left languages). In Queue, moves land after the playing song. Tap SELECT alone for **Next**. **Save** makes a playlist of up to 5,000 songs.
- Start a fresh list with **Playlists → New playlist**. Open a list, choose **Edit → Add**, pick songs and press **Done**. New lists go into `/3ds/Fliptune/lists` as `.m3u8`. Existing playlists such as `.m3u`, `.pls` and `.wpl` appear alongside them.
- In **Folders**, swipe a song left and confirm **Throw away?** to move the actual song and its matching `.lrc` to the bin. Use **Drawer → Bin → Restore** to get them back.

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

## Themes and screens

![Choosing a theme](images/en/themes.png)

Choose from 26 themes in **Settings → Screen → Theme**. Some change how you pick songs.

- You start in **Record Shop**. Flip through the sleeves in the crate.
- In **Wheel Classic**, turn the wheel on the lower screen with the stylus. Press the middle to open.
- In **Diner 45**, press a letter and a number from A1 to K9, then A to play.

Under **Menu → Upper screen**, choose **Scene, Cover** or **Spectrum** by tapping a line or pressing A. For a song with lyrics, choose **Lyrics** from the same list. B brings back your picture. Raise the 3D slider for depth.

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

![The first connection](images/en/pc.png)

[Fliptune](https://github.com/auseong325-design/fliptune) for Windows can pair a 3DS card directly **from version 1.1.0**. Windows versions 1.0.x pair only DSi cards. If you have one of those versions, skip this section. Connect the PC and 3DS to the same router.

1. The first time, open the app once on the 3DS and close it. Turn off the console and put the card in the PC.
2. In Fliptune on the PC, choose **Connect → Wi-Fi link → Pair / check SD**. Select the top of the card.
3. Return the card to the console, turn it on and start the app. Leave the card there for future connections.
4. Press **Start listener** on the PC. Take the router out of **Drawer** on the 3DS and press A. Next time you only need this step.

Music, photos, books and films arrive under `/3ds/Fliptune` and appear in the library and drawer. Once transfers finish, press X for **PC remote** and X or B to go back. If the PC has sent a position and the song is also on the card, press Y on the connection screen to **Resume** it on the 3DS. Putting the router away or closing the lid disconnects.

If **Check SD** shows **Paired PC** and **Not found**, repeat step 2.

If the PC doesn't appear, check whether its firewall lets Fliptune use UDP and TCP port 47731. Press Y during **Finding a PC** to enter its address. Move with left and right, change numbers with up and down and press A.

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

The public build opens files with 286 audio and 54 film extensions. For patent reasons, this build leaves out some decoders. HE-AAC files play but sound dull, because the treble is left out. H.264 films play only if the video chip of a New model accepts them. If it refuses one, convert it with the MPEG-4 settings above. If only the sound is unsupported, the picture still plays. See [build differences](FORMATS.md#public-and-full-builds).

Files with the same extension can use different formats inside. See [FORMATS.md](FORMATS.md#english) for details. Some rare formats have only been tried with made-up samples.

- Copy-protected files, password-protected files and split archives won't open. Playlists skip web addresses.
- APE Extra High and 24-bit 192 kHz ALAC or WavPack may skip on an old 3DS. FLAC works up to 24-bit 192 kHz. Neither model opens APE Insane.
- The player reads DSD64 and DSD128. DSD packed in WavPack is for New only. DFF compressed with DST won't play.
- Put `album.cue` beside `album.flac` to see individual tracks. Keep `.bin`, `.img` or `.raw` CD data beside the sheet that describes it. Keep `_lib` files with 2SF, NCSF, GSF and PSF songs, and `.sbnk` and `.swar` with SSEQ.
- On a PC, convert the pictures marked below to JPG and RAR or 7z comics to CBZ.

**Recorded music** mp3 mp2 mp1 mpa m2a m1a aac adts m4a m4b m4r mp4 mov alac flac ogg oga opus spx wma asf wmv wav wave w64 aif aiff aifc au snd voc caf 8svx svx 16sv ircam htk avr hcom nist sph pvf paf fap wve mka mkv webm weba

**Lossless, Musepack and DSD** tta wv ape mac tak shn osq rka wa bonk mpc mp+ mpp dsf dff

**Sound of films** ac3 dts dtshd thd truehd mlp ra rm rmvb

**Phones, MiniDisc, recorders** amr awb qcp gsm g722 g723 g723_1 tco rco g728 g729 vox lbc ilbc oma aa3 at3 aea dss acm vqf qoa sbc msbc aptx aptxhd

**Recordings from games** brstm bcstm bfstm brwav bcwav bfwav bwav strm swav dsp adx vag ast hca xwma xwm iss xa xai aud adp lopus nop idsp hps bns mca str ads ss2 vgs msf xvag ktss kns rwsd fsb bank fev afs aax acb bcsar bfsar brsar rwar bcwar bfwar xwb sgxd sgd sgh sgb kvs nus3bank bnk pck wem thp

**Tracker modules** mod xm s3m it mtm 669 med stm amf gdm ult uni asy imf okt stx far ptm dbm mmd mmd0 mmd1 mmd2 mmd3 nst wow psm mdl umx rtm liq sfx dsm mt2 ahx hvl ims digi dtm mptm mo3 plm c67 dmf ams gt2 j2b symmod fc fc13 fc14 smod hip hipc mdat tfx

**MIDI** mid midi rmi kar rcp r36 g36 g18 mus xmi hmi hmp

**Music of consoles and computers** nsf nsfe gbs spc hes ay sap kss vgm vgz gym s98 mdx ym vtx sndh sc68 pt3 psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr ts rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad dro cmf sid psid rsid sdat sseq ncsf minincsf 2sf mini2sf gsf minigsf psf minipsf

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

**Films** mp4 m4v mov mkv webm avi divx xvid mpg mpeg vob ts mts m2ts 3gp 3g2 dpg flv f4v ivf wmv asf rm rmvb rv ogv ogm smk bik thp roq cin cpk film str xa mve vqa 4xm vmd anm rpl cmv mad tgq tgv tqi wve cdxl xl fli flc flx amv

Game movies include Interplay MVE, Westwood VQA, Sierra VMD, 4XM, Escape 124 and 130 in RPL, Delphine CIN, Deluxe Paint ANM, EA CMV, MAD, TGQ, TGV and TQI, and AVI with TrueMotion 1 or 2 or Wing Commander IV Xan. Movies with a single starting palette or codebook can take longer to seek.

PlayStation STR plays MDEC with the first 4-bit XA sound channel. Sega FILM uses Cinepak with PCM. Screen recordings in AVI (DOSBox, CamStudio, Camtasia TSCC) and Flash Screen Video in FLV depend on size and frame rate.

**Subtitles** srt smi ass ssa vtt
