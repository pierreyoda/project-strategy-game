"""Render the annexes. From this folder: ONLY=oil_silo_A_1,... blender -b --factory-startup -P build.py"""
import json
import os
import sys
import time
from pathlib import Path

here = Path(__file__).parent.resolve()
sys.path.insert(0, str(here))
from annexes import ANNEXES
from kit import Kit

out = Path(os.getenv("OUT", here / "renders"))
out.mkdir(parents=True, exist_ok=True)
only = [s for s in os.getenv("ONLY", "").split(",") if s]
for building, designs in ANNEXES.items():
    for design, draw in designs.items():
        for level in (1, 2, 3):
            name = f"{building}_{design}_{level}"
            if only and not any(name.startswith(o) for o in only):
                continue
            t = time.time()
            kit = Kit()
            draw(kit, level)
            t1 = time.time()
            kit.render(str(out / name), int(os.getenv("SIZE", "1000")), int(os.getenv("SAMPLES", "24")))
            (out / f"{name}.exr").unlink(missing_ok=True)
            print(f"ANNEX {name}: model {t1 - t:.1f} s, picture {time.time() - t1:.1f} s", flush=True)
