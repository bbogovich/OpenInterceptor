"""The cockpit header pictures of the `default` campaign (our own art).

The top bar of a cockpit has two small slots and a charge bar, filled by the pictures a
cockpit's `art:` names:

* `textures/hud_warning.png`   - a missile is homing on the player (blinks in both slots);
* `textures/hud_ecm_<n>.png`   - the ECM is on: rings spreading from a point (animated);
* `textures/hud_link_<n>.png`  - 1, 2 or 3 guns firing together;
* `textures/hud_charge_<n>.png` - the beams' charge, from empty (0) to full (10).

All are 8-bit RGBA PNGs on a transparent background, standard library only.
"""
import os

from common import PACK
from silhouettes import rgba_png

GREEN = (70, 230, 110, 255)
DIM = (40, 90, 55, 255)
AMBER = (255, 190, 40, 255)
RED = (255, 70, 40, 255)
CLEAR = (0, 0, 0, 0)
# The charge bar is a large patch of light, so its colours are a little darker.
SOFT = {c: tuple(round(v * 0.72) for v in c[:3]) + (255,) for c in (GREEN, AMBER, RED)}

SLOT = 30  # the slots are square
SEGMENTS = 10  # of the charge bar


def paint(width, height, colour_at):
    """A picture from a function giving the colour of the pixel whose middle is (x, y)."""
    rows = []
    for j in range(height):
        row = bytearray()
        for i in range(width):
            row += bytes(colour_at(i + 0.5, j + 0.5))
        rows.append(row)
    return rgba_png(width, height, rows)


def warning(x, y):
    """A warning triangle with an exclamation mark cut out of it."""
    dx, down = abs(x - SLOT / 2), y - 3  # from the apex
    if not (0 <= down <= 24 and dx <= down * 0.55):
        return CLEAR
    if dx < 1.8 and (8 <= down <= 17 or 19 <= down <= 22.5):
        return CLEAR
    return RED


def waves(step):
    """Three rings round the middle; the one at `step` is bright."""
    def colour(x, y):
        r = ((x - SLOT / 2) ** 2 + (y - SLOT / 2) ** 2) ** 0.5
        if r <= 2.5:
            return AMBER
        for ring, radius in enumerate((6.0, 10.0, 14.0)):
            # Arcs to the left and right only, like a broadcast sign.
            if abs(r - radius) < 1.1 and abs(x - SLOT / 2) > abs(y - SLOT / 2):
                return AMBER if ring == step else DIM
        return CLEAR
    return colour


def guns(count):
    """`count` upright barrels side by side."""
    def colour(x, y):
        for n in range(count):
            centre = SLOT / 2 + (n - (count - 1) / 2) * 8.0
            dx = abs(x - centre)
            if (dx <= 2.0 and 8 <= y <= 27) or (0 <= y - 3 <= 5 and dx <= (y - 3) * 0.6):
                return GREEN
        return CLEAR
    return colour


def charge(lit):
    """A bar of segments, `lit` of them bright; the first ones warn in red."""
    def colour(x, y):
        segment = int(x // 10)
        if x - segment * 10 > 8:
            return CLEAR
        if segment >= lit:
            return DIM
        return SOFT[RED if segment < 2 else AMBER if segment < 4 else GREEN]
    return colour


def build_all():
    """Writes the pictures; returns rows for the build report."""
    pictures = [("hud_warning", SLOT, SLOT, warning)]
    pictures += [(f"hud_ecm_{n}", SLOT, SLOT, waves(n)) for n in range(3)]
    pictures += [(f"hud_link_{n}", SLOT, SLOT, guns(n)) for n in (1, 2, 3)]
    pictures += [(f"hud_charge_{n}", SEGMENTS * 10, 10, charge(n)) for n in range(SEGMENTS + 1)]
    for name, width, height, colour in pictures:
        with open(os.path.join(PACK, "textures", name + ".png"), "wb") as fh:
            fh.write(paint(width, height, colour))
    return []
