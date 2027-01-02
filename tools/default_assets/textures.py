"""Hull textures of the `default` campaign, painted procedurally.

Each texture is drawn on a `Canvas` (see common.py) from simple layers: a two-tone base
coat, panel seams with rivet rows, chrome trim bands, glowing portholes and a faction
insignia, then a light grime pass of fractal noise. Every hull texture also gets two
**damage variants** with the same layout, so the engine can swap them as a ship is hurt:

* `<name>_scorched.png` - soot blotches and heat-darkened paint;
* `<name>_burnt.png` - heavier blackening plus burn-through holes with glowing rims.

How the models map these images (see models.py) decides the layouts:

* *Rocket layout* (`guard_hull`, `senate_hull`, `cartel_hull`, `raider_hull`): u runs
  along the hull, nose at the left edge; v runs around it. Because the engine flips v,
  image row y holds v = 1 - y/H: rows 0 and H are the top of the hull, row H/2 the belly,
  row H/4 the left (-X) side and row 3H/4 the right (+X) side.
* *Around layout* (`dominion_hull`, `robot_tin`, `guard_station`): u runs around a
  Y-axis lathe (x = 0 faces the nose), v runs up its profile: the bottom row is the
  bottom of the saucer or tower, the top row its top.
* *Planar* (`prospector_hull`, `asteroid_rock`): tiles mapped onto box faces or a rock.

Insignia are original designs for this project: the Guard's winged star, the
Dominion's eclipse sigil, the Senate's sunburst seal, the Cartel's ringed diamond and
the Black Comet raiders' comet.
"""
import math
import os
import random

from common import Canvas, fbm, noise_grid, PACK

OUT = os.path.join(PACK, "textures")


