# ears — real songs beside something that must be the same

Every song of a folder goes the player's own way: `ft_media`, the real decoders, the engine. Songs are numbers here (the order of their paths) and never names, so that what this prints may stand in a report. Build and run it on Linux with Cargo.

```
cargo run -q --profile desk -p ft-ears -- whole FOLDER      beside FFmpeg: length, place and value of every frame, both ends
cargo run -q --profile desk -p ft-ears -- jumps FOLDER      twenty jumps in each song
cargo run -q --profile desk -p ft-ears -- joints FOLDER     all songs in a row through the engine, frame for frame
cargo run -q --profile desk -p ft-ears -- gains FOLDER      loudness as written, as FFmpeg measures it and as the player does
bash tools/ears/cost.sh FOLDER                              ARM instructions of the decoders for each song
```

`--only 40..60` takes a part. What to expect:

- `whole`: lossless files are `equal`; MP3 differs by -98 dB, because its decoder ends in 16 bits; AAC and Vorbis by less than -140 dB. FFmpeg does not cut the end of AAC in MP4, although the file says where it is: the length is up to a packet shorter here. In Vorbis files of a single page FFmpeg leaves out 128 frames that libvorbis plays.
- `jumps`: the first number is the distance from the wanted place in frames, by the contents of the packets. AAC may sound different by -45 dB after a jump: noise that the file describes only by its strength is made anew. MP3 with a changing bit rate is exact up to 4 MB from known ground; behind that the table of the file decides.
- `joints`: `0 values differ`. The noise of the 16 bits is 1.5 steps at most.
- `cost.sh`: a share of an old 3DS at 2.5 cycles for an instruction. The clips that were measured on both consoles took 2.1 (MP3) and 1.8 (FLAC), so this is the slow side. Estimated.
