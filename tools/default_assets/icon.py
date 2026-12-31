#!/usr/bin/env python3
"""Paints the program's icon: a Comet firing both its ray guns.

    python3 tools/default_assets/icon.py            # writes assets/icon/
    python3 tools/default_assets/icon.py out.png    # only the large picture, to look at

It renders the game's own model (resources/default/models/comet.obj) with a small z-buffer
rasteriser, and writes

* `icon.png`  - 1024 x 1024 with transparency, the master;
* `icon.icns` - the macOS app's icon: a list of PNGs from 16 to 1024 pixels;
* `icon.rgba` - 16, 32 and 64 pixels as raw RGBA, one after another: what the window
                shows on Windows and Linux (src/main.rs).

Run it by hand when the Comet changes; the results are committed. Standard library only.
"""
import math
import os
import struct
import sys
import zlib

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import add, cross, dot, mul, norm, png_read_rgb, sub  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MODELS = os.path.join(ROOT, "resources", "default", "models")
OUT = os.path.join(ROOT, "assets", "icon")
SIZE = 1024
FINE = 2  # the craft is drawn so much larger and averaged down, for smooth edges

# Where the nose and the top of the craft point: x right, y up, z towards the viewer.
NOSE = norm((0.70, 0.62, 0.36))
TOP = (-0.42, 0.10, 0.90)
TOP = norm(sub(TOP, mul(NOSE, dot(TOP, NOSE))))
RIGHT = cross(NOSE, TOP)
EYE = 34.0     # the viewer's distance, model units
SCALE = 57.0   # pixels per model unit at the craft's middle
CENTRE = (474.0, 536.0)
MUZZLES = [(-2.29, -0.40, -3.6), (2.29, -0.40, -3.6)]
LIGHT = norm((-0.35, 0.75, 0.62))


def turn(p):
    """Model (nose along -z, up +y) to view."""
    return add(add(mul(RIGHT, p[0]), mul(TOP, p[1])), mul(NOSE, -p[2]))


def project(p):
    k = SCALE * EYE / (EYE - p[2])
    return CENTRE[0] + p[0] * k, CENTRE[1] - p[1] * k


def load():
    """The triangles as (material, [(view position, view normal, uv)] * 3), and the materials."""
    mats, name = {}, None
    for line in open(os.path.join(MODELS, "comet.mtl")):
        w = line.split()
        if w[:1] == ["newmtl"]:
            name = w[1]
            mats[name] = [(1.0, 1.0, 1.0), None]
        elif w[:1] == ["Kd"]:
            mats[name][0] = tuple(map(float, w[1:4]))
        elif w[:1] == ["map_Kd"]:
            mats[name][1] = png_read_rgb(open(os.path.join(MODELS, w[1]), "rb").read())
    v, vt, vn, tris = [], [], [], []
    for line in open(os.path.join(MODELS, "comet.obj")):
        w = line.split()
        if not w:
            continue
        if w[0] == "v":
            v.append(turn(tuple(map(float, w[1:4]))))
        elif w[0] == "vn":
            vn.append(turn(tuple(map(float, w[1:4]))))
        elif w[0] == "vt":
            vt.append(tuple(map(float, w[1:3])))
        elif w[0] == "usemtl":
            name = w[1]
        elif w[0] == "f":
            c = [(x.split("/") + ["", ""])[:3] for x in w[1:]]  # point/uv/normal, the last two optional
            pts = [v[int(a) - 1] for a, _, _ in c]
            flat = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]))
            c = [(p, vn[int(n) - 1] if n else flat, vt[int(t) - 1] if t else (0.0, 0.0)) for p, (_, t, n) in zip(pts, c)]
            tris.extend((name, (c[0], c[i], c[i + 1])) for i in range(1, len(c) - 1))
    return tris, mats


def shade(mat, colour, n):
    """Paint under a lamp from the upper left, with a highlight and a cool rim."""
    n = norm(n)
    lit = 0.30 + 0.85 * max(0.0, dot(n, LIGHT))
    half = norm(add(LIGHT, (0, 0, 1)))
    shiny = {"chrome": (0.75, 40), "glass": (0.9, 60), "hull": (0.35, 24), "red": (0.4, 24)}.get(mat, (0.2, 16))
    spec = shiny[0] * max(0.0, dot(n, half)) ** shiny[1]
    rim = 0.45 * (1.0 - max(0.0, n[2])) ** 3
    if mat == "chrome":  # it mirrors a dark ground and a bright sky
        lit *= 0.72 + 0.4 * n[1]
    if mat == "exhaust":
        lit = 1.6
    return (colour[0] * lit + spec + rim * 0.35, colour[1] * lit + spec + rim * 0.6, colour[2] * lit + spec + rim)


