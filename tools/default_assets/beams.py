"""Bolt textures of the `default` campaign's ray guns, painted procedurally.

A bolt texture is a tile the engine wraps along a glowing ribbon (`beams: {...: {look:
{texture: ...}}}`): rows run *across* the bolt - row 0 is one rim, the middle the core, the
last row the other rim - and columns repeat *along* it. The picture is added to the scene,
so black is invisible and the rims fade out by going dark. Each file here holds `FRAMES`
frames of SIZE x SIZE pixels stacked downwards.

Every pattern is built from whole periods over the tile's width, so it repeats without a
seam, and over the frames, so the animation loops.
"""
import math
import os
import random

from common import Canvas, PACK

OUT = os.path.join(PACK, "textures")
SIZE = 32
FRAMES = 4


def bump(d, width):
    """1 at d = 0, falling smoothly to 0 at `width`."""
    t = max(0.0, 1.0 - abs(d) / width)
    return t * t * (3 - 2 * t)


def paint(pixel):
    """A strip of frames; `pixel(u, d, f)` gives the colour at `u` along the tile (0..1),
    `d` from the core (-1..1 at the rims) and `f` through the loop (0..1)."""
    c = Canvas(SIZE, SIZE * FRAMES)

    def shade(x, y, _):
        frame, row = divmod(int(y), SIZE)
        d = (row + 0.5) / SIZE * 2 - 1
        # Whatever a pattern does, its light is gone at the rim.
        fade = min(1.0, (1 - abs(d)) / 0.25)
        return [min(1.0, max(0.0, v)) * fade for v in pixel((x + 0.5) / SIZE, d, frame / FRAMES)]

    c.shade(shade)
    return c


def layers(*parts):
    """Adds up (colour, strength) pairs."""
    return [sum(col[i] * k for col, k in parts) for i in range(3)]


def ringed(edge, ring, core):
    """The classic ray gun: a bright core threaded through rings that race along it."""
    def pixel(u, d, f):
        wave = 0.5 + 0.5 * math.cos((u * 2 - f) * math.tau)
        return layers((edge, bump(d, 1.1) * 0.7), (ring, wave ** 4 * bump(abs(d) - 0.6, 0.35)),
                      (core, bump(d, 0.42)))
    return paint(pixel)


def flame(edge, mid, core):
    """A heat ray: tongues of fire licking along a glowing bar."""
    def pixel(u, d, f):
        lick = 0.2 * math.sin((u + f) * math.tau) + 0.12 * math.sin((u * 3 - f) * math.tau + 1.3)
        reach = 0.75 + lick * (1 if d > 0 else -1)
        return layers((edge, bump(d, reach + 0.2)), (mid, bump(d, reach * 0.75) * 0.8), (core, bump(d, 0.35)))
    return paint(pixel)


def helix(edge, strand, core):
    """Two bright strands winding round a thin core."""
    def pixel(u, d, f):
        s = 0.55 * math.sin((u + f) * math.tau)
        near = max(bump(d - s, 0.2), bump(d + s, 0.2) * 0.6)
        return layers((edge, bump(d, 1.0) * 0.55), (strand, near), (core, bump(d, 0.25)))
    return paint(pixel)


def arc(edge, bolt, core):
    """A death ray: a jagged spark jumping about inside a soft tube."""
    def pixel(u, d, f):
        k = round(f * FRAMES)
        s = sum(math.sin((u * n + k * n * 0.37) * math.tau) * a for n, a in ((1, 0.28), (3, 0.18), (5, 0.1)))
        return layers((edge, bump(d, 1.0) * 0.6), (core, bump(d, 0.5) * 0.45), (bolt, bump(d - s, 0.17)))
    return paint(pixel)


def plasma(edge, blob, core):
    """The visitors' plasma: fat drops of light, swelling as they run."""
    def pixel(u, d, f):
        near = abs(((u * 2 - f) % 1.0) - 0.5) * 2          # 1 between two drops, 0 in one
        drop = (1 - near) ** 1.5
        return layers((edge, bump(d, 0.5 + 0.5 * drop) * 0.8), (blob, bump(d, 0.25 + 0.55 * drop) * drop),
                      (core, bump(d, 0.12 + 0.3 * drop)))
    return paint(pixel)


