"""The default campaign's strategy screens: rocketship-serial art (Stage 6.9.13).

Each screen of `resources/default/rules/screens.yaml` is laid out in a 640 x 360 design
space over a background painted here at twice that size (1280 x 720), so it stays crisp in
a window: a navy hull with a sunburst, polished fins and speed lines, and dark instrument
glasses in stepped gold frames, as the 1930s film serials built their rockets.

The rectangles of the glasses below are in design units and match the widgets in
screens.yaml: move one, move the other.

The painter works in *spans* (runs of pixels on one row) rather than pixel by pixel, which
keeps pure Python fast enough for full-screen images: a shape is a function from a height y
to the runs it covers there. Each pixel row samples it four times, so that edges are
smooth; pixels covered by all four are filled in one slice.

Every shape is also written into an SVG (vector.py), the picture's source for a drawing program.
"""
import functools
import math
import os
import random
from concurrent.futures import ProcessPoolExecutor

import vector
from common import PACK, png_bytes

OUT = os.path.join(PACK, "textures")

NAVY, NIGHT, STEEL = (24, 28, 56), (10, 11, 26), (96, 104, 132)
GOLD, BRONZE, CREAM = (222, 180, 88), (128, 96, 40), (240, 230, 200)
RED, MAROON, TEAL = (190, 42, 32), (92, 18, 18), (70, 190, 190)
GLASS = (8, 14, 24)
SAMPLES = 4


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def ramp(*stops):
    """A colour by position: `ramp((0, a), (0.5, b), (1, c))(t)`."""
    def at(t):
        for (t0, a), (t1, b) in zip(stops, stops[1:]):
            if t <= t1:
                return mix(a, b, max(0.0, (t - t0) / (t1 - t0)))
        return stops[-1][1]
    at.stops = stops  # (for the vector twin's gradient)
    return at


CHROME = ramp((0, (70, 76, 100)), (0.3, (226, 230, 240)), (0.45, (150, 158, 180)), (0.55, (84, 90, 116)), (1, (40, 44, 66)))
BRASS = ramp((0, (120, 88, 34)), (0.25, (250, 224, 150)), (0.5, GOLD), (1, (92, 66, 26)))
ENAMEL = ramp((0, (120, 22, 18)), (0.25, (236, 92, 70)), (0.45, RED), (1, (74, 12, 12)))


class Plate:
    """An RGB image painted with spans. Coordinates are design units; a pixel is 1 / k of one."""

    # The colour saved as see-through (none: the image has no transparency).
    clear = None

    def __init__(self, w, h, k=2):
        self.k, self.w, self.h = k, w * k, h * k
        self.rows = [bytearray(3 * self.w) for _ in range(self.h)]
        self.drawing = vector.Drawing(w, h, k)

    def _blend(self, row, x, colour, a):
        o = 3 * x
        for i in range(3):
            row[o + i] = int(row[o + i] + (colour[i] - row[o + i]) * a + 0.5)

    def shape(self, y0, y1, spans, colour, a=1.0, tag=None):
        """Fills the shape whose runs at height y are `spans(y)`, between y0 and y1. `colour`
        is a colour, or a ramp down the shape. `tag`: the shape in SVG (none: its outline is
        traced)."""
        tags = [tag] if tag else [f'polygon points="{vector.points(o)}"' for o in vector.outline(y0, y1, spans)]
        # (The see-through colour is no shape: there the drawing is simply empty.)
        for t in tags if colour != self.clear else ():
            self.drawing.add(t, colour, a, y0, y1)
        k = self.k
        for y in range(max(0, int(y0 * k)), min(self.h, math.ceil(y1 * k))):
            c = colour if isinstance(colour, tuple) else colour(min(1.0, max(0.0, ((y + 0.5) / k - y0) / (y1 - y0))))
            runs = []
            for s in range(SAMPLES):
                sy = (y + (s + 0.5) / SAMPLES) / k
                runs += [(max(0.0, l * k), min(float(self.w), r * k)) for l, r in (spans(sy) if y0 <= sy <= y1 else ()) if r > l]
            row, edge = self.rows[y], {}
            # What every sample covers, when each has the single run most shapes have.
            full = (0, 0)
            if len(runs) == SAMPLES:
                lo, hi = math.ceil(max(r[0] for r in runs)), int(min(r[1] for r in runs))
                if hi > lo:
                    full = (lo, hi)
                    if a >= 1:
                        row[3 * lo:3 * hi] = bytes(int(v + 0.5) for v in c) * (hi - lo)
                    else:
                        seg = row[3 * lo:3 * hi]
                        for i in range(3):
                            # One table per channel: blending is the same for equal values.
                            t = bytes(int(v + (c[i] - v) * a + 0.5) for v in range(256))
                            seg[i::3] = seg[i::3].translate(t)
                        row[3 * lo:3 * hi] = seg
            for l, r in runs:
                for x in range(int(l), min(self.w, math.ceil(r))):
                    if full[0] <= x < full[1]:
                        continue
                    edge[x] = edge.get(x, 0) + (min(r, x + 1) - max(l, x)) / SAMPLES
            for x, cover in edge.items():
                self._blend(row, x, c, min(1.0, cover) * a)

    def rect(self, x, y, w, h, colour, a=1.0, r=0.0):
        """A rectangle, its corners rounded by r."""
        def spans(sy):
            d = max(y + r - sy, sy - (y + h - r), 0.0)
            i = r - math.sqrt(max(0.0, r * r - d * d)) if d > 0 else 0.0
            return ((x + i, x + w - i),)
        n = vector.num
        tag = f'rect x="{n(x)}" y="{n(y)}" width="{n(w)}" height="{n(h)}"' + (f' rx="{n(min(r, w / 2, h / 2))}"' if r else "")
        self.shape(y, y + h, spans, colour, a, tag)

    def step(self, x, y, w, h, s, colour, a=1.0):
        """A rectangle with stepped (ziggurat) corners, the deco panel's outline."""
        def spans(sy):
            d = min(sy - y, y + h - sy)
            i = s if d < s / 2 else s / 2 if d < s else 0.0
            return ((x + i, x + w - i),)
        # The top left corner's steps, then the other three corners as its mirror images.
        t = [(s, 0), (s, s / 2), (s / 2, s / 2), (s / 2, s), (0, s)] if s else [(0, 0)]
        pts = [(x + a, y + b) for a, b in t[::-1]] + [(x + w - a, y + b) for a, b in t]
        pts += [(x + w - a, y + h - b) for a, b in t[::-1]] + [(x + a, y + h - b) for a, b in t]
        self.shape(y, y + h, spans, colour, a, f'polygon points="{vector.points(pts)}"')

    def disc(self, cx, cy, r, colour, a=1.0, inner=0.0):
        """A disc, or a ring with a hole of radius `inner`."""
        def spans(sy):
            d = abs(sy - cy)
            o = math.sqrt(max(0.0, r * r - d * d))
            if d >= inner:
                return ((cx - o, cx + o),)
            i = math.sqrt(inner * inner - d * d)
            return ((cx - o, cx - i), (cx + i, cx + o))
        n = vector.num
        if inner:
            # Two circles, each of two half turns; "evenodd" leaves the inner one open.
            d = " ".join(f"M{n(cx - q)},{n(cy)}a{n(q)},{n(q)} 0 1 0 {n(2 * q)},0a{n(q)},{n(q)} 0 1 0 {n(-2 * q)},0z" for q in (r, inner))
            tag = f'path fill-rule="evenodd" d="{d}"'
        else:
            tag = f'circle cx="{n(cx)}" cy="{n(cy)}" r="{n(r)}"'
        self.shape(cy - r, cy + r, spans, colour, a, tag)

    def poly(self, pts, colour, a=1.0):
        edges = list(zip(pts, pts[1:] + pts[:1]))

        def spans(sy):
            xs = sorted(x1 + (sy - y1) * (x2 - x1) / (y2 - y1) for (x1, y1), (x2, y2) in edges if (y1 > sy) != (y2 > sy))
            return tuple(zip(xs[::2], xs[1::2]))
        self.shape(min(p[1] for p in pts), max(p[1] for p in pts), spans, colour, a,
                   f'polygon points="{vector.points(pts)}"')

    def save(self, name):
        vector.save(name, self.drawing)
        with open(os.path.join(OUT, name), "wb") as fh:
            fh.write(png_bytes(self.w, self.h, [bytes(r) for r in self.rows], self.clear))
        return name, self.w, self.h


