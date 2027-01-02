"""The default campaign's closest look at a star: suns, planets, rocks and small beacons.

The film serials hung painted globes on wires before a black curtain and set an arc lamp
behind them. These pictures follow them: suns are lamps with a crown of deco rays, planets
are airbrushed globes with a hard shadow on one side. They have real transparency (the map's
sky shows through), which the span painter of screens.py has not, so each pixel is worked
out here on its own, sampled 3 x 3 times to smooth the edges.

Frames follow each other in the files' last number: `ui_planet_2_0.png`, `ui_planet_2_1.png`...
"""
import math
import os
import random
import struct
import zlib
from concurrent.futures import ProcessPoolExecutor

from common import PACK
from screens import BRONZE, CREAM, GOLD, RED, TEAL, mix

OUT = os.path.join(PACK, "textures")
SUB = 3  # samples across a pixel, each way
FRAMES = {"star": 6, "planet": 8, "rock": 6}

# The heart, the face and the crown of each star class.
STARS = {
    "yellow": ((255, 250, 214), (252, 206, 84), (226, 140, 40)),
    "orange": ((255, 236, 190), (244, 158, 58), (200, 84, 28)),
    "red": ((255, 210, 170), (226, 82, 44), (150, 30, 22)),
    "white": ((255, 255, 255), (226, 232, 248), (142, 156, 200)),
    "blue": ((240, 250, 255), (132, 186, 250), (56, 96, 206)),
}


def write(name, size, shade):
    """Writes a square picture; `shade(x, y)`, with x and y from -1 to 1, gives a colour and
    how solid it is (0 to 1)."""
    raw = bytearray()
    for py in range(size):
        raw.append(0)  # PNG filter "none"
        for px in range(size):
            total, solid = [0.0, 0.0, 0.0], 0.0
            for k in range(SUB * SUB):
                x = (px + (k % SUB + 0.5) / SUB) / size * 2 - 1
                y = (py + (k // SUB + 0.5) / SUB) / size * 2 - 1
                c, a = shade(x, y)
                a = min(1.0, max(0.0, a))
                solid += a
                for i in range(3):
                    total[i] += c[i] * a
            # A colour counts by how solid it is, so that edges do not darken.
            rgb = [min(255, max(0, int(t / solid + 0.5))) for t in total] if solid else [0, 0, 0]
            raw += bytes(rgb + [int(solid / (SUB * SUB) * 255 + 0.5)])

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    with open(os.path.join(OUT, name), "wb") as fh:
        fh.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
                 + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b""))
    return name, size, size


def star(which, frame):
    """A sun: a lamp's hot face in a crown of long and short rays that turn a little."""
    heart, face, crown = STARS[which]
    turn = frame / FRAMES["star"]

    def shade(x, y):
        d, a = math.hypot(x, y), math.atan2(y, x)
        if d < 0.42:
            # Slow bands across the face, as heat behind a glass.
            swirl = 0.5 + 0.5 * math.sin(9 * y + 3 * math.sin(4 * x + math.tau * turn))
            t = min(1.0, (d / 0.42) ** 2 * 0.8 + 0.2 * swirl)
            return mix(heart, face, t), 1.0
        # Twelve rays, every other one short; one frame's step after the last is the first again.
        ray = (a / math.tau * 12 + turn * 2) % 2
        near = abs(ray - 1)  # 1 on a long ray's line, 0 on a short one's
        reach = 0.95 if near > 0.5 else 0.72
        edge = abs(near - 1) if near > 0.5 else near
        wide = 0.34 * max(0.0, 1 - (d - 0.42) / (reach - 0.42))
        glow = max(0.0, 1 - (d - 0.42) / 0.5) ** 2.2 * 0.7
        lit = 0.9 * (1 - (d - 0.42) / 0.6) if edge < wide else 0.0
        return mix(face, crown, min(1.0, (d - 0.42) / 0.3)), max(glow, lit)

    return write(f"ui_star_{which}_{frame}.png", 96, shade)


def bands(lon, lat):
    """The striped giant: belts of cloud with a ragged edge."""
    v = lat * 5.2 + 0.16 * math.sin(4 * lon + 6 * lat) + 0.1 * math.sin(12 * lon)
    t = 0.5 + 0.5 * math.sin(v * 2.2)
    return mix((206, 150, 84), (246, 224, 174), t)


def canals(lon, lat):
    """The red desert, with the canals every serial's Mars has, and a white cap."""
    if lat < -1.15 + 0.06 * math.sin(8 * lon):
        return (240, 236, 226)
    lines = min(abs(math.sin(2 * lon + 2.4 * lat)), abs(math.sin(2 * lon - 1.8 * lat + 1)))
    dust = 0.5 + 0.5 * math.sin(4 * lon + 3 * math.sin(3 * lat))
    return (104, 34, 30) if lines < 0.12 else mix((186, 70, 40), (222, 116, 66), dust)