def mix(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def grime(c, seed, amount=0.12, scale=24.0):
    """Darkens the canvas by up to `amount` with fractal noise (weathering)."""
    n = noise_grid(seed, c.w, c.h, scale)
    c.shade(lambda x, y, p: [v * (1 - amount * n[y][x]) for v in p])


def panel_lines(c, xs, ys, color, rivet_color, rivet_step=7, wrap=True):
    """Dark seams at the given columns and rows, each flanked by a rivet row."""
    for x in xs:
        c.rect(x, 0, x + 1, c.h, color, 0.7)
        for y in range(3, c.h, rivet_step):
            c.disc(x + 3.5, y, 1.1, rivet_color, 0.8, wrap=wrap)
    for y in ys:
        c.rect(0, y, c.w, y + 1, color, 0.7)
        for x in range(3, c.w, rivet_step):
            c.disc(x, y + 3.5, 1.1, rivet_color, 0.8, wrap=wrap)


def chrome_band(c, x0, x1):
    """A vertical chrome strip with a soft highlight - the trim band look."""
    for x in range(int(x0), int(x1)):
        t = (x - x0) / max(1, x1 - x0 - 1)
        k = 0.62 + 0.38 * math.sin(t * math.pi) ** 2
        c.rect(x, 0, x + 1, c.h, (0.86 * k, 0.88 * k, 0.93 * k))


def porthole(c, x, y, r, rim, glass, glow):
    c.glow(x, y, r * 2.2, glow, 0.35, wrap=True)
    c.disc(x, y, r + 2.2, rim, wrap=True)
    c.disc(x, y, r, glass, wrap=True)
    c.disc(x - r * 0.3, y - r * 0.3, r * 0.35, (1, 1, 0.95), 0.7, wrap=True)


def star_points(cx, cy, r_out, r_in, n=5, rot=-90):
    pts = []
    for i in range(n * 2):
        a = math.radians(rot + 180 * i / n)
        r = r_out if i % 2 == 0 else r_in
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def winged_star(c, cx, cy, s, body, star, outline):
    """The Interplanetary Guard insignia: a star in a roundel with swept wings of three
    feathers on each side, pointing along the hull."""
    for side in (-1, 1):
        for k in range(3):
            y0 = cy - s * 0.45 + k * s * 0.32
            length = s * (2.3 - k * 0.45)
            pts = [(cx + side * s * 0.6, y0), (cx + side * (s * 0.6 + length), y0 - s * 0.12),
                   (cx + side * (s * 0.6 + length * 0.86), y0 + s * 0.22), (cx + side * s * 0.6, y0 + s * 0.26)]
            if side < 0:
                pts = pts[::-1]
            c.polygon(pts, outline)
            inner = [(px + (cx - px) * 0.06, py + (cy - py) * 0.12) for px, py in pts]
            c.polygon(inner, body)
    c.disc(cx, cy, s * 0.95, outline)
    c.disc(cx, cy, s * 0.82, body)
    c.polygon(star_points(cx, cy, s * 0.72, s * 0.3), star)


def eclipse_sigil(c, cx, cy, s, glow, dark, ray):
    """The Umbral Dominion insignia: an eclipsed sun - a dark disc slightly off-centre
    over a glowing one, leaving a crescent - with eight short rays."""
    for i in range(8):
        a = math.radians(i * 45 + 22.5)
        p = [(cx + math.cos(a) * s * 1.2, cy + math.sin(a) * s * 1.2),
             (cx + math.cos(a + 0.12) * s * 1.75, cy + math.sin(a + 0.12) * s * 1.75),
             (cx + math.cos(a - 0.12) * s * 1.75, cy + math.sin(a - 0.12) * s * 1.75)]
        c.polygon(p, ray)
    c.glow(cx, cy, s * 1.6, glow, 0.5)
    c.disc(cx, cy, s, glow)
    c.disc(cx + s * 0.22, cy - s * 0.12, s * 0.9, dark)


def sunburst_seal(c, cx, cy, s, gold, navy, white):
    """The Solar Senate seal: a gold sunburst ring around a navy disc with a white star."""
    for i in range(16):
        a = math.radians(i * 22.5)
        p = [(cx + math.cos(a - 0.1) * s * 0.8, cy + math.sin(a - 0.1) * s * 0.8),
             (cx + math.cos(a) * s * 1.35, cy + math.sin(a) * s * 1.35),
             (cx + math.cos(a + 0.1) * s * 0.8, cy + math.sin(a + 0.1) * s * 0.8)]
        c.polygon(p, gold)
    c.disc(cx, cy, s * 0.9, gold)
    c.disc(cx, cy, s * 0.74, navy)
    c.polygon(star_points(cx, cy, s * 0.6, s * 0.25), white)


# ---------------------------------------------------------------------------------------
# Rocket-layout textures
# ---------------------------------------------------------------------------------------

def two_tone(c, top, belly, stripe, split=0.18, stripe_w=3):
    """Top colour over most of the hull, a belly band across the middle rows (the
    underside), and pinstripes along the boundary."""
    H = c.h
    lo, hi = H * (0.5 - split), H * (0.5 + split)
    c.shade(lambda x, y, p: belly if lo <= y < hi else top)
    for y in (lo - stripe_w - 2, hi + 2):
        c.rect(0, y, c.w, y + stripe_w, stripe)


def guard_hull():
    c = Canvas(512, 256)
    red, cream, teal = (0.80, 0.11, 0.08), (0.95, 0.90, 0.74), (0.08, 0.62, 0.60)
    two_tone(c, red, cream, teal)
    panel_lines(c, [64, 160, 256, 352, 448], [128], (0.25, 0.04, 0.03), (0.95, 0.7, 0.6))
    chrome_band(c, 18, 30)
    chrome_band(c, 470, 484)
    for side_row in (0.19, 0.81):  # portholes just above each side line
        for i in range(5):
            porthole(c, 92 + i * 30, 256 * side_row, 7, (0.8, 0.82, 0.88), (1.0, 0.85, 0.4), (1.0, 0.8, 0.3))
    for side_row in (0.25, 0.75):
        y = 256 * side_row
        for k in range(3):  # speed lines trailing the insignia
            c.rect(372, y - 10 + k * 8, 460 - k * 18, y - 7 + k * 8, cream)
        winged_star(c, 300, y, 20, cream, teal, (0.1, 0.1, 0.12))
    grime(c, 101)
    return c


def senate_hull():
    c = Canvas(512, 256)
    white, navy, gold = (0.94, 0.94, 0.96), (0.10, 0.14, 0.40), (0.95, 0.74, 0.25)
    c.shade(lambda x, y, p: white)
    for side in (0.25, 0.75):  # a navy flash along each side with gold edging
        y = 256 * side
        c.rect(0, y - 14, 512, y + 14, navy)
        c.rect(0, y - 17, 512, y - 14, gold)
        c.rect(0, y + 14, 512, y + 17, gold)
    panel_lines(c, [96, 224, 352], [], (0.55, 0.56, 0.6), (0.8, 0.8, 0.85), 9)
    chrome_band(c, 14, 22)
    for side in (0.17, 0.83):
        for i in range(4):
            porthole(c, 70 + i * 28, 256 * side, 6, gold, (0.75, 0.9, 1.0), (0.6, 0.85, 1.0))
    for side in (0.25, 0.75):
        sunburst_seal(c, 300, 256 * side, 19, gold, navy, white)
    grime(c, 202, 0.06)
    return c


def cartel_hull():
    c = Canvas(512, 256)
    mustard, brown = (0.85, 0.64, 0.15), (0.38, 0.23, 0.12)
    two_tone(c, mustard, brown, (0.2, 0.12, 0.06), split=0.22, stripe_w=4)
    rng = random.Random(303)
    for _ in range(14):  # patched cargo plates
        x, y = rng.randrange(0, 480), rng.randrange(0, 230)
        c.rect(x, y, x + rng.randrange(20, 50), y + rng.randrange(14, 30), (0.55, 0.40, 0.14), 0.45)
    panel_lines(c, [48, 128, 208, 288, 368, 448], [64, 192], (0.22, 0.13, 0.05), (0.9, 0.75, 0.4), 8)
    for side in (0.25, 0.75):  # the Cartel's ringed diamond
        cx, cy, s = 260, 256 * side, 22
        c.polygon([(cx, cy - s), (cx + s, cy), (cx, cy + s), (cx - s, cy)], brown)
        c.disc(cx, cy, s * 0.62, mustard)
        c.disc(cx, cy, s * 0.45, brown)
        c.disc(cx, cy, s * 0.2, mustard)
        for i in range(4):
            # Just above the side line: toward row 0 on the left side, row H on the right.
            porthole(c, 90 + i * 34, cy - 15 if side < 0.5 else cy + 15, 6, (0.75, 0.6, 0.3), (1.0, 0.8, 0.45),
                     (1.0, 0.7, 0.3))
    # Rust streaks running back along the hull: noise stretched 10x along u, made by
    # sampling a narrow noise image and interpolating across it.
    g = noise_grid(304, c.w // 10 + 2, c.h, 6, 3, step=2)

    def rust(x, y, p):
        i, t = divmod(x, 10)
        v = g[y][i] + (g[y][i + 1] - g[y][i]) * t / 10
        return mix(p, (0.42, 0.2, 0.08), 0.35 * max(0.0, v - 0.55) * 2.2)

    c.shade(rust)
    grime(c, 305, 0.15)
    return c


def raider_hull():
    """Black Comet raiders: gloss black with hot-rod flames licking back from the nose."""
    c = Canvas(512, 256)
    black = (0.07, 0.06, 0.06)
    c.shade(lambda x, y, p: black)
    nf = fbm(401, 3)
    wobble = [nf(y / 9, 0.5) for y in range(c.h)]  # one noise value per row
    yellow, orange, red = (1.0, 0.9, 0.3), (1.0, 0.5, 0.06), (0.85, 0.1, 0.05)

    def flame(x, y, p):
        # Each row's flame reaches back to a wavy limit: long tongues at the sides of
        # the hull, shorter on top and belly. Colour runs yellow -> orange -> red.
        side = abs(math.cos(2 * math.pi * y / 256))  # 1 at top/belly, 0 at the sides
        reach = 330 - 120 * side + 70 * math.sin(y / 256 * 2 * math.pi * 6) + 40 * (wobble[y] - 0.5)
        start = 70
        if x < start or x > reach:
            return p
        t = (x - start) / max(1, reach - start)
        col = mix(yellow, orange, min(1, t * 1.8)) if t < 0.55 else mix(orange, red, (t - 0.55) / 0.45)
        edge = min(1.0, (reach - x) / 6)
        return mix(p, col, edge)

    c.shade(flame)
    for side in (0.25, 0.75):  # the Black Comet: a white head with a streaming tail
        cx, cy = 420, 256 * side
        c.polygon([(cx, cy - 9), (cx + 70, cy - 2), (cx + 70, cy + 2), (cx, cy + 9)], (0.9, 0.9, 0.9))
        c.disc(cx, cy, 11, (0.95, 0.95, 0.95))
        c.disc(cx, cy, 6, (1.0, 0.45, 0.1))
    chrome_band(c, 490, 500)
    grime(c, 402, 0.08)
    return c


# ---------------------------------------------------------------------------------------
# Around-layout textures
# ---------------------------------------------------------------------------------------

def dominion_hull():
    c = Canvas(512, 256)
    violet, black, green = (0.40, 0.14, 0.60), (0.07, 0.06, 0.09), (0.55, 1.0, 0.25)
    H = 256
    # Rows from the bottom: v = 1 - y/H. Underside below v = 0.58, upper hull above.
    c.shade(lambda x, y, p: violet if (1 - y / H) > 0.58 else black)
    c.rect(0, H * (1 - 0.6), 512, H * (1 - 0.58) + 1, (0.6, 0.6, 0.7))  # rim seam
    for k in range(16):  # radial ribs, black on violet, violet on black
        x = k * 32
        c.rect(x, 0, x + 3, H * 0.4, (0.12, 0.04, 0.18))
        c.rect(x + 16, H * 0.44, x + 18, H, (0.25, 0.08, 0.35))
    y_ring = H * (1 - 0.25)  # the underside's engine ring
    c.rect(0, y_ring - 5, 512, y_ring + 5, green)
    for x in range(0, 512, 4):
        c.glow(x, y_ring, 12, green, 0.15, wrap=True)
    for k in range(32):  # a row of small green ports on the upper hull
        c.disc(k * 16 + 8, H * (1 - 0.66), 2.5, green, wrap=True)
    for cx in (128, 384):
        eclipse_sigil(c, cx, H * 0.2, 17, green, black, (0.62, 0.3, 0.85))
    grime(c, 501, 0.1)
    return c


def robot_tin():
    c = Canvas(256, 256)
    tin = (0.66, 0.66, 0.72)
    n = noise_grid(601, c.w, c.h, 30, 3)
    c.shade(lambda x, y, p: mix(tin, (0.55, 0.5, 0.66), n[y][x]))
    panel_lines(c, [64, 128, 192], [40, 128, 216], (0.25, 0.24, 0.3), (0.85, 0.85, 0.9), 8)
    for cx in (0, 128):  # chest panel facing the nose (u = 0), repeated at the back
        c.rect(cx - 26, 70, cx + 26, 118, (0.15, 0.12, 0.2), wrap=True)
        for i, col in enumerate([(1, 0.2, 0.2), (1, 0.85, 0.2), (0.4, 1, 0.3), (0.3, 0.7, 1)]):
            c.disc(cx - 18 + i * 12, 80, 4, col, wrap=True)
        c.disc(cx, 104, 10, (0.85, 0.85, 0.9), wrap=True)
        c.disc(cx, 104, 8, (0.1, 0.1, 0.12), wrap=True)
        c.rect(cx - 1, 96, cx + 1, 104, (0.55, 1.0, 0.25), wrap=True)
    grime(c, 602, 0.12, 16)
    return c


def guard_station():
    c = Canvas(512, 256)
    cream, red, warm = (0.93, 0.88, 0.72), (0.75, 0.12, 0.09), (1.0, 0.85, 0.45)
    c.shade(lambda x, y, p: cream)
    for x in range(0, 512, 32):  # deco pilasters
        c.rect(x, 0, x + 4, 256, red)
        c.rect(x + 4, 0, x + 5, 256, (0.6, 0.55, 0.45))
    rng = random.Random(701)
    for row in range(0, 256, 16):  # window rows, most lit
        for x in range(8, 512, 32):
            for k in range(3):
                lit = rng.random() < 0.8
                col = warm if lit else (0.2, 0.2, 0.25)
                c.rect(x + k * 7, row + 5, x + k * 7 + 4, row + 11, col)
    for y in (0, 128):
        c.rect(0, y, 512, y + 4, (0.82, 0.85, 0.9))
    grime(c, 702, 0.08)
    return c


# ---------------------------------------------------------------------------------------
# Planar textures
# ---------------------------------------------------------------------------------------

def prospector_hull():
    c = Canvas(256, 256)
    orange, grey = (0.93, 0.45, 0.08), (0.46, 0.48, 0.50)
    c.shade(lambda x, y, p: orange if (x // 128 + y // 128) % 2 == 0 else grey)
    panel_lines(c, [0, 64, 128, 192], [0, 64, 128, 192], (0.2, 0.15, 0.1), (0.85, 0.8, 0.7), 8)
    for y in range(200, 232):  # hazard stripes
        for x in range(256):
            if ((x + y) // 12) % 2 == 0:
                c.blend(x, y, (0.1, 0.1, 0.1))
            else:
                c.blend(x, y, (1.0, 0.8, 0.1))
    c.disc(64, 96, 14, (0.15, 0.15, 0.15))  # a stencilled pick-axe badge
    c.polygon([(52, 90), (76, 90), (66, 98), (62, 98)], (1.0, 0.8, 0.1))
    c.rect(62, 92, 66, 108, (1.0, 0.8, 0.1))
    grime(c, 801, 0.22, 20)
    return c


def asteroid_rock():
    c = Canvas(256, 256)
    n = noise_grid(901, c.w, c.h, 40, 5, step=2)
    c.shade(lambda x, y, p: mix((0.30, 0.27, 0.24), (0.58, 0.53, 0.47), n[y][x]))
    rng = random.Random(902)
    for _ in range(26):  # craters: a dark bowl with a lit rim
        x, y, r = rng.uniform(0, 256), rng.uniform(0, 256), rng.uniform(4, 18)
        c.disc(x, y, r + 1.5, (0.65, 0.6, 0.55), 0.5, wrap=True)
        c.disc(x, y, r, (0.2, 0.18, 0.16), 0.55, wrap=True)
    for _ in range(40):  # cosmium specks
        x, y = rng.uniform(0, 256), rng.uniform(0, 256)
        c.glow(x, y, 5, (0.4, 1.0, 0.8), 0.6, wrap=True)
        c.disc(x, y, 1.2, (0.7, 1.0, 0.9), wrap=True)
    return c


# ---------------------------------------------------------------------------------------
# Damage variants
# ---------------------------------------------------------------------------------------

def damaged(base, level, seed):
    """A copy of `base` with soot blotches (level 1, scorched) or heavier blackening and
    burn-through holes (level 2, burnt), or a wreck (level 3: a station module that has
    been destroyed but stays mounted - charred almost black, paint drained of colour,
    cracked, with ember-lit holes). Blotches are noise-edged discs; positions wrap
    around the texture edges so the seam of a lathed hull does not cut them off."""
    c = base.copy()
    rng = random.Random(seed)
    n = noise_grid(seed + 1, c.w, c.h, 14)
    count = {1: 9, 2: 18, 3: 26}[level]
    blots = [(rng.uniform(0, c.w), rng.uniform(0, c.h), rng.uniform(0.07, 0.16) * c.w) for _ in range(count)]
    soot = (0.05, 0.04, 0.035)
    strength = {1: 0.8, 2: 0.95, 3: 1.0}[level]
    overall = {1: 0.0, 2: 0.28, 3: 0.55}[level]
    grey = 0.7 if level == 3 else 0.0  # how far the paint is drained toward grey

    # Build the soot mask blot by blot, visiting only the pixels near each blot.
    mask = [[0.0] * c.w for _ in range(c.h)]
    for bx, by, r in blots:
        reach = int(r * 1.4) + 1
        for yy in range(int(by) - reach, int(by) + reach + 1):
            y = yy % c.h
            row = mask[y]
            for xx in range(int(bx) - reach, int(bx) + reach + 1):
                d = math.hypot(xx - bx, yy - by) / r
                if d < 1.4:
                    x = xx % c.w
                    m = 1 - d + 0.6 * (n[y][x] - 0.5)
                    if m > row[x]:
                        row[x] = m

    def shade(x, y, p):
        m = max(0.0, min(1.0, mask[y][x] * 1.6)) * strength
        lum = 0.3 * p[0] + 0.55 * p[1] + 0.15 * p[2]
        q = [(v + (lum - v) * grey) * (1 - overall) for v in p]
        return mix(q, soot, m)

    c.shade(shade)
    if level == 3:
        for _ in range(9):  # cracks: dark random walks across the plating
            x, y = rng.uniform(0, c.w), rng.uniform(0, c.h)
            a = rng.uniform(0, 2 * math.pi)
            for _ in range(rng.randrange(25, 60)):
                c.disc(x, y, 1.1, (0.0, 0.0, 0.0), wrap=True)
                a += rng.uniform(-0.6, 0.6)
                x, y = x + math.cos(a) * 2, y + math.sin(a) * 2
    if level >= 2:
        for _ in range(6 if level == 2 else 10):  # burn-through holes with glowing rims
            x, y, r = rng.uniform(0, c.w), rng.uniform(0, c.h), rng.uniform(0.008, 0.02) * c.w
            c.glow(x, y, r * 2.2, (1.0, 0.45, 0.08), 0.5, wrap=True)
            c.disc(x, y, r * 1.25, (0.75, 0.25, 0.04), wrap=True)
            c.disc(x, y, r, (0.0, 0.0, 0.0), wrap=True)
    return c


def module_drum(base, band, trim, flute, seed, badge=None):
    """Around-layout texture for a lathed station module (u around, v up the profile):
    vertical fluting (the art-deco column look), two coloured bands with trim lines and
    rivets, and an optional badge painter called at two places around."""
    c = Canvas(256, 256)
    c.shade(lambda x, y, p: base if (x // 8) % 2 == 0 else mix(base, flute, 0.35))
    for y0, y1 in ((40, 72), (176, 200)):
        c.rect(0, y0, 256, y1, band)
        c.rect(0, y0 - 3, 256, y0, trim)
        c.rect(0, y1, 256, y1 + 3, trim)
        for x in range(4, 256, 10):
            c.disc(x, y0 + 5, 1.2, trim, wrap=True)
            c.disc(x, y1 - 5, 1.2, trim, wrap=True)
    if badge:
        for cx in (64, 192):
            badge(c, cx, 128)
    grime(c, seed, 0.1, 18)
    return c


def guard_turret():
    cream, red, chrome = (0.93, 0.88, 0.72), (0.78, 0.11, 0.08), (0.85, 0.87, 0.92)
    return module_drum(cream, red, chrome, (0.6, 0.5, 0.35), 1101,
                       lambda c, x, y: winged_star(c, x, y, 13, (0.95, 0.9, 0.75), (0.08, 0.62, 0.6), (0.1, 0.1, 0.12)))


def guard_shield_generator():
    chrome, teal, red = (0.80, 0.83, 0.88), (0.08, 0.62, 0.60), (0.78, 0.11, 0.08)
    return module_drum(chrome, teal, red, (0.4, 0.42, 0.5), 1201)


def dominion_turret_pod():
    violet, black, green = (0.40, 0.14, 0.60), (0.07, 0.06, 0.09), (0.55, 1.0, 0.25)
    return module_drum(violet, black, green, (0.12, 0.04, 0.18), 1301,
                       lambda c, x, y: eclipse_sigil(c, x, y, 14, green, black, (0.62, 0.3, 0.85)))


def dominion_shield_pod():
    """The shield pod's glowing core: swirling bands of acid green energy."""
    c = Canvas(256, 256)
    n = noise_grid(1401, 256, 256, 32, 4, step=2)
    dark, mid, hot = (0.05, 0.25, 0.05), (0.35, 0.85, 0.15), (0.85, 1.0, 0.6)

    def energy(x, y, p):
        # Bands that twist with the noise: a sine of height bent by the noise value.
        t = 0.5 + 0.5 * math.sin(y / 256 * 2 * math.pi * 5 + n[y][x] * 9)
        return mix(dark, mid, t) if t < 0.8 else mix(mid, hot, (t - 0.8) / 0.2)

    c.shade(energy)
    return c


def sky_eye_probe():
    chrome, red, teal = (0.84, 0.86, 0.91), (0.78, 0.11, 0.08), (0.08, 0.62, 0.60)
    return module_drum(chrome, red, teal, (0.55, 0.58, 0.66), 1501,
                       lambda c, x, y: winged_star(c, x, y, 12, (0.95, 0.9, 0.75), teal, (0.1, 0.1, 0.12)))


def jammer_buoy():
    violet, black, green = (0.40, 0.14, 0.60), (0.07, 0.06, 0.09), (0.55, 1.0, 0.25)
    return module_drum(violet, black, green, (0.05, 0.02, 0.08), 1601)


def station_skin(base, pilaster, band, window, seed, row_step=16, stripe=None):
    """A Guard facility skin in the around layout (256 square): pilasters, rows of lit
    windows, chrome bands and an optional hazard stripe band - the guard_station look
    in other colours, so each facility reads as its own building."""
    c = Canvas(256, 256)
    c.shade(lambda x, y, p: base)
    for x in range(0, 256, 32):
        c.rect(x, 0, x + 4, 256, pilaster)
        c.rect(x + 4, 0, x + 5, 256, mix(pilaster, (0, 0, 0), 0.4))
    rng = random.Random(seed)
    for row in range(0, 256, row_step):
        for x in range(8, 256, 32):
            for k in range(3):
                col = window if rng.random() < 0.75 else (0.2, 0.2, 0.25)
                c.rect(x + k * 7, row + 5, x + k * 7 + 4, row + 11, col)
    for y in (0, 128):
        c.rect(0, y, 256, y + 4, band)
    if stripe:
        for y in range(224, 240):
            for x in range(256):
                c.blend(x, y, (0.1, 0.1, 0.1) if ((x + y) // 8) % 2 == 0 else stripe)
    grime(c, seed + 1, 0.1, 18)
    return c


def mining_facility():
    """Ore refinery: rust-orange and cream with a hazard stripe."""
    return station_skin((0.86, 0.80, 0.66), (0.72, 0.32, 0.10), (0.82, 0.85, 0.9), (1.0, 0.8, 0.4), 1701,
                        stripe=(1.0, 0.78, 0.1))


def research_station():
    """Observatory: cream and teal with dense, cool-lit laboratory windows."""
    return station_skin((0.94, 0.91, 0.80), (0.08, 0.55, 0.55), (0.85, 0.87, 0.92), (0.75, 0.92, 1.0), 1801, row_step=12)


def manufacturing_center():
    """Orbital factory: red and cream with warm furnace-lit windows and hazard trim."""
    return station_skin((0.90, 0.84, 0.70), (0.72, 0.10, 0.08), (0.80, 0.82, 0.88), (1.0, 0.65, 0.3), 1901,
                        row_step=20, stripe=(1.0, 0.78, 0.1))


def cargo_pod():
    """Planar tile for cargo containers (8 m per tile): ribbed cream plating, a red
    band with a stencilled star, rivets and hazard-striped edges."""
    c = Canvas(256, 256)
    c.shade(lambda x, y, p: (0.92, 0.87, 0.72) if (x // 16) % 2 == 0 else (0.84, 0.79, 0.64))
    c.rect(0, 96, 256, 160, (0.76, 0.11, 0.08))
    c.polygon(star_points(128, 128, 22, 9), (0.95, 0.9, 0.75))
    for y in (0, 248):
        for yy in range(y, y + 8):
            for x in range(256):
                c.blend(x, yy, (0.1, 0.1, 0.1) if ((x + yy) // 8) % 2 == 0 else (1.0, 0.78, 0.1))
    panel_lines(c, [0, 128], [92, 164], (0.3, 0.25, 0.2), (0.8, 0.8, 0.85), 8)
    grime(c, 2001, 0.12, 20)
    return c


def scaffold():
    """Construction girders: diagonal yellow and black hazard bands with dark edges and
    bolt heads (u runs along a girder, v around it)."""
    c = Canvas(256, 256)
    c.shade(lambda x, y, p: (1.0, 0.80, 0.12) if ((x + y) // 32) % 2 == 0 else (0.09, 0.08, 0.07))
    for y in range(0, 256, 64):  # the girder's edges (four sides around)
        c.rect(0, y, 256, y + 4, (0.25, 0.22, 0.18))
    for x in range(8, 256, 32):
        for y in range(32, 256, 64):
            c.disc(x, y, 3, (0.55, 0.55, 0.58), wrap=True)
    grime(c, 2101, 0.2, 16)
    return c


# Station module textures also get a `_wrecked` variant (a destroyed module left in place).
MODULE_TEXTURES = {"guard_turret", "guard_shield_generator", "dominion_turret_pod", "dominion_shield_pod",
                   "senate_turret", "raider_turret"}

def visitor_dark():
    """The dark craft's skin: charcoal plates with lighter seams, light enough to be told from
    the sky behind it."""
    c = Canvas(256, 256)
    n = noise_grid(1701, c.w, c.h, 48, 4, step=2)
    c.shade(lambda x, y, p: mix((0.15, 0.155, 0.18), (0.25, 0.26, 0.30), n[y][x]))
    seam, faint = (0.42, 0.44, 0.50), (0.30, 0.31, 0.36)
    for k in range(0, 256, 32):  # a net of triangles
        for i in range(256):
            for x in (k + i, k - i):
                c.blend(x % 256, i, seam if k % 64 == 0 else faint, 0.55)
        c.rect(0, k, 256, k + 1, faint)
    rng = random.Random(1702)
    for _ in range(26):  # marks that may be writing
        x, y = rng.randrange(8, 240), rng.randrange(8, 240)
        for i in range(rng.randrange(2, 5)):
            c.rect(x + i * 4, y, x + i * 4 + 2, y + rng.choice((2, 5, 8)), (0.52, 0.48, 0.66))
    return c


def visitor_pearl():
    """The pale craft's skin: one piece, no seam, a sheen that shifts along it."""
    c = Canvas(256, 256)
    def sheen(x, y, p):
        a = 0.5 + 0.5 * math.sin((x / 256 + 0.25 * math.sin(y / 256 * math.tau)) * math.tau)
        b = 0.5 + 0.5 * math.sin((y / 256 * 2 + 0.3) * math.tau)
        base = mix((0.78, 0.80, 0.86), (0.93, 0.92, 0.95), b)
        return mix(base, (0.84, 0.80, 0.95), a * 0.5)
    c.shade(sheen)
    return c


TEXTURES = [
    ("guard_hull", guard_hull), ("senate_hull", senate_hull), ("cartel_hull", cartel_hull),
    ("raider_hull", raider_hull), ("dominion_hull", dominion_hull), ("robot_tin", robot_tin),
    ("guard_station", guard_station), ("prospector_hull", prospector_hull), ("asteroid_rock", asteroid_rock),
    ("guard_turret", guard_turret), ("guard_shield_generator", guard_shield_generator),
    ("dominion_turret_pod", dominion_turret_pod), ("dominion_shield_pod", dominion_shield_pod),
    ("sky_eye_probe", sky_eye_probe), ("jammer_buoy", jammer_buoy),
    ("mining_facility", mining_facility), ("research_station", research_station),
    ("manufacturing_center", manufacturing_center), ("cargo_pod", cargo_pod), ("scaffold", scaffold),
    ("visitor_dark", visitor_dark), ("visitor_pearl", visitor_pearl),
]


def senate_turret():
    white, navy, gold = (0.94, 0.94, 0.96), (0.10, 0.14, 0.40), (0.95, 0.74, 0.25)
    return module_drum(white, navy, gold, (0.55, 0.56, 0.6), 1801, lambda c, x, y: sunburst_seal(c, x, y, 12, gold, navy, white))


def raider_turret():
    """The pirates' turret: a stolen one, painted black and orange over whatever it was before."""
    black, flame, chrome = (0.10, 0.09, 0.09), (1.0, 0.45, 0.06), (0.85, 0.87, 0.92)
    return module_drum(black, flame, chrome, (0.45, 0.16, 0.08), 1901, lambda c, x, y: c.disc(x, y, 9, (0.95, 0.95, 0.95)))


def bailiff_hull():
    """The pirates' frigate. Behind the neck: plates of several owners under hot-rod flames. In
    front: a face. The prow is round, so the texture wraps round it like the peel of an orange:
    a mouth that is a straight band here, from one side under the chin (row H/2) to the other, is
    a wide smile to anybody in front of it."""
    c = Canvas(512, 256)
    H, neck = 256, 178
    black, white, skin = (0.07, 0.06, 0.06), (0.96, 0.95, 0.90), (1.0, 0.62, 0.10)
    yellow, orange, red = (1.0, 0.9, 0.3), (1.0, 0.5, 0.06), (0.85, 0.1, 0.05)
    plates = [(0.36, 0.54, 0.53), (0.73, 0.64, 0.42), (0.44, 0.50, 0.53), (0.60, 0.29, 0.17), (0.79, 0.76, 0.69), (0.93, 0.88, 0.72)]
    rng = random.Random(2001)
    xs = [neck, 226, 262, 318, 356, 412, 460, 512]
    for i, (x0, x1) in enumerate(zip(xs, xs[1:])):
        y = -rng.randrange(0, 20)
        while y < H:
            h = rng.randrange(30, 62)
            c.rect(x0, max(0, y), x1, min(H, y + h), plates[rng.randrange(len(plates))])
            c.rect(x0, max(0, y), x1, min(H, max(0, y) + 2), (0.16, 0.13, 0.12), 0.8)
            y += h
    panel_lines(c, xs[1:-1], [], (0.16, 0.13, 0.12), (0.85, 0.82, 0.74), 8)
    nf = fbm(2002, 3)
    wobble = [nf(y / 9, 0.5) for y in range(H)]

    def flame(x, y, p):
        # As on a hot-rod (raider_hull), but from the neck back: seven tongues round the hull.
        reach = neck + 96 + 66 * math.sin(y / H * 2 * math.pi * 7) + 50 * (wobble[y] - 0.5)
        if x < neck or x > reach:
            return p
        t = (x - neck) / max(1, reach - neck)
        col = mix(yellow, orange, min(1, t * 1.8)) if t < 0.55 else mix(orange, red, (t - 0.55) / 0.45)
        return mix(p, col, min(1.0, (reach - x) / 5))

    c.shade(flame)
    c.rect(0, 0, neck, H, skin)
    # The mouth: red lips, white teeth with gaps between them, and one of gold.
    def band(x0, x1, y0, y1, color):
        # A band across the chin whose ends come to a point further back: the corners of the smile.
        pts = [(x0, y0 + 14), (x0 - 2, H / 2), (x0, y1 - 14), (x1 + 10, y1), (x1, y1 - 18), (x1 + 2, H / 2), (x1, y0 + 18), (x1 + 10, y0)]
        c.polygon(pts, color)
    band(62, 100, 52, 204, red)
    band(68, 94, 62, 194, white)
    for k in range(1, 12):
        c.rect(60, 62 + k * 11 - 1, 104, 62 + k * 11 + 1, black, 0.85) if 66 < 62 + k * 11 < 190 else None
    c.rect(68, 107, 94, 116, (0.95, 0.72, 0.15))
    c.rect(80, 74, 82, 182, black, 0.85)
    # The eyes, either side of the top (rows 0 and H): one wide open, one under a patch.
    c.disc(70, 27, 17, black)
    c.disc(70, 27, 15, white)
    c.disc(64, 30, 7, black)
    c.disc(61, 28, 2.4, white)
    c.polygon([(92, 6), (98, 8), (96, 46), (88, 44)], black)            # a raised eyebrow
    c.polygon([(60, 198), (66, 194), (160, 176), (160, 182), (70, 202)], black)  # the patch's strap, back to the neck
    c.polygon([(50, 256), (50, 251), (62, 240), (66, 246)], black)      # and over the forehead
    c.polygon([(50, 0), (50, 4), (44, 12), (40, 10)], black)
    c.disc(70, 228, 18, black)
    c.disc(70, 228, 13, (0.16, 0.14, 0.15))
    for k in range(3):                                                  # a scar, with its stitches
        c.rect(112 + k * 10, 218, 114 + k * 10, 232, red)
    c.rect(106, 224, 140, 226, red)
    # Where the paint of the head stops: a row of rivets.
    panel_lines(c, [neck - 1], [], (0.16, 0.13, 0.12), (0.85, 0.82, 0.74), 8)
    grime(c, 2003, 0.10)
    return c


def corporate_hull():
    """The directors' shuttle: deep teal over cream with gold lines, and on each side the only crest
    a board of directors could agree on, a graph that goes up."""
    c = Canvas(512, 256)
    teal, cream, gold = (0.04, 0.42, 0.44), (0.96, 0.93, 0.84), (0.95, 0.76, 0.30)
    two_tone(c, teal, cream, gold, split=0.25, stripe_w=3)
    for y in (48, 208):  # a second, thinner line above the first
        c.rect(0, y - 1, 512, y + 1, gold)
    panel_lines(c, [150, 420], [], (0.02, 0.24, 0.26), (0.55, 0.85, 0.85), 11)
    for x0, x1 in ((6, 20), (490, 506)):
        chrome_band(c, x0, x1)
    # The hull is as far round as it is long, and the picture is twice as wide as it is high: what
    # is to be round on the ship is drawn twice as wide here.
    def oval(cx, cy, r, color):
        c.polygon([(cx + 2 * r * math.cos(k * math.pi / 12), cy + r * math.sin(k * math.pi / 12)) for k in range(24)], color)

    for y, up in ((34, -1), (222, 1)):  # v runs over the top, so "up" differs from side to side
        for i in range(5):  # picture windows, none of them small
            x = 150 + i * 38
            oval(x, y, 7.5, (0.92, 0.94, 0.97))
            oval(x, y, 5.6, (1.0, 0.92, 0.66))
        oval(378, y, 11.5, gold)
        oval(378, y, 10, teal)
        graph = [(363, -4), (372, 0), (380, -2), (393, 5)]
        for (xa, ya), (xb, yb) in zip(graph, graph[1:]):
            for i in range(25):
                t = i / 24
                oval(xa + (xb - xa) * t, y + up * (ya + (yb - ya) * t), 1.0, gold)
    return c


def visitor_vast():
    """The skin of the visitors' great ship: one dark sheet, a shade lighter here and there, and so
    few seams that one is never sure of having seen any."""
    c = Canvas(256, 256)
    n = noise_grid(2401, c.w, c.h, 64, 4, step=2)
    c.shade(lambda x, y, p: mix((0.115, 0.12, 0.14), (0.19, 0.195, 0.225), n[y][x]))
    for k in range(256):
        c.blend(k, k, (0.30, 0.31, 0.36), 0.5)
        c.blend(k, 255 - k, (0.30, 0.31, 0.36), 0.5)
    c.rect(0, 128, 256, 129, (0.28, 0.29, 0.33), 0.5)
    return c


def summit_chamber():
    """The wall of Concordia's council chamber, in the around layout: four tall arched windows with
    light behind them, between white pilasters on a navy wall. Row 255 is the floor."""
    c = Canvas(256, 256)
    navy, white, gold, warm = (0.12, 0.17, 0.42), (0.95, 0.95, 0.97), (0.95, 0.74, 0.25), (1.0, 0.90, 0.58)
    c.shade(lambda x, y, p: navy)
    for k in range(4):
        x = 64 * k
        c.rect(x, 0, x + 9, 256, white)
        c.rect(x + 9, 0, x + 11, 256, (0.60, 0.62, 0.70))
        mid = x + 37
        c.disc(mid, 82, 19, gold)
        c.rect(mid - 19, 82, mid + 19, 214, gold)
        c.disc(mid, 82, 15, warm)
        c.rect(mid - 15, 82, mid + 15, 210, warm)
        c.rect(mid - 1, 67, mid + 1, 210, navy)
        for y in (82, 124, 167):
            c.rect(mid - 15, y, mid + 15, y + 3, navy)
    for y0, y1, col in ((0, 20, white), (20, 26, gold), (232, 238, gold), (238, 256, white)):
        c.rect(0, y0, 256, y1, col)
    grime(c, 2201, 0.05)
    return c


def summit_petal():
    """One petal of Concordia, from its root (u = 0) to the landing pad (u = 1): marble flags with a
    navy carpet up the middle, gold lines that follow the edge, and the Senate's sun."""
    c = Canvas(512, 256)
    navy, gold, white = (0.11, 0.16, 0.40), (0.95, 0.74, 0.25), (0.95, 0.95, 0.96)
    n = noise_grid(2301, c.w, c.h, 40, 4, step=2)
    c.shade(lambda x, y, p: mix((0.86, 0.87, 0.91), (0.97, 0.97, 0.98), n[y][x]))
    for x in range(0, 512, 32):  # the joints between the flags
        c.rect(x, 0, x + 1, 256, (0.66, 0.68, 0.74))
    for y in range(0, 256, 32):
        c.rect(0, y, 512, y + 1, (0.66, 0.68, 0.74))
    half = [(0, 24), (26, 37), (56, 42), (84, 36), (108, 24), (128, 17)]  # the leaf, in metres (models.py)
    for side in (-1, 1):
        for (r0, w0), (r1, w1) in zip(half, half[1:]):
            edge = lambda r, w, inset: (r * 4.0, 128 + side * (w - inset) * 256 / 88)
            c.polygon([edge(r0, w0, 4.5), edge(r1, w1, 4.5), edge(r1, w1, 7.5), edge(r0, w0, 7.5)], gold)
    c.rect(0, 108, 512, 148, gold)
    c.rect(0, 111, 512, 145, navy)
    for x in range(24, 512, 36):  # lamps along the carpet
        for y in (101, 155):
            c.disc(x, y, 3.2, (1.0, 0.92, 0.6))
    sunburst_seal(c, 226, 128, 44, gold, navy, white)
    grime(c, 2302, 0.05)
    return c


TEXTURES += [("senate_turret", senate_turret), ("raider_turret", raider_turret), ("bailiff_hull", bailiff_hull),
             ("corporate_hull", corporate_hull), ("summit_chamber", summit_chamber), ("summit_petal", summit_petal),
             ("visitor_vast", visitor_vast)]


# The Regent's own things: black lacquer, violet satin, and gold wherever gold will stay on. The
# black is a plum, not a true black, or his ship would be a hole in the stars.
INK, SATIN, GILT, EYE_GREEN = (0.135, 0.105, 0.175), (0.40, 0.13, 0.58), (0.95, 0.74, 0.25), (0.62, 1.0, 0.55)


def oculus(c, cx, cy, rx, ry, pane):
    """A round window in a gold rim, as an ellipse of `rx` by `ry` pixels: a picture that is
    stretched on the hull is drawn squeezed here. All the Regent's windows are monocles."""
    def oval(k, color, dx=0.0, dy=0.0, a=1.0):
        c.polygon([(cx + rx * (dx + k * math.cos(t * math.pi / 12)), cy + ry * (dy + k * math.sin(t * math.pi / 12)))
                   for t in range(24)], color, a)
    oval(1.28, (0.30, 0.20, 0.06))
    oval(1.2, GILT)
    oval(0.92, mix(pane, (0, 0, 0), 0.45))
    oval(0.78, pane)
    oval(0.26, (1.0, 1.0, 0.95), -0.3, -0.3)


def regent_hull():
    """The hull of the Regent's ship and of his shuttle (rocket layout): black lacquer between gold
    pinstripes, a violet sash down each side, and a row of monocles to look out of."""
    c = Canvas(512, 256)
    n = noise_grid(2501, c.w, c.h, 60, 4, step=2)
    c.shade(lambda x, y, p: mix(INK, (0.20, 0.165, 0.255), n[y][x]))
    for y in range(8, 256, 16):  # the lacquer is fluted, like a good walking-stick
        c.rect(0, y, 512, y + 1, (0.07, 0.05, 0.10), 0.8)
        c.rect(0, y + 1, 512, y + 2, (0.34, 0.28, 0.44), 0.55)
    for y in (64, 192):  # the two sides
        c.rect(0, y - 17, 512, y + 17, SATIN)
        for k in (-17, 15):
            c.rect(0, y + k, 512, y + k + 2, GILT)
        for x in range(24, 512, 48):
            oculus(c, x, y, 8, 9, EYE_GREEN)
            c.polygon([(x + 21, y), (x + 24, y - 8), (x + 27, y), (x + 24, y + 8)], GILT)
    for y in (0, 128):  # a gold line along the back and the keel
        c.rect(0, y - 1, 512, y + 1, GILT)
    c.rect(0, 254, 512, 256, GILT)
    for x in (100, 292, 436):  # hoops
        c.rect(x, 0, x + 5, 256, GILT)
        c.rect(x + 5, 0, x + 7, 256, (0.45, 0.32, 0.10))
    grime(c, 2502, 0.06)
    return c


def regent_cape():
    """The cape that his ship wears: black cloth with the sheen of its folds, embroidered with
    eclipses, and more gold the nearer it comes to the hem. u runs round the ship from its left
    side over the back; row 255 is at the neck, row 0 the hem."""
    c = Canvas(512, 256)
    n = noise_grid(2601, c.w, c.h, 30, 4, step=2)
    c.shade(lambda x, y, p: mix(mix(INK, (0.19, 0.13, 0.25), n[y][x]), SATIN, 0.30 * max(0.0, 1 - y / 150)))
    for k in range(9):  # seams that run down the folds
        x = 32 + 56 * k
        c.rect(x, 0, x + 1, 256, (0.30, 0.20, 0.40), 0.8)
    for k in range(8):  # one large eclipse in each panel, and a small one above it
        x = 60 + 56 * k
        eclipse_sigil(c, x, 86, 11, GILT, INK, (0.62, 0.3, 0.85))
        if k < 7:
            eclipse_sigil(c, x + 28, 150, 5, GILT, INK, (0.62, 0.3, 0.85))
    for k in range(0, 512, 16):  # the border: two lines of cord and a row of gold scallops
        c.disc(k + 8, 44, 7.5, GILT, wrap=True)
        c.disc(k + 8, 46, 5.0, SATIN, wrap=True)
    c.rect(0, 30, 512, 40, SATIN)
    for y0, y1 in ((0, 7), (11, 13), (28, 31), (40, 44)):
        c.rect(0, y0, 512, y1, GILT)
    for k in range(0, 512, 16):
        c.polygon([(k, 21), (k + 8, 14), (k + 16, 21), (k + 8, 27)], GILT)
    c.rect(0, 246, 512, 256, GILT)
    grime(c, 2602, 0.06)
    return c


def regent_lens():
    """The glass of a monocle (around layout): the top and the bottom rows are its two middles, the row
    half way its edge. Green light in rings that darken towards the edge, where a violet
    coating shows, and the two bright bars of a window that is not in the room."""
    c = Canvas(256, 256)

    def glass(x, y, p):
        d = 1 - abs(y - 127.5) / 127.5            # 0 in the middle of a face, 1 at the edge
        d = 1 - d if d > 1 else d
        rim = d ** 2.4
        base = mix((0.80, 1.0, 0.70), (0.16, 0.52, 0.24), min(1.0, d * 1.15))
        base = mix(base, (0.44, 0.16, 0.66), rim)
        ring = 0.5 + 0.5 * math.cos(d * math.pi * 9)
        base = [v * (0.86 + 0.14 * ring) for v in base]
        # The glint: between two angles and two radii, soft at its edges.
        for a0, a1, r0, r1, k in ((0.055, 0.165, 0.48, 0.80, 0.9), (0.19, 0.225, 0.50, 0.78, 0.7), (0.60, 0.68, 0.62, 0.78, 0.45)):
            u = x / 256 if y < 128 else 1 - x / 256   # the same way round from either side
            e = min((u - a0) * 60, (a1 - u) * 60, (d - r0) * 16, (r1 - d) * 16, 1.0)
            if e > 0:
                base = mix(base, (1.0, 1.0, 0.94), k * e)
        return base

    c.shade(glass)
    return c


def citadel_hull():
    """The great disc of the Citadel (around layout, as `dominion_hull`): black below with a ring of
    green light, violet and black gores above with gold seams, and monocles all round."""
    c = Canvas(512, 256)
    H = 256
    n = noise_grid(2701, c.w, c.h, 40, 4, step=2)
    under, plum = (0.115, 0.09, 0.15), (0.33, 0.11, 0.48)

    def coat(x, y, p):
        v = 1 - y / H
        if v < 0.56:
            return mix(under, (0.19, 0.16, 0.24), n[y][x])
        return mix(plum if (x // 64) % 2 == 0 else INK, (0.5, 0.25, 0.66) if (x // 64) % 2 == 0 else (0.24, 0.19, 0.31), 0.5 * n[y][x])

    c.shade(coat)
    for k in range(32):  # ribs below
        c.rect(k * 16, H * 0.46, k * 16 + 2, H, (0.05, 0.04, 0.07), 0.9)
    for k in range(8):  # gold seams above, and the lamps of the promenade
        c.rect(k * 64 - 1, 0, k * 64 + 2, H * 0.43, GILT)
    c.rect(0, 0, 2, H * 0.43, GILT)
    for v in (0.58, 0.74, 0.97):
        y = H * (1 - v)
        c.rect(0, y - 2, 512, y + 2, GILT)
    for k in range(16):
        oculus(c, 32 * k + 16, H * (1 - 0.66), 6.5, 8, EYE_GREEN)
    for k in range(8):
        eclipse_sigil(c, 64 * k + 32, H * (1 - 0.855), 11, GILT if k % 2 else (0.55, 1.0, 0.25), (0.07, 0.06, 0.09), (0.62, 0.3, 0.85))
    y = H * (1 - 0.25)
    c.rect(0, y - 6, 512, y + 6, (0.55, 1.0, 0.25))
    for x in range(0, 512, 4):
        c.glow(x, y, 14, (0.55, 1.0, 0.25), 0.14, wrap=True)
    for v in (0.12, 0.40):
        y = H * (1 - v)
        c.rect(0, y - 1, 512, y + 2, (0.50, 0.36, 0.14))
        for k in range(64):
            c.disc(8 * k + 4, y - 9, 1.5, (1.0, 0.86, 0.5), wrap=True)
    grime(c, 2702, 0.08)
    return c


def citadel_wall():
    """The walls of the Citadel's tiers (around layout): tall windows that run up into a monocle each,
    between violet pilasters with gold edges. Row 255 is the floor."""
    c = Canvas(256, 256)
    lit, warm = (0.50, 0.86, 0.36), (0.80, 1.0, 0.62)
    n = noise_grid(2801, c.w, c.h, 30, 4, step=2)
    c.shade(lambda x, y, p: mix((0.10, 0.08, 0.135), (0.18, 0.14, 0.23), n[y][x]))
    for k in range(4):
        x = 64 * k
        c.rect(x, 0, x + 14, 256, SATIN)
        for e in (0, 12):
            c.rect(x + e, 0, x + e + 2, 256, GILT)
        mid = x + 39
        oculus(c, mid, 68, 15, 15, warm)
        for w in (-11, 0, 11):  # three lancets below it, the middle one the tallest
            top = 100 if w == 0 else 112
            c.rect(mid + w - 4.5, top - 3, mid + w + 4.5, 226, GILT)
            c.rect(mid + w - 3, top, mid + w + 3, 223, (0.20, 0.42, 0.16))
            for y in range(top, 223, 14):
                c.rect(mid + w - 3, y, mid + w + 3, min(223, y + 11), lit if (y // 14 + k + w) % 5 else (0.24, 0.34, 0.22))
    for y0, y1, col in ((0, 10, GILT), (10, 20, SATIN), (20, 24, GILT), (232, 236, GILT), (236, 248, SATIN), (248, 256, GILT)):
        c.rect(0, y0, 256, y1, col)
    grime(c, 2802, 0.06)
    return c


TEXTURES += [("regent_hull", regent_hull), ("regent_cape", regent_cape), ("regent_lens", regent_lens),
             ("citadel_hull", citadel_hull), ("citadel_wall", citadel_wall)]


def deco_panel():
    """The default skin's nine-slice panel (96 x 96, corners 24): deep navy, a gold
    frame with an inner pinstripe, and stepped art-deco corner ornaments in the corner
    squares, so they stay crisp when the panel stretches."""
    gold, dark_gold, navy, red = (0.86, 0.70, 0.34), (0.55, 0.42, 0.18), (0.07, 0.08, 0.17), (0.75, 0.16, 0.12)
    c = Canvas(96, 96, navy)
    c.rect(0, 0, 96, 3, gold)
    c.rect(0, 93, 96, 96, gold)
    c.rect(0, 0, 3, 96, gold)
    c.rect(93, 0, 96, 96, gold)
    for k in (7,):  # the pinstripe
        c.rect(k, k, 96 - k, k + 1, dark_gold)
        c.rect(k, 95 - k, 96 - k, 96 - k, dark_gold)
        c.rect(k, k, k + 1, 96 - k, dark_gold)
        c.rect(95 - k, k, 96 - k, 96 - k, dark_gold)
    # Stepped corner ornaments: three nested squares and a red jewel, in each corner.
    for cx, cy in ((3, 3), (77, 3), (3, 77), (77, 77)):
        for s, col in ((16, gold), (11, navy), (7, gold), (3, red)):
            o = (16 - s) // 2
            c.rect(cx + o, cy + o, cx + o + s, cy + o + s, col)
    return c


def portrait(kind):
    """A comms-panel face (128 x 96) for the default campaign's voices (Stage 6.6): a
    head-and-shoulders silhouette on a green CRT screen with scanlines. `guard` wears
    the Guard's finned silver helmet and dark visor; `colony` a controller's headset;
    `control` the same under the Guard's peaked cap; `captain` a freighter captain's soft cap
    and beard; `raider` a bandana, an eye patch, a gold ring in the ear and a striped shirt under
    a coat; `dominion` a tall bald head with large dark eyes and a high collar; `senate` a
    patrol pilot's smooth helmet with a star; `gateway` a controller under the Senate's round
    cap. (The Regent has a painter of his own, `portrait_regent`.) The screen has the colour of the voice (rules/voices.yaml, rules/gateway.yaml)."""
    w, h = 128, 96
    c = Canvas(w, h, (0.02, 0.07, 0.05))
    c.shade(lambda x, y, p: [p[0], p[1] + 0.05 * (1 - y / h), p[2] + 0.02])
    suits = {"guard": (0.16, 0.20, 0.30), "control": (0.16, 0.20, 0.30), "raider": (0.12, 0.10, 0.10),
             "dominion": (0.22, 0.10, 0.26),
             "senate": (0.62, 0.66, 0.74), "gateway": (0.14, 0.20, 0.38)}
    suit = suits.get(kind, (0.30, 0.22, 0.16))
    skin = (0.80, 0.62, 0.48)
    # Shoulders and collar.
    c.disc(64, 118, 52, suit)
    c.rect(56, 62, 72, 76, skin)
    c.rect(50, 72, 78, 78, (0.85, 0.70, 0.34) if kind == "guard" else (0.55, 0.55, 0.55))
    # The head.
    c.disc(64, 44, 20, skin)
    if kind == "guard":
        c.disc(64, 40, 25, (0.78, 0.80, 0.84))            # the dome
        c.rect(61, 10, 67, 30, (0.80, 0.16, 0.12))         # the fin
        c.disc(64, 13, 3, (0.80, 0.16, 0.12))
        c.rect(44, 38, 84, 52, (0.05, 0.08, 0.14))         # the visor
        c.rect(48, 40, 66, 42, (0.55, 0.75, 0.85), a=0.6)  # its glint
        c.disc(40, 46, 5, (0.62, 0.64, 0.70))              # ear studs
        c.disc(88, 46, 5, (0.62, 0.64, 0.70))
    elif kind == "raider":
        for y in range(80, 96, 5):
            c.rect(46, y, 82, y + 2, (0.85, 0.82, 0.74))   # the striped shirt
        c.rect(24, 74, 46, 96, (0.34, 0.16, 0.10))         # the coat, open
        c.rect(82, 74, 104, 96, (0.34, 0.16, 0.10))
        for y in (80, 88):
            c.disc(42, y, 2, (0.95, 0.80, 0.40))           # its buttons
            c.disc(86, y, 2, (0.95, 0.80, 0.40))
        c.disc(64, 56, 15, (0.50, 0.38, 0.28))             # stubble
        c.disc(64, 48, 15, skin)
        c.disc(64, 32, 21, (0.66, 0.14, 0.12))             # the bandana
        c.rect(42, 34, 86, 39, (0.52, 0.10, 0.09))
        for x, y in ((54, 20), (66, 16), (76, 24), (60, 28), (72, 31)):
            c.disc(x, y, 2, (0.95, 0.92, 0.85))            # its dots
        c.rect(86, 33, 98, 37, (0.52, 0.10, 0.09))         # the knot and its two ends
        c.rect(90, 37, 95, 47, (0.66, 0.14, 0.12))
        c.rect(97, 36, 101, 43, (0.66, 0.14, 0.12))
        for k in range(0, 40):                             # the strap, slanting
            c.rect(45 + k, 39 + k // 8, 47 + k, 42 + k // 8, (0.04, 0.03, 0.03))
        c.disc(56, 45, 7, (0.04, 0.03, 0.03))              # the patch
        c.disc(73, 46, 3, (0.95, 0.95, 0.90))              # the other eye, half shut
        c.disc(73, 47, 2, (0.05, 0.05, 0.05))
        c.rect(68, 41, 79, 43, (0.25, 0.14, 0.08))
        c.rect(55, 56, 73, 58, (0.30, 0.12, 0.10))         # a grin, crooked
        c.rect(71, 54, 76, 56, (0.30, 0.12, 0.10))
        c.rect(66, 56, 69, 58, (1.0, 0.85, 0.35))          # and a gold tooth in it
        c.disc(46, 58, 4, (1.0, 0.82, 0.30))               # the ring
        c.disc(46, 58, 2, (0.05, 0.05, 0.05))
    elif kind == "senate":
        c.disc(64, 41, 25, (0.93, 0.95, 0.98))             # the smooth white helmet
        c.rect(61, 16, 67, 32, (0.25, 0.38, 0.75))         # its stripe
        c.disc(64, 47, 15, skin)
        c.rect(44, 36, 84, 44, (0.10, 0.16, 0.34))         # the visor, pushed up
        c.rect(48, 38, 64, 40, (0.75, 0.88, 1.0), a=0.7)
        c.disc(57, 49, 2, (0.08, 0.08, 0.10))              # eyes
        c.disc(71, 49, 2, (0.08, 0.08, 0.10))
        c.rect(58, 57, 70, 59, (0.5, 0.25, 0.2))           # mouth
        c.rect(42, 70, 86, 78, (0.20, 0.30, 0.62))         # the stiff collar
        c.disc(64, 24, 4, (0.95, 0.80, 0.35))              # the Senate's star
    elif kind == "dominion":
        pale = (0.62, 0.72, 0.60)
        c.disc(64, 30, 24, pale)                           # the tall skull
        c.disc(64, 50, 15, pale)
        for x in (54, 74):
            c.disc(x, 42, 7, (0.02, 0.03, 0.04))           # large dark eyes
            c.disc(x + 2, 39, 2, (0.75, 0.95, 0.80))
        c.rect(60, 58, 68, 59, (0.20, 0.25, 0.20))         # a thin mouth
        c.rect(36, 62, 46, 90, (0.40, 0.18, 0.46))         # the high collar
        c.rect(82, 62, 92, 90, (0.40, 0.18, 0.46))
    elif kind == "captain":
        c.disc(64, 52, 19, (0.45, 0.40, 0.36))             # beard
        c.disc(64, 44, 17, skin)
        c.disc(56, 42, 2, (0.1, 0.1, 0.1))                 # eyes
        c.disc(72, 42, 2, (0.1, 0.1, 0.1))
        c.rect(54, 50, 74, 53, (0.45, 0.40, 0.36))         # moustache
        c.rect(59, 55, 69, 57, (0.5, 0.25, 0.2))           # mouth
        c.rect(42, 18, 86, 31, (0.18, 0.22, 0.34))         # the soft cap
        c.rect(46, 30, 82, 34, (0.06, 0.06, 0.08))         # its peak
        c.disc(64, 25, 4, (0.85, 0.70, 0.34))              # and badge
    else:
        c.disc(64, 34, 20, (0.25, 0.15, 0.08))             # hair
        c.disc(64, 46, 18, skin)
        c.disc(56, 44, 2, (0.1, 0.1, 0.1))                 # eyes
        c.disc(72, 44, 2, (0.1, 0.1, 0.1))
        c.rect(58, 54, 70, 56, (0.5, 0.25, 0.2))           # mouth
        c.rect(43, 26, 85, 29, (0.2, 0.2, 0.2))            # headset band
        c.disc(44, 44, 6, (0.2, 0.2, 0.2))
        c.disc(84, 44, 6, (0.2, 0.2, 0.2))
        c.rect(44, 50, 47, 58, (0.2, 0.2, 0.2))            # microphone boom
        c.rect(44, 57, 58, 60, (0.2, 0.2, 0.2))
    if kind == "gateway":
        c.disc(64, 22, 20, (0.18, 0.27, 0.55))             # the Senate's round cap
        c.rect(43, 22, 85, 29, (0.93, 0.95, 0.98))
        c.disc(64, 25, 3, (0.95, 0.80, 0.35))
    if kind == "control":
        c.rect(42, 14, 86, 27, (0.72, 0.75, 0.80))         # the Guard's peaked cap
        c.rect(44, 27, 84, 31, (0.08, 0.10, 0.16))
        c.disc(64, 21, 4, (0.85, 0.70, 0.34))
    # The screen's own colour and its scanlines: green, or that of the speaker's messages.
    tint = {"raider": (1.0, 0.72, 0.16), "dominion": (0.8, 0.52, 1.0), "captain": (0.2, 0.9, 0.82),
            "senate": (0.42, 0.7, 1.0), "gateway": (0.42, 0.7, 1.0)}.get(kind)
    def phosphor(x, y, p):
        dark = 0.55 if y % 3 == 0 else 1.0
        if tint is None:
            return [v * dark for v in (p[0] * 0.45, 0.15 + p[1] * 0.85 + p[0] * 0.25, p[2] * 0.5)]
        light = 0.13 + 1.05 * (0.35 * p[0] + 0.50 * p[1] + 0.15 * p[2])
        # The brightest parts burn out towards white.
        return [min(1.0, (t * light + max(0.0, light - 0.7) * 0.8 * (1 - t)) * dark) for t in tint]
    c.shade(phosphor)
    return c


def portrait_regent():
    """Regent Vexor on the comms panel, in the size and manner of `portrait`: a tall hat, a high
    collar, two shoulder plates, and between them nobody. A gold monocle hangs where the one eye
    would be. The other speakers' sets show one colour each; his shows two, because he asked."""
    w, h = 128, 96
    c = Canvas(w, h)
    # A lit curtain behind him, so that there is something for the silhouette to be dark against.
    def curtain(x, y, p):
        d = math.hypot((x - 64) / 70, (y - 44) / 58)
        fold = 0.82 + 0.18 * math.cos(x * 0.42)
        return [v * fold for v in mix((0.47, 0.20, 0.72), (0.11, 0.035, 0.20), min(1.0, d))]

    c.shade(curtain)
    night, cloth, satin = (0.02, 0.012, 0.035), (0.055, 0.03, 0.09), (0.34, 0.10, 0.50)
    gold, pale, deep = (0.98, 0.74, 0.22), (1.0, 0.93, 0.62), (0.52, 0.34, 0.08)
    # Cape and coat.
    c.polygon([(6, 96), (14, 82), (36, 73), (92, 73), (114, 82), (122, 96)], cloth)
    c.polygon([(50, 96), (57, 76), (71, 76), (78, 96)], satin)                       # the cravat
    for y in (84, 91):
        c.disc(64, y, 1.8, gold)
    # The shoulder plates, with their fringes.
    for s in (-1, 1):
        cx = 64 + s * 42
        c.polygon([(cx - 16, 84), (cx - 11, 77), (cx, 74), (cx + 11, 77), (cx + 16, 84)], gold)
        c.polygon([(cx - 11, 82), (cx - 7, 78.5), (cx, 77), (cx + 7, 78.5), (cx + 11, 82)], deep)
        for k in range(-7, 8):
            c.rect(cx + k * 2.1 - 0.6, 85, cx + k * 2.1 + 0.6, 91, gold)
    # The collar: two tall points, lined with satin, and dark between them.
    for s in (-1, 1):
        c.polygon([(64, 80), (64 + s * 34, 76), (64 + s * 40, 31), (64 + s * 33, 36), (64 + s * 24, 54), (64 + s * 12, 72)], gold)
        c.polygon([(64, 80), (64 + s * 32.5, 75), (64 + s * 38, 34.5), (64 + s * 33, 38.5), (64 + s * 25, 55), (64 + s * 13, 72)], satin)
        c.polygon([(64 + s * 24, 76), (64 + s * 32.5, 75), (64 + s * 38, 34.5), (64 + s * 34, 46)], cloth)
    # Where a head would be: an outline, and nothing in it.
    c.polygon([(64 + 17.5 * math.cos(k * math.pi / 16), 47 + 23.5 * math.sin(k * math.pi / 16)) for k in range(32)], night)
    c.rect(56, 62, 72, 76, night)
    for k in range(-50, 51):                                                          # a rim of light on one side
        a = math.radians(k)
        c.disc(64 + 17.3 * math.cos(a), 47 + 23.3 * math.sin(a), 0.7, (0.62, 0.34, 0.90), 0.55)
    # The hat: black, taller than it need be, with a gold band and a badge like an eclipse.
    c.polygon([(44, 31), (41, 3), (87, 3), (84, 31)], cloth)
    c.polygon([(46, 29), (43.5, 5), (49, 5), (51, 29)], (0.17, 0.10, 0.27))            # its shine
    c.rect(41, 2, 87, 4, gold)
    c.polygon([(43, 24), (85, 24), (84.5, 31), (43.5, 31)], gold)
    c.rect(43, 29, 85, 31, deep)
    c.polygon([(36, 33), (42, 30), (86, 30), (92, 33), (86, 36), (42, 36)], (0.035, 0.02, 0.06))
    c.rect(38, 32.4, 90, 33.4, gold, 0.9)
    c.disc(64, 15, 7, gold)
    c.disc(64, 15, 5.4, (0.66, 1.0, 0.46))
    c.disc(65.4, 14.2, 4.6, night)
    # The monocle, in the air, a little larger than it need be as well.
    mx, my = 56, 47
    c.glow(mx, my, 22, gold, 0.34)
    c.disc(mx, my, 10.6, deep)
    c.disc(mx, my, 10.0, gold)
    c.disc(mx - 0.7, my - 0.7, 9.0, pale, 0.55)
    c.disc(mx, my, 7.9, deep)
    c.disc(mx, my, 7.3, (0.80, 0.70, 0.98))
    c.disc(mx + 1.6, my + 1.8, 6.0, (0.42, 0.24, 0.66), 0.75)
    c.polygon([(mx - 5.6, my + 1.5), (mx + 1.5, my - 5.6), (mx + 4.2, my - 4.4), (mx - 4.4, my + 4.2)], (1, 1, 1), 0.9)
    c.polygon([(mx - 2.4, my + 5.4), (mx + 5.4, my - 2.4), (mx + 5.9, my - 1.0), (mx - 1.0, my + 5.9)], (1, 1, 1), 0.55)
    # Its chain, down to a button of the coat.
    for k in range(20):
        t = k / 19
        x, y = mx - 9.5 - 11 * math.sin(t * math.pi * 0.62), my + 4 + 43 * t
        c.disc(x + 11 * t * t, y, 1.25 if k % 2 else 0.9, gold if k % 2 else pale)
    # And the glint.
    gx, gy = mx - 6.8, my - 7.4
    c.glow(gx, gy, 9, (1, 1, 0.9), 0.75)
    for a in range(0, 180, 90):
        d = (math.cos(math.radians(a)), math.sin(math.radians(a)))
        c.polygon([(gx + d[0] * 9, gy + d[1] * 9), (gx - d[1] * 1.1, gy + d[0] * 1.1), (gx - d[0] * 9, gy - d[1] * 9),
                   (gx + d[1] * 1.1, gy - d[0] * 1.1)], (1, 1, 1))

    def phosphor(x, y, p):
        # Purple, except that whatever is golden stays so.
        light = 0.35 * p[0] + 0.50 * p[1] + 0.15 * p[2]
        warm = max(0.0, min(1.0, (p[0] - p[2]) * 3.0))
        violet = [t * (0.05 + 1.25 * light) + max(0.0, light - 0.55) * 1.2 * (1 - t) for t in (0.72, 0.36, 1.0)]
        q = mix(mix(violet, p, 0.45), p, warm)
        dark = 0.62 if y % 3 == 0 else 1.0
        return [min(1.0, v * dark) for v in q]

    c.shade(phosphor)
    return c


def build_all():
    """Paints and writes every texture and its damage variants. Returns the list of
    written file names."""
    os.makedirs(OUT, exist_ok=True)
    written = []
    for i, (name, painter) in enumerate(TEXTURES):
        base = painter()
        variants = [("", base), ("_scorched", damaged(base, 1, 1000 + i * 10)),
                    ("_burnt", damaged(base, 2, 2000 + i * 10))]
        if name in MODULE_TEXTURES:
            variants.append(("_wrecked", damaged(base, 3, 3000 + i * 10)))
        for suffix, img in variants:
            img.save(os.path.join(OUT, f"{name}{suffix}.png"))
            written.append((f"{name}{suffix}.png", img.w, img.h))
    # The default skin's panel frame (no damage variants).
    panel = deco_panel()
    panel.save(os.path.join(OUT, "deco_panel.png"))
    written.append(("deco_panel.png", panel.w, panel.h))
    # Comms-panel faces.
    for kind in ("guard", "colony", "control", "captain", "raider", "dominion", "senate", "gateway"):
        face = portrait(kind)
        face.save(os.path.join(OUT, f"portrait_{kind}.png"))
        written.append((f"portrait_{kind}.png", face.w, face.h))
    face = portrait_regent()
    face.save(os.path.join(OUT, "portrait_regent.png"))
    written.append(("portrait_regent.png", face.w, face.h))
    return written


if __name__ == "__main__":
    for name, w, h in build_all():
        print(f"{name:28s} {w}x{h}")
