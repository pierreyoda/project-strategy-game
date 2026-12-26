# Buildings beside the outposts

The small arms factory and vehicle factory, which stand next to a fort, and the oil silo, which stands next to a
logistics node. Three designs of each were drawn, three levels per design: the game uses A for the small arms
factory, C for the vehicle factory and A for the oil silo.

- [Small arms factory](small_arms_factory.png)
- [Vehicle factory](vehicle_factory.png)
- [Oil silo](oil_silo.png)

`annexes.py` holds the designs, one function each, taking the level. `kit.py` holds the shared parts (slab, lamps,
flag, windows, pipes, vehicles) and the renderer, whose last pass adds the brushwork and the dark lines of the
other building sheets.

From this folder, with Blender 5.3:

```sh
blender -b --factory-startup --python-exit-code 1 -P build.py
```

`ONLY=oil_silo_B` limits it to the names that start so, `SIZE` and `SAMPLES` trade quality for speed. The first run
compiles Blender's GPU kernels, which takes a few minutes: don't start several at once. Then, from `client/`:

```sh
node art/outposts/annexes/compose.mjs
```

It lays the designs out on the hex. For the game's sprites, from `client/` too:

```sh
node art/outposts/annexes/sprites.mjs
```

It writes the chosen designs' base and nation-mask pairs, sized by level as the other buildings are, and prints
where their smoke leaves, to copy into `src/domains/map/particles/emissions.ts`.