def seas(lon, lat):
    """Green land in a teal sea, under a few long clouds."""
    land = math.sin(4 * lon + 1.7 * math.sin(3 * lat)) + 0.7 * math.sin(8 * lon - 4 * lat) + 0.4 * math.cos(5 * lat)
    if math.sin(9 * lat + 1.2 * math.sin(4 * lon)) > 0.86:
        return CREAM
    return mix((92, 128, 62), (164, 150, 84), min(1.0, land - 0.55)) if land > 0.55 else mix((20, 70, 104), TEAL, 0.35 + 0.2 * land)


def craters(lon, lat):
    """A dead grey moon: rings of old blows (the same ones four times round)."""
    c = (150, 150, 158)
    for lo, la, r in ((0.3, 0.2, 0.3), (1.1, -0.5, 0.22), (0.8, 0.75, 0.2), (0.1, -0.9, 0.24), (1.35, 0.35, 0.14)):
        dl = (lon - lo + math.pi / 4) % (math.pi / 2) - math.pi / 4
        d = math.hypot(dl * math.cos(lat), lat - la) / r
        if d < 1:
            c = (104, 104, 116) if d < 0.75 else (206, 204, 198)
    return c


def ice(lon, lat):
    """Pale violet ice, cracked."""
    crack = abs(math.sin(4 * lon + 2 * math.sin(4 * lat)) * math.cos(3 * lat + math.sin(8 * lon)))
    return (92, 86, 150) if crack < 0.09 else mix((168, 164, 220), (232, 236, 250), min(1.0, crack * 1.3))


# The surface, and whether the planet has a ring.
PLANETS = ((bands, True), (canals, False), (seas, False), (craters, False), (ice, False))


def planet(k, frame):
    """A globe lit from the upper left. Its surface repeats four times round, so a quarter
    turn is a whole round of frames."""
    surface, ringed = PLANETS[k]
    spin = frame / FRAMES["planet"] * math.pi / 2
    radius = 0.62 if ringed else 0.94

    def ring(x, y):
        # A flat ring seen from a little above, tilted.
        u, v = x * 0.94 + y * 0.34, (y * 0.94 - x * 0.34) / 0.3
        d = math.hypot(u, v)
        if not 0.76 < d < 1.0 or 0.87 < d < 0.89:
            return None
        return v > 0, mix(BRONZE, CREAM, (d - 0.76) / 0.24)

    def shade(x, y):
        r = ring(x, y) if ringed else None
        if r and r[0]:
            return r[1], 1.0
        d2 = (x * x + y * y) / (radius * radius)
        if d2 >= 1:
            return (r[1], 0.9) if r else ((0, 0, 0), 0.0)
        z = math.sqrt(1 - d2)
        nx, ny = x / radius, y / radius
        c = surface(math.atan2(nx, z) + spin, math.asin(max(-1.0, min(1.0, ny))))
        light = max(0.0, -0.55 * nx - 0.5 * ny + 0.67 * z)
        c = mix((10, 10, 26), c, min(1.0, 0.12 + 1.05 * light))
        return mix(c, (255, 250, 232), max(0.0, light - 0.93) * 6), 1.0

    return write(f"ui_planet_{k}_{frame}.png", 48, shade)


def rock(frame):
    """A tumbling lump of ore."""
    rnd = random.Random(1939)
    waves = [(n, rnd.uniform(0.04, 0.13), rnd.uniform(0, math.tau)) for n in (2, 3, 5)]
    turn = math.tau * frame / FRAMES["rock"]

    def shade(x, y):
        a = math.atan2(y, x) - turn
        edge = 0.7 + sum(h * math.sin(n * a + p) for n, h, p in waves)
        d = math.hypot(x, y) / edge
        if d >= 1:
            return (0, 0, 0), 0.0
        z = math.sqrt(1 - d * d)
        light = max(0.0, (-0.55 * x - 0.55 * y) / edge + 0.6 * z)
        facet = 0.12 * math.sin(3 * a + 7 * d)
        return mix((44, 26, 20), (222, 176, 116), min(1.0, light + facet)), 1.0

    return write(f"ui_rock_{frame}.png", 20, shade)


