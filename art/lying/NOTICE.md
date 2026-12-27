# What this toy is made of

The scripts in this folder draw the handset under MIT. The words printed on it are our own.

For the LCD, `town()` in `make.py` reads the indexed artwork and rectangles in `crates/toys/c/pocket/gen/art.bin` and `art.h`. It converts the clouds, distant scenery, roofs, washing and paper plane to RGBA5551 sprites in `assets/lying.ftg`. Keep the [original Pocket MIT notice](../../crates/toys/c/pocket/LICENSE) with the player.

**Sounds** (`sounds.py`): short pieces cut out of these recordings, changed in pitch and mixed with tones made from numbers. All of them are [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

| Recording | Name | By | Used for |
|---|---|---|---|
| [208700](https://freesound.org/people/supersnd/sounds/208700/) | Phone back lid turning on | supersnd | the lid shutting and opening, the hinge, the catch of the screen |
| [378083](https://freesound.org/people/bigmonmulgrew/sounds/378083/) | mechanical key soft.wav | bigmonmulgrew | key release only |
| [378084](https://freesound.org/people/bigmonmulgrew/sounds/378084/) | mechanical key medium.wav | bigmonmulgrew | keys going down and up |
| [378085](https://freesound.org/people/bigmonmulgrew/sounds/378085/) | mechanical key hard.wav | bigmonmulgrew | keys going down and up |