def layer(part):
    """Makes what the function `part` paints on its first argument a named layer of the drawing."""
    @functools.wraps(part)
    def painted(p, *args, **kw):
        p.drawing.open(part.__name__.replace("_", "-"))
        try:
            return part(p, *args, **kw)
        finally:
            p.drawing.close()
    return painted


# --- The parts ---------------------------------------------------------------------------

def hull(focus=(320, 400)):
    """The bare hull: night-blue plating, a sunburst rising from `focus`, seams and rivets."""
    p = Plate(640, 360)
    plating(p, *focus)
    return p


@layer
def plating(p, fx, fy):
    p.rect(0, 0, 640, 360, ramp((0, (38, 44, 84)), (0.5, NAVY), (1, (14, 16, 36))))
    for i in range(36):
        a0, a1 = math.tau * i / 36, math.tau * (i + 0.5) / 36
        far = 900
        p.poly([(fx, fy), (fx + far * math.cos(a0), fy + far * math.sin(a0)),
                (fx + far * math.cos(a1), fy + far * math.sin(a1))], (92, 104, 170), 0.10)


@layer
def rivets(p, x0, x1, y, step=20):
    x = x0
    while x <= x1:
        p.disc(x, y + 0.4, 1.3, NIGHT, 0.7)
        p.disc(x, y, 1.0, (150, 158, 190))
        x += step


@layer
def fascia(p, title, readouts=True):
    """The strip along the top — a title plate with speed lines, the readouts' glasses, the
    exit knob — and the rail the nine screen buttons sit on along the foot."""
    p.rect(0, 0, 640, 25, ramp((0, (60, 66, 104)), (0.5, (34, 38, 70)), (1, (18, 20, 42))))
    p.rect(0, 24, 640, 1.5, BRASS)
    for i, w in enumerate((150, 134, 118)):
        p.rect(0, 5 + 5 * i, 18 - 5 * i, 2, BRASS)
        p.rect(164 + 4 * i, 5 + 5 * i, 26 - 7 * i, 2, BRASS)
    p.step(20, 3, 142, 18, 4, BRASS)
    p.step(21, 4, 140, 16, 4, ENAMEL if title else NAVY)
    if readouts:
        for x, w in ((206, 100), (314, 116), (440, 160)):
            glass(p, x, 5, w, 14, 2)
    else:
        speed_lines(p, 206, 7, 394, 3, 4)
    knob(p, 622, 12, 8)
    p.rect(0, 334, 640, 26, ramp((0, (52, 58, 94)), (0.4, (28, 32, 60)), (1, (12, 14, 30))))
    p.rect(0, 333, 640, 1.5, BRASS)


