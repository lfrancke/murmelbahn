# Piece models

The 3D pieces on the site are built by a script. Nothing is modelled by hand.

- `tiles.py` builds every piece in Blender from `frontend/src/lib/scene/dimensions.json`, the exits in `data/tiles.json` and the paths in `data/tile_flow.json` and `data/tile_catches.json`, and writes them to `frontend/src/lib/scene/models/`.
- `sheet.py` renders models side by side into one picture, to check them.

Run them from the repository root (Blender 5 or later, no window needed):

```
blender -b --factory-startup --python-exit-code 1 --python tools/tiles/tiles.py
blender -b --factory-startup --python-exit-code 1 --python tools/tiles/sheet.py -- sheet.png Curve Cannon
```

Piece names after `--` limit `tiles.py` to those pieces, for example `-- Curve Cannon`.
After a change, run `npm run pieces:pictures` in `frontend` to redraw the pictures on the piece pages.

The same input always gives the same files.
`dimensions.json` also holds where the moving parts turn, which `frontend/src/lib/scene/movement.ts` reads.

A model's axes are those of the site: y is up and local side 0 faces -z.
The file format is described in `write_model` and read by `frontend/src/lib/scene/models.ts`.
