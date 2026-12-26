#!/usr/bin/env python3
"""Generates every procedural asset of the `default` campaign pack.

Run from anywhere:

    python3 tools/default_assets/make_all.py            # build everything
    python3 tools/default_assets/make_all.py --check    # build twice, prove the output is identical

It writes into resources/default/:

* `models/`   - ships, stations, rubble, debris pieces and the Guard 3D cockpit (OBJ +
                MTL), plus `guard_cockpit.instruments.yaml` (models.py);
                equipment.py adds the guns, rockets and station modules of the Archive;
* `textures/` - hull paint and its damage variants (PNG, textures.py), the skin's
                grid sheet fonts `font_*.png` (fonts.py), the ray guns' animated bolts
                `beam_*.png` (beams.py),
                the cockpit header's `hud_*.png` (instruments.py) and the player craft's top-down
                `silhouette_*.png` for the ship status display (silhouettes.py);
* `art/ui/`   - the vector twin (SVG) of each of the strategy screens' pictures, their source in a
                drawing program (vector.py). One that a person has saved is left alone, with its PNG;
* terrain dressing - ground detail textures and scatter models (rocks, a tree) for the
                default terrains (terrain.py);
* `sounds/`   - synthesised effects (WAV, sounds.py).

Every model passes the validator in common.py before it is written (closed solids wound
outward, no degenerate faces, within its triangle budget); a failure stops the run with
the model and part named. Only the Python standard library is used, and every random
choice has a fixed seed, so the output is byte-identical from run to run - `--check`
proves it by hashing the files of two consecutive builds.
"""
import hashlib
import os
import sys

sys.dont_write_bytecode = True  # keep __pycache__ out of the source tree
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import beams  # noqa: E402  (after the path tweak, so `common` is importable)
import equipment  # noqa: E402
import fonts  # noqa: E402
import instruments  # noqa: E402
import models  # noqa: E402
import music  # noqa: E402
import screens  # noqa: E402
import silhouettes  # noqa: E402
import sounds  # noqa: E402
import systems  # noqa: E402
import terrain  # noqa: E402
import textures  # noqa: E402
import vector  # noqa: E402
from common import PACK, ValidationError  # noqa: E402

GENERATED = ("models", "textures", "sounds", "music", os.path.join("art", "ui"))
# Hand-made files of the old sample content that live in the same folders; they are
# neither generated nor touched here.
LEGACY = {"dart.obj", "dart.mtl", "dart_cockpit.obj", "dart_cockpit.mtl", "raider.obj", "raider.mtl", "ring.obj",
          "ring.mtl", "panel.png"}


def build():
    for sub in GENERATED:
        os.makedirs(os.path.join(PACK, sub), exist_ok=True)
    rows, rects = models.build_all()
    rows += equipment.build_all()  # what the Archive shows of guns, rockets and modules
    tex = textures.build_all()
    tex += beams.build_all()  # the ray guns' bolts
    instruments.build_all()  # the cockpit header's pictures
    tex += fonts.build_all()
    tex += screens.build_all()  # the strategy screens' art
    tex += systems.build_all()  # stars, planets and belts seen from close by
    # The flyable craft, seen from above (the ship status display's centre, #147).
    tex += silhouettes.build_all([models.comet(), models.meteor(), models.thunderbolt()])
    ground_tex, scatter = terrain.build_all()
    tex += ground_tex
    rows += [(m, 0) for m in scatter]
    snd = sounds.build_all()
    snd += music.build_all()
    return rows, rects, tex, snd


def digest():
    """SHA-256 of every generated file, by path."""
    out = {}
    for sub in GENERATED:
        folder = os.path.join(PACK, sub)
        for name in sorted(os.listdir(folder)):
            if name in LEGACY:
                continue
            with open(os.path.join(folder, name), "rb") as fh:
                out[f"{sub}/{name}"] = hashlib.sha256(fh.read()).hexdigest()
    return out


def main():
    try:
        rows, rects, tex, snd = build()
    except ValidationError as e:
        sys.exit(f"VALIDATION FAILED: {e}")
    print("models (triangles, size x/y/z in metres, debris pieces):")
    for model, pieces in rows:
        lo, hi = model.bounds()
        print(f"  {model.name:20s} {model.triangles():5d}  {hi[0] - lo[0]:6.1f} {hi[1] - lo[1]:6.1f} {hi[2] - lo[2]:6.1f}"
              f"  {pieces}")
    print("cockpit instruments:", rects)
    print(f"textures: {len(tex)}  sounds: {len(snd)}")
    kept = [t[0] for t in tex if vector.edited(t[0])]
    if kept:
        print("left as edited by hand:", ", ".join(kept))
    if "--check" in sys.argv:
        first = digest()
        build()
        second = digest()
        changed = [k for k in first if first[k] != second.get(k)]
        if changed:
            sys.exit(f"NOT DETERMINISTIC: {changed[:10]}")
        print(f"determinism check passed: {len(first)} files identical across two builds")


if __name__ == "__main__":
    main()