def beacon(which):
    """What stands near a planet: a domed outpost, the same of the rival's, a platform's star."""
    def dome(body, light):
        def shade(x, y):
            if y > 0.45:
                return (body, 1.0) if y < 0.75 and abs(x) < 0.9 else ((0, 0, 0), 0.0)
            if math.hypot(x, y - 0.45) < 0.7:
                return mix(light, body, max(0.0, min(1.0, 0.5 + 0.7 * x))), 1.0
            return (light, 1.0) if abs(x) < 0.1 and -0.95 < y < 0 else ((0, 0, 0), 0.0)
        return shade

    def spark(x, y):
        return mix(CREAM, GOLD, min(1.0, math.hypot(x, y))), 1.0 if math.sqrt(abs(x)) + math.sqrt(abs(y)) < 0.98 else 0.0

    return write(f"ui_beacon_{which}.png", 24, {"outpost": dome(TEAL, CREAM), "rival": dome(RED, GOLD), "platform": spark}[which])


def mark(which):
    """What a place is, at a glance: a white shape for the map, tinted there. Bold, for it is
    seen a dozen pixels wide."""
    box = lambda x, y, x0, y0, x1, y1: x0 <= x <= x1 and y0 <= y <= y1

    def bar(x, y, x0, y0, x1, y1, w):
        """Whether a point is within `w` of the line from one point to another."""
        dx, dy = x1 - x0, y1 - y0
        t = max(0.0, min(1.0, ((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy)))
        return math.hypot(x - x0 - t * dx, y - y0 - t * dy) <= w

    def base(x, y):  # a star in a ring: the Guard
        r, a = math.hypot(x, y), math.atan2(x, -y) % (math.tau / 5)
        a = min(a, math.tau / 5 - a)
        return 0.78 <= r <= 0.98 or r * math.cos(a) + r * math.sin(a) * 1.38 < 0.6

    def mining(x, y):  # a pick
        head = 0.78 <= math.hypot(x, y - 0.55) <= 1.14 and y < -0.05 + 0.1 * abs(x)
        return (head and abs(x) < 0.95) or bar(x, y, 0, -0.4, 0, 0.9, 0.15)

    def manufacturing(x, y):  # a works: saw-tooth roof and a chimney
        roof = 0.1 - 0.55 * ((x + 0.95) % 0.65) / 0.65 if x < 0.36 else 0.1
        return box(x, y, -0.95, roof, 0.95, 0.85) or box(x, y, 0.5, -0.9, 0.85, 0.85)

    def research(x, y):  # a flask
        neck = box(x, y, -0.2, -0.75, 0.2, 0.05) or box(x, y, -0.36, -0.95, 0.36, -0.72)
        return neck or (-0.1 <= y <= 0.9 and abs(x) < 0.2 + 0.72 * (y + 0.1))

    def colony(x, y):  # a dome on the ground, with a door
        door = abs(x) < 0.17 and y > 0.15
        return (math.hypot(x, y - 0.5) < 0.88 and y <= 0.5 and not door) or box(x, y, -1.0, 0.5, 1.0, 0.75)

    def gate(x, y):  # a ring with a coil on each side
        r = math.hypot(x, y)
        a = math.atan2(y, x) % (math.pi / 2)
        a = min(a, math.pi / 2 - a)
        return 0.66 <= r <= 0.8 or (0.6 <= r <= 1.0 and r * math.sin(a) < 0.13)

    def senate(x, y):  # a parliament: a dome on columns, and steps
        dome = math.hypot(x, y + 0.2) < 0.62 and y <= -0.2
        columns = -0.05 <= y <= 0.6 and abs(x) < 0.8 and (x + 0.8) % 0.4 < 0.2
        return dome or columns or box(x, y, -0.8, -0.2, 0.8, -0.05) or box(x, y, -0.95, 0.6, 0.95, 0.85)

    shape = {"senate": senate, "gate": gate, "base": base, "mining": mining, "manufacturing": manufacturing, "research": research, "colony": colony}[which]
    return write(f"ui_mark_{which}.png", 32, lambda x, y: ((255, 255, 255), 1.0 if shape(x, y) else 0.0))


MARKS = ("gate", "base", "mining", "manufacturing", "research", "colony", "senate")


def make(job):
    kind, *rest = job
    return {"star": star, "planet": planet, "rock": rock, "beacon": beacon, "mark": mark}[kind](*rest)


def build_all():
    """Paints them all, four at a time. Returns the list of written files."""
    jobs = [("star", s, f) for s in STARS for f in range(FRAMES["star"])]
    jobs += [("planet", k, f) for k in range(len(PLANETS)) for f in range(FRAMES["planet"])]
    jobs += [("rock", f) for f in range(FRAMES["rock"])] + [("beacon", b) for b in ("outpost", "rival", "platform")]
    jobs += [("mark", m) for m in MARKS]
    with ProcessPoolExecutor(4) as pool:
        return list(pool.map(make, jobs))


if __name__ == "__main__":
    for name, w, h in build_all():
        print(f"{name:28s} {w}x{h}")
