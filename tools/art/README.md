# Drawing things

Four toolboxes, each grown while one of the first themes or toys was made. All give floats from 0 to 1 that go straight into `tools/pack.py`. Take the one that suits the material, mix them, or draw point by point where the thing itself had points (LCD, LED matrix, arcade).

| File | For | Made for | How the thing gets its light |
|---|---|---|---|
| `clay.py` | what one could photograph: metal, wood, moulded plastic, knobs, slots, glass, paper that lies on something | Record Shop | shapes as distances in GLSL, light followed along its path on the PC's picture chip; lamp, its colour and the room it mirrors are parameters: choose your own |
| `brush.py` | gel, clear plastic, water, lacquer, soft painted shade inside an outline | Lagoon CD | outlines as distances; rims, inner shade and soft shadows come from the same outline |
| `paper.py` | cut, folded, printed, sewn paper and board | Pop-up Book | pale cut edge towards the light, inks a little beside their place, tooth and fibres |
| `form.py` | solid things that turn: meshes for the console | Cassette | baked shade of folds; the rest is lit on the console. `leaks()` finds holes, `weld()` closes the pinholes where a corner meets a long side |

`python tools/art/clay.py` and `python tools/art/form.py` run a small test. Pictures that shall stay sharp are drawn at their final size on whole points; letters are never drawn into a picture unless they are part of the thing (print, engraving), and then with the project's bitmap fonts at whole multiples.