@layer
def glass(p, x, y, w, h, s=6, grid=False):
    """An instrument glass: a stepped gold frame round a dark, faintly lit face."""
    p.step(x - 3, y - 2, w + 6, h + 5, s, NIGHT, 0.55)
    p.step(x - 2.5, y - 2.5, w + 5, h + 5, s, BRASS)
    p.step(x - 1, y - 1, w + 2, h + 2, s, NIGHT)
    p.step(x, y, w, h, s, ramp((0, (16, 26, 42)), (0.35, GLASS), (1, (6, 10, 18))))
    if grid:
        for i in range(1, int(w // 20) + 1):
            if 20 * i < w - 2:
                p.rect(x + 20 * i, y + 2, 0.5, h - 4, (40, 90, 100), 0.35)
        for i in range(1, int(h // 20) + 1):
            if 20 * i < h - 2:
                p.rect(x + 2, y + 20 * i, w - 4, 0.5, (40, 90, 100), 0.35)


@layer
def knob(p, x, y, r):
    """A red enamel push-button in a chrome collar."""
    p.disc(x + 0.6, y + 1, r + 1, NIGHT, 0.6)
    p.disc(x, y, r, CHROME)
    p.disc(x, y, r * 0.74, ENAMEL)
    p.disc(x - r * 0.2, y - r * 0.3, r * 0.22, CREAM, 0.6)


@layer
def porthole(p, cx, cy, r):
    """The great round window: chrome collar, gold ring, eight bolts, black glass."""
    p.disc(cx + 2, cy + 4, r + 17, NIGHT, 0.5)
    p.disc(cx, cy, r + 15, CHROME)
    p.disc(cx, cy, r + 11, ramp((0, (44, 50, 86)), (1, (20, 22, 46))))
    p.disc(cx, cy, r + 4, BRASS)
    p.disc(cx, cy, r + 1.5, NIGHT)
    p.disc(cx, cy, r, (3, 5, 10))
    for i in range(8):
        a = math.tau * (i + 0.5) / 8
        x, y = cx + (r + 7.5) * math.cos(a), cy + (r + 7.5) * math.sin(a)
        p.disc(x, y, 3.2, CHROME)
        p.rect(x - 2, y - 0.4, 4, 0.8, NIGHT, 0.8)


@layer
def fin(p, x, y, w, h, flip=False):
    """A swept tail fin, red enamel edged with gold, its root at the bottom."""
    d = -1 if flip else 1
    pts = [(0, h), (0, h * 0.42), (w, 0), (w * 0.86, h * 0.5), (w * 0.62, h)]
    out = [(x + d * a, y + b) for a, b in pts]
    p.poly([(a + 1.5, b + 2.5) for a, b in out], NIGHT, 0.5)
    p.poly(out, BRASS)
    cx, cy = sum(a for a, _ in out) / 5, sum(b for _, b in out) / 5
    p.poly([(cx + (a - cx) * 0.9, cy + (b - cy) * 0.93) for a, b in out], ENAMEL)


@layer
def rocket(p, x, y, s, flame=True):
    """A rocketship standing on its tail: its nose at (x, y), s tall."""
    def body(sy):
        t = (sy - y) / s
        w = 0.115 * s * math.sin(math.pi * min(1.0, 0.04 + t * 0.8)) ** 0.75
        return ((x - w, x + w),)
    if flame:
        for w, h, c in ((0.10, 0.42, (220, 70, 30)), (0.065, 0.30, (250, 170, 60)), (0.03, 0.18, (255, 250, 220))):
            p.poly([(x - w * s, y + s * 0.97), (x + w * s, y + s * 0.97), (x, y + s * (0.97 + h))], c, 0.9)
    for d in (-1, 1):
        fx = [(0.05, 0.62), (0.27, 0.98), (0.25, 1.10), (0.06, 0.93)]
        p.poly([(x + d * a * s, y + b * s) for a, b in fx], ENAMEL)
    p.shape(y, y + s * 0.95, body, CHROME)
    # The bright side of the hull, the nose cone, bands and three ports.
    p.shape(y + 0.05 * s, y + s * 0.93, lambda sy: tuple((l + (r - l) * 0.18, l + (r - l) * 0.38) for l, r in body(sy)), CREAM, 0.45)
    p.shape(y, y + s * 0.2, body, ENAMEL)
    for t in (0.2, 0.78):
        p.shape(y + t * s, y + (t + 0.02) * s, body, BRASS)
    for t in (0.32, 0.44, 0.56):
        p.disc(x, y + t * s, 0.036 * s, BRASS)
        p.disc(x, y + t * s, 0.024 * s, (40, 90, 120))
    p.poly([(x - 0.012 * s, y + 0.02 * s), (x + 0.012 * s, y + 0.02 * s), (x, y - 0.09 * s)], BRASS)
    p.rect(x - 0.012 * s, y + 0.62 * s, 0.024 * s, 0.42 * s, ENAMEL)


@layer
def speed_lines(p, x, y, w, n=3, step=5, flip=False):
    for i in range(n):
        l = w * (1 - 0.22 * i)
        p.rect(x - l if flip else x, y + i * step, l, 2, CHROME, r=1)


# --- The screens -------------------------------------------------------------------------

# The dark glasses of each screen: (x, y, w, h, with a grid). See screens.yaml.
GLASSES = {
    "bases": [(14, 34, 298, 226, True), (330, 52, 296, 180, False), (330, 246, 296, 78, False)],
    "hangar": [(66, 72, 196, 140, True), (14, 252, 300, 72, False), (330, 52, 296, 180, False), (330, 246, 296, 78, False)],
    "ledger": [(14, 52, 612, 186, False), (14, 252, 400, 72, False), (430, 252, 196, 72, False)],
    "laboratory": [(14, 34, 298, 206, True), (330, 34, 296, 148, False), (330, 188, 238, 54, False), (14, 254, 612, 70, False)],
    "archive": [(14, 34, 298, 180, True), (330, 56, 296, 158, False), (14, 228, 612, 96, False)],
    "reports": [(14, 52, 612, 272, True)],
    "roster": [(14, 52, 330, 272, False), (360, 52, 266, 112, False), (360, 178, 266, 88, False)],
}


# The bridge's porthole: its middle and the radius of its glass. The map in screens.yaml has the
# same circle; the four corner plates round it are laid out from it.
PORT = (174, 200, 115)


def plate(p, pts):
    """A corner plate in the fins' style: red enamel edged with gold, over its shadow."""
    p.poly([(x + 1.5, y + 2.5) for x, y in pts], NIGHT, 0.5)
    p.poly(pts, BRASS)
    cx, cy = sum(x for x, _ in pts) / len(pts), sum(y for _, y in pts) / len(pts)
    p.poly([(x + (2 if x < cx else -2), y + (2 if y < cy else -2)) for x, y in pts], ENAMEL)


@layer
def corner_fin(p, flip=False):
    """A lower fin, wide enough at its foot for a round control in its middle."""
    m = (lambda x: 2 * PORT[0] - x) if flip else (lambda x: x)
    plate(p, [(m(x), y) for x, y in ((6, 330), (6, 262), (62, 214), (66, 270), (66, 330))])


@layer
def corner_panel(p, flip=False):
    """An upper corner's plate, swept down round the porthole like a fin hung upside down."""
    m = (lambda x: 2 * PORT[0] - x) if flip else (lambda x: x)
    plate(p, [(m(x), y) for x, y in ((6, 29), (166, 29), (158, 84), (62, 150), (46, 186), (6, 148))])


@layer
def object_glass(p):
    """The dark glass for the lines about the chosen object: its lower right edge follows the
    porthole's collar."""
    def face(d):
        cx, cy, r = PORT
        r += 17 + d
        arc = [(cx - r * math.sin(a), cy - r * math.cos(a)) for a in (math.radians(8 + 5 * i) for i in range(12))]
        arc = [(x, y) for x, y in arc if x > 11 + d and y > 34 + d]
        return [(11 + d, 34 + d), (arc[0][0], 34 + d), *arc, (11 + d, arc[-1][1])]
    p.poly(face(0), BRASS)
    p.poly(face(1.5), NIGHT)
    p.poly(face(2.5), ramp((0, (16, 26, 42)), (0.35, GLASS), (1, (6, 10, 18))))


@layer
def small_port(p, cx, cy, r):
    """The minimap's round window."""
    p.disc(cx + 1, cy + 2, r + 5, NIGHT, 0.5)
    p.disc(cx, cy, r + 5, CHROME)
    p.disc(cx, cy, r + 2.5, BRASS)
    p.disc(cx, cy, r + 1, NIGHT)
    p.disc(cx, cy, r, (3, 5, 10))


def bridge():
    p = hull(PORT[:2])
    fascia(p, True)
    for flip in (False, True):
        corner_fin(p, flip)
        corner_panel(p, flip)
    porthole(p, *PORT)
    object_glass(p)
    small_port(p, 294, 74, 35)
    glass(p, 350, 50, 276, 110)
    glass(p, 350, 176, 276, 62)
    # The clock's quadrant.
    p.step(346, 252, 284, 74, 8, BRASS)
    p.step(348, 254, 280, 70, 8, ramp((0, (120, 26, 22)), (1, (60, 10, 12))))
    glass(p, 362, 262, 122, 16, 3)
    glass(p, 492, 262, 122, 16, 3)
    return p


def panel(name):
    p = hull({"laboratory": (163, 240), "archive": (163, 214)}.get(name, (320, 420)))
    fascia(p, True)
    if name == "hangar":
        # The launch cradle: fins either side of the craft's glass.
        fin(p, 18, 120, 44, 122)
        fin(p, 310, 120, 44, 122, flip=True)
    for x, y, w, h, grid in GLASSES[name]:
        glass(p, x, y, w, h, 8, grid)
    if name == "bases":
        speed_lines(p, 14, 314, 130)
        speed_lines(p, 312, 314, 130, flip=True)
    if name == "laboratory":
        for x in (321,):
            p.rect(x - 2, 60, 4, 154, CHROME, r=2)
            for y in range(70, 210, 14):
                p.disc(x, y, 4.6, BRASS)
                p.disc(x, y, 3, TEAL if (y // 14) % 2 else (24, 70, 74))
    rivets(p, 330 if name == "bases" else 14, 626, 329)
    return p


def briefing():
    p = hull((320, 200))
    fascia(p, True)
    fin(p, 4, 40, 34, 200)
    fin(p, 636, 40, 34, 200, flip=True)
    glass(p, 44, 52, 552, 180, 10, True)
    glass(p, 44, 250, 430, 74, 8)
    lever_plate(p, 488, 247)
    return p


@layer
def lever_plate(p, x, y):
    """The launch lever's place: a plate with hazard stripes, 138 x 80."""
    p.step(x, y, 138, 80, 8, BRASS)
    for i in range(-6, 11):
        p.shape(y + 4, y + 76, lambda sy, a=x + 2 + 14 * i: ((max(x + 4, a + y + 76 - sy), min(x + 134, a + y + 83 - sy)),), NIGHT)
    p.step(x + 12, y + 11, 114, 58, 8, ramp((0, (60, 66, 104)), (1, (18, 20, 42))))


def menu_page(name):
    """The menu's pages: the options with three slider tracks, the simulator's setup."""
    p = hull((320, 420))
    fascia(p, True, readouts=False)
    if name == "options":
        glass(p, 14, 38, 304, 284, 8, True)
        for k in range(3):
            y = 38 + 66 * k
            p.step(338, y, 284, 54, 8, BRASS)
            p.step(340, y + 2, 280, 50, 8, ramp((0, (52, 58, 98)), (1, (20, 22, 46))))
            glass(p, 372, y + 34, 212, 8, 2)
        p.step(338, 244, 284, 78, 8, BRASS)
        p.step(340, 246, 280, 74, 8, ramp((0, (120, 26, 22)), (1, (60, 10, 12))))
    else:
        glass(p, 14, 38, 344, 284, 8, True)
        glass(p, 378, 38, 244, 194, 8)
        lever_plate(p, 431, 245)
        speed_lines(p, 378, 278, 44)
        speed_lines(p, 622, 278, 44, flip=True)
    return p


def slider():
    """A slider's knob, on the colour of its track."""
    p = Plate(24, 24)
    p.rect(0, 0, 24, 24, (36, 40, 72))
    p.rect(0, 8, 24, 8, GLASS)
    p.rect(0, 7, 24, 1, GOLD)
    p.rect(0, 16, 24, 1, BRONZE)
    knob(p, 12, 12, 9)
    return p


def title():
    """The title card: a rocket climbing out of a sunburst over a city of towers."""
    p = Plate(640, 360)
    p.rect(0, 0, 640, 360, ramp((0, (12, 14, 40)), (0.55, (70, 30, 70)), (0.8, (190, 74, 46)), (1, (240, 170, 80))))
    for i in range(48):
        a0, a1 = math.pi + math.pi * i / 48, math.pi + math.pi * (i + 0.5) / 48
        p.poly([(320, 350), (320 + 900 * math.cos(a0), 350 + 900 * math.sin(a0)),
                (320 + 900 * math.cos(a1), 350 + 900 * math.sin(a1))], (255, 214, 130), 0.10)
    for i in range(70):
        x, y = (i * 197) % 640, (i * 89) % 150
        p.disc(x, y, 0.5 + (i % 3) * 0.3, CREAM, 0.8)
    # A ringed planet.
    p.disc(580, 52, 26, ramp((0, (230, 170, 120)), (1, (110, 40, 60))))
    p.poly([(535, 66), (625, 35), (627, 39), (537, 70)], GOLD, 0.8)
    towers(p, ((0.62, (74, 34, 62)), (1.0, (26, 16, 40))))
    for d in (40, 28, 16):
        p.disc(320, 352, d, (255, 220, 150), 0.25)
    rocket(p, 320, 96, 170)
    # The menu's two brass racks.
    for x in (20, 470):
        p.step(x, 176, 150, 148, 10, NIGHT, 0.55)
        p.step(x, 176, 150, 2, 0, BRASS)
        p.step(x, 322, 150, 2, 0, BRASS)
    return p


@layer
def towers(p, ranks, lit=True):
    """Two ranks of setback towers along the foot, the near one with lit windows."""
    for rank, (base, c) in enumerate(ranks):
        for i in range(17):
            w = 26 + (i * 7 + rank * 5) % 16
            x = i * 40 - 14 + rank * 18
            h = (60 + (i * 53 + rank * 31) % 90) * base
            for s, t in ((1.0, 0.6), (0.7, 0.82), (0.4, 1.0)):
                p.rect(x + w * (1 - s) / 2, 360 - h * t, w * s, h * t, c)
            p.rect(x + w / 2 - 0.5, 360 - h - 14, 1, 14, c)
            if rank and lit:
                for row in range(int(h * 0.55) // 7):
                    if (row * 5 + i) % 3:
                        p.rect(x + 5, 356 - 7 * row, w - 10, 1.6, (255, 206, 110), 0.7)


def load():
    """The load page: the flight log's glass, and a rocket waiting on its pad in a port."""
    p = hull((510, 180))
    fascia(p, True, readouts=False)
    glass(p, 14, 38, 390, 284, 8, True)
    p.disc(515, 170, 104, NIGHT, 0.5)
    p.disc(515, 168, 102, BRASS)
    p.disc(515, 168, 94, NIGHT)
    p.disc(515, 168, 91, ramp((0, (18, 22, 60)), (0.6, (86, 40, 74)), (1, (214, 110, 60))))
    for i in range(30):
        a, d = i * 2.4, 14 + (i * 31) % 70
        p.disc(515 + d * math.cos(a), 160 + d * math.sin(a) * 0.8, 0.6 + (i % 3) * 0.3, CREAM, 0.8)
    rocket(p, 515, 92, 140, flame=False)
    for i in range(12):
        a = math.tau * i / 12
        p.disc(515 + 98 * math.cos(a), 168 + 98 * math.sin(a), 2, NIGHT)
    speed_lines(p, 424, 300, 90)
    speed_lines(p, 606, 300, 90, flip=True)
    return p


def credits():
    """The credits: a picture palace's screen between its curtains."""
    p = Plate(640, 360)
    p.rect(0, 0, 640, 360, ramp((0, (40, 10, 16)), (1, (18, 6, 12))))
    # Curtains: folds, darker towards the screen.
    for i in range(16):
        for x in (i * 9, 631 - i * 9):
            p.rect(x, 0, 9, 330, ramp((0, (120 - 4 * i, 22, 26)), (1, (60 - 2 * i, 10, 16))))
            p.rect(x + 3, 0, 2.5, 330, (214, 70, 58), 0.35)
    # The screen in its stepped arch.
    for k, c in enumerate((NIGHT, BRASS, NIGHT)):
        p.step(144 + 3 * k, 22 + 3 * k, 352 - 6 * k, 292 - 6 * k, 14, c)
    p.step(153, 31, 334, 274, 12, ramp((0, (20, 26, 58)), (0.5, (12, 16, 36)), (1, (20, 26, 58))))
    for i in range(60):
        p.disc(160 + (i * 131) % 320, 38 + (i * 73) % 260, 0.5 + (i % 3) * 0.25, CREAM, 0.45)
    # The stage's edge with its footlights.
    p.rect(0, 326, 640, 34, ramp((0, (70, 40, 24)), (1, (26, 14, 12))))
    p.rect(0, 325, 640, 1.5, BRASS)
    for i in range(16):
        p.disc(20 + i * 40, 334, 5, (255, 206, 110), 0.25)
        p.disc(20 + i * 40, 334, 2.6, (255, 226, 160))
    return p


@layer
def plaque(p, x):
    """An ending's plaque: the heading's plate, the text's glass, the record's strip."""
    p.step(x, 24, 380, 44, 10, BRASS)
    p.step(x + 2, 26, 376, 40, 9, ENAMEL)
    glass(p, x, 84, 380, 164, 8)
    glass(p, x, 262, 380, 18, 3)


def victory():
    """The happy ending: the rocket home over a bright city at sunrise."""
    p = Plate(640, 360)
    p.rect(0, 0, 640, 360, ramp((0, (40, 60, 120)), (0.5, (120, 120, 150)), (0.8, (244, 180, 104)), (1, (255, 224, 150))))
    for i in range(48):
        a0, a1 = math.pi + math.pi * i / 48, math.pi + math.pi * (i + 0.5) / 48
        p.poly([(110, 350), (110 + 900 * math.cos(a0), 350 + 900 * math.sin(a0)),
                (110 + 900 * math.cos(a1), 350 + 900 * math.sin(a1))], (255, 240, 180), 0.16)
    towers(p, ((0.62, (150, 96, 104)), (0.8, (70, 40, 66))))
    for d in (60, 44, 28):
        p.disc(110, 330, d, (255, 236, 180), 0.25)
    rocket(p, 110, 60, 200)
    plaque(p, 236)
    return p


def defeat():
    """The unhappy one: the sun put out over a dark city."""
    p = Plate(640, 360)
    p.rect(0, 0, 640, 360, ramp((0, (10, 8, 18)), (0.6, (44, 12, 20)), (1, (96, 22, 18))))
    for i in range(60):
        p.disc((i * 197) % 640, (i * 89) % 220, 0.5 + (i % 3) * 0.3, CREAM, 0.6)
    for i in range(24):
        a0, a1 = math.tau * i / 24, math.tau * (i + 0.4) / 24
        p.poly([(110, 130), (110 + 150 * math.cos(a0), 130 + 150 * math.sin(a0)),
                (110 + 150 * math.cos(a1), 130 + 150 * math.sin(a1))], (220, 70, 40), 0.16)
    for r, k in ((84, 0.2), (76, 0.35), (70, 1.0)):
        p.disc(110, 130, r, (232, 96, 48), k)
    p.disc(112, 129, 67, (6, 5, 12))
    towers(p, ((0.62, (40, 14, 24)), (1.0, (12, 7, 16))), lit=False)
    plaque(p, 236)
    return p


def loading():
    """The reel's leader, shown while a battle is set up: a rocket in a target of rings
    between two strips of film perforations."""
    p = Plate(640, 360)
    p.rect(0, 0, 640, 360, ramp((0, (44, 18, 36)), (0.5, (120, 40, 38)), (1, (44, 18, 36))))
    for i in range(24):
        a0, a1 = 2 * math.pi * i / 24, 2 * math.pi * (i + 0.5) / 24
        p.poly([(320, 170), (320 + 700 * math.cos(a0), 170 + 700 * math.sin(a0)),
                (320 + 700 * math.cos(a1), 170 + 700 * math.sin(a1))], (255, 196, 110), 0.12)
    p.disc(320, 170, 132, GOLD)
    p.disc(320, 170, 128, ramp((0, (24, 30, 74)), (1, NIGHT)))
    for r in (112, 84):
        p.disc(320, 170, r, BRASS, 0.8, inner=r - 1.5)
    p.rect(192, 169.4, 256, 1.2, GOLD, 0.45)
    p.rect(319.4, 42, 1.2, 256, GOLD, 0.45)
    for i in range(26):
        a, d = i * 2.4, 20 + (i * 37) % 100
        p.disc(320 + d * math.cos(a), 170 + d * math.sin(a), 0.6 + (i % 3) * 0.3, CREAM, 0.8)
    rocket(p, 320, 78, 170)
    for x in (0, 604):
        p.rect(x, 0, 36, 360, NIGHT)
        p.rect(x + (34.5 if x == 0 else 0), 0, 1.5, 360, BRASS)
        for i in range(12):
            p.rect(x + 9, 8 + i * 30, 18, 14, (226, 208, 170), r=3)
    p.step(150, 312, 340, 34, 8, BRASS)
    p.step(151.5, 313.5, 337, 31, 7, NIGHT)
    return p


def starfield():
    """The sky behind the bridge's star map: navigation rings, a compass cross and faint far stars."""
    p = Plate(420, 420)
    p.rect(0, 0, 420, 420, (4, 6, 16))
    # Two veils of gas, so that the sky is not one flat colour.
    for x, y, r, c in ((140, 150, 130, (26, 20, 60)), (300, 270, 150, (14, 34, 60)), (250, 110, 70, (50, 18, 44))):
        for k in range(14):
            p.disc(x, y, r * (1 - k / 14), c, 0.07)
    rnd = random.Random(1936)
    for _ in range(520):
        v = rnd.random() ** 3
        p.disc(rnd.uniform(0, 420), rnd.uniform(0, 420), 0.35 + 0.5 * v, (190, 200, 230), 0.25 + 0.5 * v)
    line = (150, 120, 60)
    for k in range(1, 11):
        r = k * 28
        p.disc(210, 210, r + 0.3, line, 0.32, inner=r - 0.3)
    for k in range(8):
        a = math.tau * k / 8
        (c, s) = (math.cos(a), math.sin(a))
        p.poly([(210 + c * 28 - s * 0.3, 210 + s * 28 + c * 0.3), (210 + c * 300 - s * 0.3, 210 + s * 300 + c * 0.3),
                (210 + c * 300 + s * 0.3, 210 + s * 300 - c * 0.3), (210 + c * 28 + s * 0.3, 210 + s * 28 - c * 0.3)], line, 0.26)
    return p


def ball(k):
    """The map's steering ball: an enamel globe in a chrome ring. 0 is at rest; 1 to 16 roll
    it that way, clockwise from up."""
    p = Plate(44, 44)
    # Nearly black, so that the ring's smooth edge fades into shadow, not into a bright key.
    p.clear = KEY = (1, 2, 3)
    p.rect(0, 0, 44, 44, KEY)
    p.disc(22, 22, 20, CHROME)
    p.disc(22, 22, 17, BRASS)
    p.disc(22, 22, 15.5, NIGHT)
    p.disc(22, 22, 14.5, ENAMEL)
    a = math.tau * (k - 1) / 16
    (x, y) = (22, 22) if k == 0 else (22 + 8 * math.sin(a), 22 - 8 * math.cos(a))
    p.disc(x, y, 5, BRASS)
    for i in range(4):
        b = math.tau * i / 4 + (a if k else 0)
        p.poly([(x + 4.4 * math.cos(b), y + 4.4 * math.sin(b)), (x + 1.2 * math.cos(b + 0.8), y + 1.2 * math.sin(b + 0.8)),
                (x + 1.2 * math.cos(b - 0.8), y + 1.2 * math.sin(b - 0.8))], CREAM)
    p.disc(17, 14, 3, CREAM, 0.35)
    return p


def menu_key(look):
    """The button that opens the game's menu: the steering ball's twin, with a menu's three bars."""
    p = Plate(44, 44)
    p.clear = KEY = (1, 2, 3)
    p.rect(0, 0, 44, 44, KEY)
    p.disc(22, 22, 20, CHROME)
    p.disc(22, 22, 17, CHROME if look == "hover" else BRASS)
    p.disc(22, 22, 15.5, NIGHT)
    p.disc(22, 22, 14.5, ramp((0, (92, 18, 18)), (1, (168, 40, 32))) if look == "on" else ENAMEL)
    for y in (15.5, 20.75, 26):
        p.rect(14, y + 0.8, 16, 2.5, NIGHT, 0.5, r=1.2)
        p.rect(14, y, 16, 2.5, GOLD if look == "hover" else CREAM, r=1.2)
    if look != "on":
        p.disc(16, 12.5, 2.4, CREAM, 0.3)
    return p


def lamps(lit):
    """The row of lamps under the leader, `lit` of them on."""
    p = Plate(100, 12)
    p.rect(0, 0, 100, 12, NIGHT)
    for i in range(5):
        p.disc(10 + i * 20, 6, 4.5, BRASS)
        p.disc(10 + i * 20, 6, 3.2, (255, 206, 110) if i < lit else (70, 30, 34))
    return p


def atom(k, glow):
    """The laboratory's atom, 52 x 52: a globe of glass whose core lights up over pictures 0 to
    7 while three rings open out, and which then turns through pictures 8 to 23."""
    p = Plate(52, 52)
    p.rect(0, 0, 52, 52, (22, 25, 50))
    p.disc(26, 26, 25, BRASS)
    p.disc(26, 26, 22.5, NIGHT)
    lit = min(1.0, k / 8)
    # The core throbs once in a turn (16 pictures), so the round has no seam.
    beat = 0.5 + 0.5 * math.cos(math.tau * (k - 8) / 16) if k >= 8 else 1.0
    for r in range(18, 4, -2):
        p.disc(26, 26, r, glow, 0.10 * lit * (0.6 + 0.4 * beat))
    p.disc(26, 26, 5, mix((40, 34, 40), glow, lit))
    p.disc(24.5, 24.5, 2, CREAM, 0.75 * lit)
    for ring in range(3):
        # A ring seen aslant: its small axis swings with the turn; an electron runs on it.
        turn = math.tau * (k - 8) / 16 if k >= 8 else 0.0
        a = math.pi * ring / 3 + 0.3
        wide, thin = 6 + 14 * lit, (6 + 14 * lit) * abs(math.cos(turn / 2 + ring * math.pi / 3))
        pts = []
        for n in range(33):
            t = math.tau * n / 32
            (x, y) = (wide * math.cos(t), thin * math.sin(t))
            pts.append((26 + x * math.cos(a) - y * math.sin(a), 26 + x * math.sin(a) + y * math.cos(a)))
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            d = math.hypot(x1 - x0, y1 - y0) or 1.0
            (nx, ny) = ((y0 - y1) / d * 0.6, (x1 - x0) / d * 0.6)
            p.poly([(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)], (214, 220, 234), 0.9)
        (x, y) = pts[(2 * (k - 8) + 11 * ring) % 32 if k >= 8 else 11 * ring]
        p.disc(x, y, 1.8, CREAM, lit)
    return p


def base_lamp(lit):
    """The little lamp beside a base, 10 x 10."""
    p = Plate(10, 10)
    p.rect(0, 0, 10, 10, GLASS)
    p.disc(5, 5, 4.5, BRASS)
    p.disc(5, 5, 3.2, (255, 206, 110) if lit else (62, 44, 34))
    return p


def stop(pressed):
    """The key that stops a base's work, 14 x 14: a red button with a cross."""
    p = Plate(14, 14)
    p.rect(0, 0, 14, 14, GLASS)
    p.disc(7, 7, 6.5, BRASS)
    p.disc(7, 7, 5.3, (110, 22, 20) if pressed else ENAMEL)
    for s in (1, -1):
        p.poly([(4.2, 7 - s * 2.8 - 0.8), (9.8, 7 + s * 2.8 - 0.8), (9.8, 7 + s * 2.8 + 0.8), (4.2, 7 - s * 2.8 + 0.8)], CREAM)
    return p


def button(w, h, face, rim, lamp=None):
    """A stepped push-plate, twice its design size."""
    p = Plate(w, h)
    p.rect(0, 0, w, h, (22, 25, 50))
    p.step(0, 0, w, h, 4, rim)
    p.step(1, 1, w - 2, h - 2, 4, NIGHT)
    p.step(1.5, 1.5, w - 3, h - 3, 4, face)
    if lamp:
        p.rect(5, h - 4, w - 10, 1.5, lamp, r=0.7)
    return p


def arrow(kind, face, rim):
    p = Plate(16, 16)
    p.rect(0, 0, 16, 16, GLASS)
    p.step(0, 0, 16, 16, 4, rim)
    p.step(1.2, 1.2, 13.6, 13.6, 4, face)
    pts = {"up": [(8, 4), (12, 11), (4, 11)], "down": [(8, 12), (4, 5), (12, 5)],
           "left": [(4, 8), (11, 4), (11, 12)], "right": [(12, 8), (5, 4), (5, 12)]}
    p.poly(pts[kind], CREAM)
    return p


def pointer():
    """The mouse pointer: a chrome nose cone with red fins, pointing up and to the left. Its
    dark outline blends with the see-through colour round it, so no bright fringe is left."""
    p = Plate(20, 26, k=3)
    p.clear = (4, 6, 14)
    p.rect(0, 0, 20, 26, p.clear)
    p.poly([(0, 0), (0, 21), (5, 16.5), (9, 25), (13.5, 23), (10, 14.8), (17, 14)], (4, 6, 14))
    p.poly([(5.6, 14), (9.4, 23.4), (12, 22.2), (8.4, 13.6)], ENAMEL)
    p.poly([(1, 2.4), (1, 18.6), (6.6, 13.4)], ramp((0, (246, 248, 252)), (1, (150, 158, 180))))
    p.poly([(1, 2.4), (6.6, 13.4), (14.6, 13)], ramp((0, (214, 220, 232)), (1, (84, 90, 116))))
    p.poly([(5.2, 7.6), (8.2, 13.3), (14.6, 13)], ENAMEL)
    return p


def socket(kind):
    """A hard point's round socket with what is fitted in it."""
    p = Plate(34, 34)
    p.rect(0, 0, 34, 34, (20, 23, 46))
    p.disc(17, 17, 16.5, BRASS if kind != "none" else CHROME)
    p.disc(17, 17, 14, ramp((0, (18, 30, 46)), (1, GLASS)))
    if kind == "beam":
        p.rect(7, 15, 13, 4, CHROME, r=2)
        p.disc(21, 17, 3.4, BRASS)
        for r in (5, 7):
            p.disc(21, 17, r, TEAL, 0.7, inner=r - 0.9)
    elif kind == "missile":
        rocket(p, 17, 6, 17)
    elif kind == "armor":
        p.poly([(9, 8), (25, 8), (25, 18), (17, 27), (9, 18)], BRASS)
        p.poly([(11, 10), (23, 10), (23, 17.4), (17, 24.4), (11, 17.4)], CHROME)
    elif kind == "shield":
        for r, a in ((11, 0.35), (8.5, 0.6), (6, 0.9)):
            p.disc(17, 17, r, TEAL, a, inner=r - 1.4)
        p.disc(17, 17, 2.4, CREAM)
    elif kind == "engine":
        p.poly([(13, 7), (21, 7), (19, 14), (15, 14)], CHROME)
        p.poly([(15, 14), (19, 14), (24, 20), (10, 20)], BRASS)
        p.poly([(12, 21), (22, 21), (17, 28)], ENAMEL)
        p.poly([(14.5, 21), (19.5, 21), (17, 25)], CREAM)
    elif kind == "none":
        p.poly([(10, 11.5), (11.5, 10), (24, 22.5), (22.5, 24)], (110, 40, 40))
        p.poly([(24, 11.5), (22.5, 10), (10, 22.5), (11.5, 24)], (110, 40, 40))
    return p


def socket_mark():
    """The ring of light round the chosen socket; its middle is see-through. It lies on the
    socket's brass rim, which keeps the item inside in full view."""
    p = Plate(34, 34, 3)
    p.clear = (255, 0, 255)
    p.rect(0, 0, 34, 34, p.clear)
    p.disc(17, 17, 17, ENAMEL, inner=12.4)
    p.disc(17, 17, 16.2, CREAM, inner=13.2)
    return p


def raider_badge():
    """The Black Comet raiders' mark on the briefing: a dark comet on a red roundel."""
    p = Plate(16, 16, 3)
    p.clear = (255, 0, 255)
    p.rect(0, 0, 16, 16, p.clear)
    p.disc(8, 8, 7.6, CREAM)
    p.disc(8, 8, 6.5, RED)
    p.poly([(4.2, 9.2), (12.6, 2.8), (13.4, 3.8), (6.8, 11.8)], NIGHT)
    p.disc(5.8, 10.2, 2.7, NIGHT)
    p.disc(5.2, 9.6, 0.9, CREAM)
    return p


# The rocketeers, in the order of `pilots.names` (strategy/pilots.yaml): skin, hair and its
# cut, what they wear on the head, a moustache or lipstick, and the backdrop.
TONES = {"fair": (236, 196, 164), "tan": (206, 154, 112), "brown": (150, 100, 66), "dark": (104, 68, 46)}
HAIR = {"black": (34, 28, 32), "brown": (92, 56, 30), "blond": (226, 184, 92), "red": (176, 70, 32), "grey": (150, 150, 158)}
SUIT = {"red": ENAMEL, "navy": (52, 62, 116), "gold": BRASS}
FACES = [
    ("fair", "blond", "short", "goggles", None, "red"),       # Ace Halloran
    ("tan", "red", "waves", None, "lips", "navy"),            # Dixie Moreau
    ("fair", "brown", "short", "cap", "moustache", "gold"),   # Buck Kowalski
    ("fair", "black", "bob", None, "lips", "red"),            # Vera Strand
    ("tan", "black", "short", None, "moustache", "navy"),     # Sal Navarro
    ("fair", "black", "bob", "goggles", "lips", "gold"),      # Penny Ito
    ("tan", "brown", "short", "helmet", None, "red"),         # Rex Calloway
    ("tan", "brown", "waves", "goggles", "lips", "red"),      # Lulu Bianchi
    ("dark", "black", "short", None, None, "gold"),           # Hank Osei
    ("brown", "black", "waves", None, "lips", "navy"),        # Mae Delacroix
    ("brown", "black", "short", "goggles", None, "navy"),     # Jet Ramirez
    ("fair", "blond", "bob", "cap", "lips", "navy"),          # Nora Lindqvist
    ("dark", "grey", "short", "cap", "moustache", "red"),     # Clancy Obi
    ("fair", "red", "bob", "helmet", "lips", "gold"),         # Ruby Fairweather
]


def portrait(k):
    """A rocketeer's portrait: head and shoulders before a sunburst, as a serial's title
    card would show the cast."""
    tone, hair, cut, hat, extra, suit = FACES[k]
    skin, hair, suit = TONES[tone], HAIR[hair], SUIT[suit]
    shade, line = mix(skin, (60, 24, 16), 0.35), mix(skin, (30, 12, 12), 0.75)
    p = Plate(48, 48, 3)
    p.rect(0, 0, 48, 48, ramp((0, (40, 72, 104)), (1, (18, 24, 52))))
    for i in range(12):
        a0, a1 = math.tau * i / 12, math.tau * (i + 0.5) / 12
        p.poly([(24, 24), (24 + 50 * math.cos(a0), 24 + 50 * math.sin(a0)), (24 + 50 * math.cos(a1), 24 + 50 * math.sin(a1))], GOLD, 0.16)
    # Hair that falls behind the head.
    if cut == "bob":
        p.rect(12.5, 12, 23, 22, hair, r=8)
    elif cut == "waves":
        for x, y, q in ((14, 20, 5), (34, 20, 5), (12.5, 27, 5), (35.5, 27, 5), (14, 33, 4), (34, 33, 4)):
            p.disc(x, y, q, hair)
    # The suit, its collar and the neck.
    p.poly([(4, 48), (7, 40), (17, 36), (31, 36), (41, 40), (44, 48)], suit)
    p.poly([(19, 30), (29, 30), (30, 38), (24, 43), (18, 38)], shade)
    p.poly([(16, 35), (19, 34), (24, 43), (22, 46)], BRASS)
    p.poly([(32, 35), (29, 34), (24, 43), (26, 46)], BRASS)
    # The head: a round crown on a narrower jaw.
    p.disc(14.6, 23.5, 2.2, shade)
    p.disc(33.4, 23.5, 2.2, shade)
    p.disc(24, 20, 9.4, skin)
    p.poly([(14.6, 20), (33.4, 20), (32, 28), (27.5, 33.5), (20.5, 33.5), (16, 28)], skin)
    p.poly([(29, 12), (33.4, 20), (32, 28), (27.5, 33.5), (29.5, 26)], shade, 0.45)
    # Brows, eyes, nose and mouth.
    for x in (19.8, 28.2):
        p.rect(x - 2.3, 19.2, 4.6, 0.9, hair if hair != HAIR["blond"] else mix(hair, line, 0.4))
        p.rect(x - 1.7, 21.3, 3.4, 1.9, (244, 240, 230), r=0.9)
        p.disc(x, 22.2, 1.0, (30, 34, 48))
    p.poly([(24, 21.5), (25.8, 26), (23, 26)], shade)
    if extra == "lips":
        p.poly([(21, 29.2), (23.2, 28.4), (24.8, 28.4), (27, 29.2), (24, 31.2)], (190, 42, 46))
    else:
        p.rect(21, 29.4, 6, 0.9, line)
    if extra == "moustache":
        p.poly([(24, 27), (28.6, 28.9), (24, 28.4), (19.4, 28.9)], hair)
    # The hair on top, then what is worn over it.
    if hat not in ("cap", "helmet"):
        p.poly([(14, 21), (13.8, 14), (18, 9), (26, 7.6), (32, 10.4), (34.4, 15), (34, 21), (32, 16.4), (25, 14.4), (19, 16), (16, 17)], hair)
        p.poly([(19, 11), (26, 9), (30, 11), (25, 11)], (255, 255, 255), 0.18)
    if hat == "goggles":
        p.rect(13.6, 12.4, 20.8, 2.4, (70, 44, 26))
        for x in (19.4, 28.6):
            p.disc(x, 13.4, 4.1, BRASS)
            p.disc(x, 13.4, 2.9, ramp((0, (190, 230, 236)), (1, (44, 92, 112))))
    elif hat == "cap":
        leather = ramp((0, (150, 98, 54)), (1, (84, 50, 26)))
        p.poly([(13, 28), (12.8, 15), (17, 8.6), (24, 6.8), (31, 8.6), (35.2, 15), (35, 28), (32.6, 27), (32, 17), (24, 15), (16, 17), (15.4, 27)], leather)
        p.rect(23.4, 7, 1.2, 8, (60, 34, 18))
        for x in (19.6, 28.4):
            p.disc(x, 12.4, 3.6, BRASS)
            p.disc(x, 12.4, 2.4, ramp((0, (190, 230, 236)), (1, (44, 92, 112))))
    elif hat == "helmet":
        p.poly([(13, 27), (12.6, 15), (17, 8.4), (24, 6.4), (31, 8.4), (35.4, 15), (35, 27), (32.4, 25), (32, 17.4), (24, 15.4), (16, 17.4), (15.6, 25)], CHROME)
        p.poly([(22.6, 15), (22.8, 2.6), (25.2, 2.6), (25.4, 15)], ENAMEL)
        for x in (13.6, 34.4):
            p.disc(x, 22, 3, BRASS)
    # The frame over it: its rim drawn as four stepped bands.
    for x, y, w, h in ((0, 0, 48, 2), (0, 46, 48, 2), (0, 0, 2, 48), (46, 0, 2, 48)):
        p.rect(x, y, w, h, GOLD)
    for x, y in ((0, 0), (44, 0), (0, 44), (44, 44)):
        p.rect(x, y, 4, 4, GOLD)
    return p


def empty_frame():
    """A portrait nobody has yet: a dim frame round a helmet's outline."""
    p = Plate(48, 48, 3)
    p.rect(0, 0, 48, 48, BRONZE)
    p.rect(2, 2, 44, 44, ramp((0, (16, 24, 40)), (1, GLASS)))
    for x, y in ((0, 0), (44, 0), (0, 44), (44, 44)):
        p.rect(x, y, 4, 4, BRONZE)
    p.disc(24, 21, 9, (40, 50, 76))
    p.poly([(8, 46), (12, 38), (20, 34), (28, 34), (36, 38), (40, 46)], (40, 50, 76))
    return p


def chosen_frame():
    """The mark round the chosen portrait; its middle is see-through."""
    p = Plate(48, 48, 3)
    p.clear = (255, 0, 255)
    p.rect(0, 0, 48, 48, p.clear)
    for x, y, w, h in ((0, 0, 48, 3), (0, 45, 48, 3), (0, 0, 3, 48), (45, 0, 3, 48)):
        p.rect(x, y, w, h, CREAM)
    for x, y in ((0, 0), (42, 0), (0, 42), (42, 42)):
        p.rect(x, y, 6, 6, RED)
        p.rect(x + 1, y + 1, 4, 4, CREAM)
    return p


NAVY_FACE = ramp((0, (64, 72, 118)), (0.5, (36, 40, 76)), (1, (22, 24, 50)))
# A button's looks: its face, its rim, and the lamp line at its foot.
LOOKS = {"up": (NAVY_FACE, BRASS, None), "hover": (NAVY_FACE, CHROME, GOLD), "on": (ENAMEL, BRASS, CREAM)}
LEVER = {"up": ENAMEL, "hover": ENAMEL, "on": ramp((0, (255, 170, 90)), (1, RED))}


PICTURES = {"starfield": starfield, "bridge": bridge, "briefing": briefing, "title": title, "loading": loading,
            "load": load, "credits": credits, "victory": victory, "defeat": defeat}


def paint(name):
    """Paints and writes the image `ui_<name>.png` and its vector twin, unless a person has
    changed them."""
    if vector.edited(f"ui_{name}.png"):
        return f"ui_{name}.png", 0, 0
    kind, _, rest = name.partition("_")
    if name in GLASSES:
        p = panel(name)
    elif kind in PICTURES:
        p = PICTURES[kind]()
    elif kind == "ball":
        p = ball(int(rest))
    elif kind in ("atom", "atomred"):
        p = atom(int(rest), (255, 206, 110) if kind == "atom" else (250, 60, 44))
    elif kind == "menu":
        p = menu_key(rest)
    elif kind == "lamp":
        p = base_lamp(rest == "1")
    elif kind == "stop":
        p = stop(rest == "1")
    elif kind == "lamps":
        p = lamps(int(rest))
    elif name in ("options", "simulator"):
        p = menu_page(name)
    elif kind == "slider":
        p = slider()
    elif kind == "pointer":
        p = pointer()
    elif kind == "face":
        p = {"empty": empty_frame, "chosen": chosen_frame}[rest]() if not rest.isdigit() else portrait(int(rest))
    elif kind == "socket":
        p = socket_mark() if rest == "chosen" else socket(rest)
    elif kind == "badge":
        p = raider_badge()
    elif kind == "arrow":
        shape, _, on = rest.partition("_")
        p = arrow(shape, ENAMEL if on else NAVY_FACE, CREAM if on else BRASS)
    else:
        face, rim, lamp = LOOKS[rest]
        w, h = {"plate": (66, 18), "bar": (130, 22), "lever": (100, 44)}[kind]
        p = button(w, h, LEVER[rest] if kind == "lever" else face, rim, lamp)
    return p.save(f"ui_{name}.png")


def build_all():
    """Paints every screen, button and socket, four at a time (each is independent, and a
    full screen takes seconds). Returns the list of written files."""
    names = [*PICTURES, "options", "simulator", *GLASSES, "slider", "pointer", "badge_raider"]
    names += [f"{k}_{look}" for k in ("plate", "bar", "lever") for look in LOOKS]
    names += [f"arrow_{k}{on}" for k in ("up", "down", "left", "right") for on in ("", "_on")]
    names += [f"socket_{k}" for k in ("beam", "missile", "armor", "shield", "engine", "empty", "none", "chosen")]
    names += [f"face_{k}" for k in (*range(len(FACES)), "empty", "chosen")]
    names += [f"menu_{look}" for look in LOOKS]
    names += [f"lamps_{n}" for n in range(6)]
    names += [f"ball_{n}" for n in range(17)]
    names += [f"{k}_{n}" for k in ("atom", "atomred") for n in range(24)]
    names += [f"{k}_{n}" for k in ("lamp", "stop") for n in range(2)]
    with ProcessPoolExecutor(4) as pool:
        return list(pool.map(paint, names))


if __name__ == "__main__":
    for name, w, h in build_all():
        print(f"{name:28s} {w}x{h}")