TEXTURES = (
    ("beam_ray", lambda: ringed((0.85, 0.05, 0.02), (1.0, 0.55, 0.15), (1.0, 0.95, 0.85))),
    ("beam_heat", lambda: flame((0.75, 0.12, 0.0), (1.0, 0.45, 0.05), (1.0, 0.95, 0.6))),
    ("beam_ion", lambda: helix((0.05, 0.2, 0.8), (0.45, 0.85, 1.0), (0.9, 1.0, 1.0))),
    ("beam_atom", lambda: ringed((0.15, 0.35, 0.8), (0.75, 0.95, 1.0), (1.0, 1.0, 1.0))),
    ("beam_mind", lambda: helix((0.4, 0.05, 0.7), (1.0, 0.5, 0.95), (1.0, 0.85, 1.0))),
    ("beam_death", lambda: arc((0.05, 0.5, 0.05), (0.85, 1.0, 0.7), (0.4, 1.0, 0.3))),
    ("beam_plasma", lambda: plasma((0.25, 0.1, 0.75), (0.65, 0.6, 1.0), (1.0, 0.95, 1.0))),
)


def lightning(size=512, bolts=11, seed=115, length=420):
    """A tiling picture of branching lightning on black, for the inside of a jump point
    (flight.jump_points.texture). The engine adds it to the scene, so black is invisible."""
    rnd = random.Random(seed)
    light = [[0.0] * size for _ in range(size)]

    def spot(x, y, r, power):
        # A soft dot; positions wrap round, so that the picture tiles.
        n = int(r * 3) + 1
        for dy in range(-n, n + 1):
            for dx in range(-n, n + 1):
                g = math.exp(-(dx * dx + dy * dy) / (r * r)) * power
                row = light[int(y + dy) % size]
                k = int(x + dx) % size
                row[k] = max(row[k], g)

    def bolt(x, y, heading, length, r, power):
        for n in range(int(length)):
            spot(x, y, r, power)
            if n % 6 == 0:  # the glow round it, wide and soft: every few steps will do
                spot(x, y, r * 7, power * 0.2)
            heading += rnd.gauss(0, 0.24)
            x, y = x + math.cos(heading) * 0.9, y + math.sin(heading) * 0.9
            if r > 0.9 and rnd.random() < 0.011:
                bolt(x, y, heading + rnd.choice((-0.9, 0.9)), length * 0.35, r * 0.6, power * 0.7)

    for _ in range(bolts):
        bolt(rnd.random() * size, rnd.random() * size, rnd.random() * math.tau, length, 1.15, 1.0)
    c = Canvas(size, size)
    c.shade(lambda x, y, _: (min(1.0, light[y][x]),) * 3)
    return c


def fire(size=256, seed=19):
    """A tiling picture of tongues of flame on black, for a craft whose engines have broken down
    (flight.breakdown.effect). The engine adds it to the scene, so black is invisible."""
    rnd = random.Random(seed)
    octaves = []
    for cells in (4, 8, 16, 32):
        octaves.append((cells, [[rnd.random() for _ in range(cells)] for _ in range(cells)]))

    def noise(x, y):
        # Smooth random hills; the grids wrap round, so that the picture tiles.
        total, power = 0.0, 0.5
        for cells, grid in octaves:
            gx, gy = x / size * cells, y / size * cells
            i, j = int(gx), int(gy)
            u, v = gx - i, gy - j
            u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
            a, b = grid[j % cells], grid[(j + 1) % cells]
            i, k = i % cells, (i + 1) % cells
            total += power * ((a[i] * (1 - u) + a[k] * u) * (1 - v) + (b[i] * (1 - u) + b[k] * u) * v)
            power *= 0.5
        return total / 0.9375

    def pixel(x, y, _):
        heat = max(0.0, (noise(x, y) - 0.47) / 0.3)
        # From dark red through orange to pale yellow, as it gets hotter.
        return min(1.0, heat * 1.6), min(1.0, max(0.0, heat * 1.25 - 0.22)), min(1.0, max(0.0, heat * 1.1 - 0.62))

    c = Canvas(size, size)
    c.shade(pixel)
    return c


def build_all():
    """Paints and writes every bolt texture. Returns (file name, width, height) rows."""
    os.makedirs(OUT, exist_ok=True)
    written = []
    for name, painter in TEXTURES:
        c = painter()
        c.save(os.path.join(OUT, f"{name}.png"))
        written.append((f"{name}.png", c.w, c.h))
    c = lightning()
    c.save(os.path.join(OUT, "jump_lightning.png"))
    written.append(("jump_lightning.png", c.w, c.h))
    # The arcs round a disabled craft (flight.disabled.effect): shorter, and closer together.
    c = lightning(256, 9, 83, 170)
    c.save(os.path.join(OUT, "disabled_arcs.png"))
    written.append(("disabled_arcs.png", c.w, c.h))
    # The fire over one with broken engines (flight.breakdown.effect).
    c = fire()
    c.save(os.path.join(OUT, "breakdown_fire.png"))
    written.append(("breakdown_fire.png", c.w, c.h))
    return written