def craft():
    """The craft at FINE times the size: {pixel index: (depth, colour)}."""
    tris, mats = load()
    wide, out = SIZE * FINE, {}
    for mat, corners in tris:
        base, tex = mats[mat]
        q = [tuple(c * FINE for c in project(p)) for p, _, _ in corners]
        area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1])
        if abs(area) < 1e-9:
            continue
        x0, x1 = max(0, int(min(a[0] for a in q))), min(wide - 1, int(max(a[0] for a in q)) + 1)
        y0, y1 = max(0, int(min(a[1] for a in q))), min(wide - 1, int(max(a[1] for a in q)) + 1)
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                px, py = x + 0.5, y + 0.5
                a = ((q[1][0] - px) * (q[2][1] - py) - (q[2][0] - px) * (q[1][1] - py)) / area
                b = ((q[2][0] - px) * (q[0][1] - py) - (q[0][0] - px) * (q[2][1] - py)) / area
                c = 1.0 - a - b
                if a < 0 or b < 0 or c < 0:
                    continue
                w = (a, b, c)
                z = sum(k * p[2] for k, (p, _, _) in zip(w, corners))
                at = y * wide + x
                if at in out and out[at][0] >= z:
                    continue
                n = tuple(sum(k * m[i] for k, (_, m, _) in zip(w, corners)) for i in range(3))
                colour = base
                if tex:
                    tw, th, rows = tex
                    u = sum(k * t[0] for k, (_, _, t) in zip(w, corners)) % 1.0
                    t = sum(k * t[1] for k, (_, _, t) in zip(w, corners)) % 1.0
                    i, row = int(u * tw) % tw * 3, rows[int((1.0 - t) * th) % th]
                    colour = tuple(k * row[i + j] / 255.0 for j, k in enumerate(base))
                out[at] = (z, shade(mat, colour, n))
    return out


