# Leader portraits

Run `sh bake.sh` here with Blender 5.3 and the client dependencies installed. On macOS, use `BLENDER=/Applications/Blender.app/Contents/MacOS/Blender sh bake.sh` if Blender is outside PATH.

The bake uses two casts of 24 mayors, fresh seed 83 followed by seed 47. Keep their order stable because portraits depend on the slot numbers, and [portrait.ts](../../../src/domains/game/ui/leaders/portrait.ts) lists which slots are women's and which are men's. The generator builds each mesh in Blender from `build.py` and `cast.py`. No saved Blender scene is required. `bake.mjs` adds the frame and packs the lit portraits and material masks into the runtime [WebP sheet](../../../src/domains/game/ui/leaders/portraits.webp).

For an optional design preview, run `FRESH=1 CAST=83 sh render-cast.sh` or `sh render-cast.sh` for seed 47. Preview renders are local outputs. To inspect the three sample models, run `GLB=1 blender -b --factory-startup --python-exit-code 1 -P build.py` followed by `python3 check.py`.