def along(p, a, b):
    """How far along the segment a-b the point nearest to p is (0..1), and how far p is from it."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    t = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)))
    return t, math.hypot(p[0] - a[0] - dx * t, p[1] - a[1] - dy * t)


def corner_distance(x, y, half, radius):
    """Signed distance to a rounded square around the middle (negative: inside)."""
    dx, dy = abs(x - SIZE / 2) - half + radius, abs(y - SIZE / 2) - half + radius
    return math.hypot(max(dx, 0.0), max(dy, 0.0)) + min(max(dx, dy), 0.0) - radius


def paint():
    """The master picture: rows of RGBA bytes."""
    ship = craft()
    beams = [(project(turn(m)), project(add(turn(m), mul(NOSE, 11.0)))) for m in MUZZLES]
    tail, plume = project(turn((0, 0, 5.4))), project(turn((0, 0, 9.6)))
    seed, stars = 7, []
    for _ in range(46):
        vals = []
        for _ in range(3):
            seed = (seed * 1103515245 + 12345) % 2 ** 31
            vals.append(seed / 2 ** 31)
        stars.append((110 + vals[0] * 804, 110 + vals[1] * 804, 1.5 + vals[2] ** 3 * 4.5))
    rows = []
    for y in range(SIZE):
        row = bytearray()
        for x in range(SIZE):
            p = (x + 0.5, y + 0.5)
            edge = corner_distance(*p, 412.0, 186.0)  # Apple's grid: 824 of 1024 pixels
            alpha = max(0.0, min(1.0, 0.5 - edge))
            if alpha == 0.0:
                row += b"\0\0\0\0"
                continue
            # A night sky with the strategy screen's sunburst behind the craft.
            dx, dy = p[0] - CENTRE[0], p[1] - CENTRE[1]
            far = min(1.0, math.hypot(dx, dy) / 640.0)
            ray = max(-1.0, min(1.0, 14.0 * math.sin(12.0 * math.atan2(dy, dx) + 0.6))) * 0.5 + 0.5
            glow = (1.0 - far) ** 1.5
            c = [0.035 + 0.10 * glow + 0.030 * ray, 0.045 + 0.13 * glow + 0.038 * ray, 0.13 + 0.34 * glow + 0.085 * ray]
            for sx, sy, r in stars:
                d = math.hypot(p[0] - sx, p[1] - sy)
                if d < r + 1:
                    c = [k + 0.8 * min(1.0, r + 1 - d) for k in c]
            t, d = along(p, tail, plume)
            wide = 34.0 * (1.0 - t) + 2.0
            f = math.exp(-(d / wide) ** 2) * (1.0 - t) ** 0.6
            c = [c[0] + 1.5 * f, c[1] + 0.85 * f * (1.1 - t), c[2] + 0.35 * f * (1.0 - t)]
            # The craft over it, each pixel the mean of FINE x FINE.
            seen, over = 0, [0.0, 0.0, 0.0]
            for j in range(FINE):
                for i in range(FINE):
                    hit = ship.get((y * FINE + j) * SIZE * FINE + x * FINE + i)
                    if hit:
                        seen += 1
                        over = [k + min(1.0, max(0.0, v)) for k, v in zip(over, hit[1])]
            cover = seen / FINE ** 2
            c = [min(1.0, k) * (1.0 - cover) + v / FINE ** 2 for k, v in zip(c, over)]
            # The rays last: they are light, and add up.
            for a, b in beams:
                t, d = along(p, a, b)
                core, halo = math.exp(-(d / 9.0) ** 2), math.exp(-(d / 34.0) ** 2)
                flash = math.exp(-(math.hypot(p[0] - a[0], p[1] - a[1]) / 40.0) ** 2)
                c = [c[0] + 1.0 * core + 0.10 * halo + 0.7 * flash, c[1] + 1.2 * core + 0.62 * halo + 0.9 * flash,
                     c[2] + 1.0 * core + 0.50 * halo + 0.8 * flash]
            # A brass rim.
            rim = max(0.0, min(1.0, 7.5 - abs(edge + 13.0)))
            if rim:
                light = 0.75 + 0.35 * (1.0 - (p[0] + p[1]) / (2 * SIZE))
                c = [k * (1 - rim) + g * light * rim for k, g in zip(c, (0.95, 0.72, 0.28))]
            row += bytes(int(max(0.0, min(1.0, k)) * 255 + 0.5) for k in c) + bytes([int(alpha * 255 + 0.5)])
        rows.append(bytes(row))
    return rows


def smaller(rows, size):
    """The picture at `size` pixels (a divisor of its own), averaged with the transparency."""
    n, out = len(rows) // size, []
    for y in range(size):
        row = bytearray()
        for x in range(size):
            total = [0, 0, 0, 0]
            for r in rows[y * n:(y + 1) * n]:
                for i in range(x * n * 4, (x + 1) * n * 4, 4):
                    a = r[i + 3]
                    total = [total[0] + r[i] * a, total[1] + r[i + 1] * a, total[2] + r[i + 2] * a, total[3] + a]
            a = total[3]
            row += bytes([*(round(k / a) if a else 0 for k in total[:3]), round(a / (n * n))])
        out.append(bytes(row))
    return out


def png(rows):
    """An RGBA PNG."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", len(rows), len(rows), 8, 6, 0, 0, 0)
    body = zlib.compress(b"".join(b"\0" + r for r in rows), 9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", body) + chunk(b"IEND", b"")


def icns(pictures):
    """The macOS icon file: a header, then for each size a four-letter type, a length and a PNG."""
    types = [(b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256),
             (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)]
    body = b"".join(kind + struct.pack(">I", len(pictures[n]) + 8) + pictures[n] for kind, n in types)
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def main():
    rows = paint()
    if len(sys.argv) > 1:
        open(sys.argv[1], "wb").write(png(rows))
        return
    os.makedirs(OUT, exist_ok=True)
    sizes = {SIZE: rows}
    for n in (512, 256, 128, 64, 32, 16):
        sizes[n] = smaller(sizes[n * 2], n)
    pictures = {n: png(r) for n, r in sizes.items()}
    for name, data in (("icon.png", pictures[SIZE]), ("icon.icns", icns(pictures)),
                       ("icon.rgba", b"".join(b"".join(sizes[n]) for n in (16, 32, 64)))):
        with open(os.path.join(OUT, name), "wb") as f:
            f.write(data)
        print(f"{name}: {len(data)} bytes")


if __name__ == "__main__":
    main()
