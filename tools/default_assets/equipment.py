"""The Guard's equipment and station modules, as the Archive and the laboratory show them.

None of these is an object in a battle: each is only a model set (`rules/equipment.yaml`)
that an encyclopaedia entry or a research topic names with `shows:`. So they need no hit
points, no damage paint and no debris. They are built from the same closed primitives as
the ships (`common.py`, and the rocket parts of `models.py`) and pass the same validator.

Guns and rockets point along -Z, like the craft that carry them. Station modules stand
upright on +Y with a round deck under them: the emplacements that a station already
mounts are built lying down, to be fixed to
a hull, and `stood` turns a copy of one up.
"""
import math
import os

from common import (Face, Model, PACK, Part, add, box, cylinder_between, frame_from_z, lathe, mul, norm, prism, rot_x, rot_y, scale_m,
                    signed_volume, sphere, torus, validate_model, write_model, IDENTITY)
from models import (DOMINION, GUARD, STATION, VISITOR, bell, dome, ellipsoid, fin, guard_turret, horizontal, ogive,
                    upright)

# The triangle budget. One of these is drawn alone, so it may be finer than a fighter.
SHOWPIECE = 3000

# Flat colours beside the Guard's own, for the glow of each weapon.
GEAR = dict(GUARD, steel=((0.62, 0.65, 0.70), None), heat=((1.0, 0.45, 0.10), None), ion=((0.35, 0.60, 1.0), None),
            magnet=((0.80, 0.45, 1.0), None), death=((0.55, 1.0, 0.25), None), yellow=((0.95, 0.78, 0.15), None),
            alloy=((0.52, 0.46, 0.72), None), white=((0.95, 0.95, 0.97), None))
PLACE = dict(STATION, steel=((0.55, 0.58, 0.62), None), crystal=((0.35, 1.0, 0.75), None),
             yellow=((0.95, 0.78, 0.15), None))


# ---------------------------------------------------------------------------------------
# Ray guns
# ---------------------------------------------------------------------------------------

def ray_gun(name, body, glow, fins, length_, tip_r=0.34, coils=0):
    """A wing gun: a fat powder-flask body, a barrel with `fins` cooling discs (or `coils`
    wire rings) and the emitter ball at the muzzle, all hung from a mounting shoe."""
    m = Model(name, GEAR, SHOWPIECE)
    prof = [(2.6, 0.0, "chrome"), (2.5, 0.35, "chrome"), (2.2, 0.62, "chrome"), (2.0, 0.66, body), (1.2, 0.92, body),
            (0.2, 0.98, body), (-0.6, 0.80, "chrome"), (-0.75, 0.80, "chrome"), (-0.9, 0.52, body), (-1.2, 0.34, "steel")]
    m.add(lathe("body", prof, body, 20))
    m.add(torus("belt", 0.98, 0.07, "chrome", 24, 5).transformed(IDENTITY, (0, 0, 0.5)))
    muzzle = -1.2 - length_
    m.add(cylinder_between("barrel", (0, 0, -1.0), (0, 0, muzzle), 0.2, "steel", 12))
    for k in range(fins):  # the discs shrink toward the muzzle
        z = -1.35 - k * (length_ - 0.5) / fins
        r = 0.72 - 0.34 * k / max(fins - 1, 1)
        m.add(cylinder_between("cooling", (0, 0, z), (0, 0, z - 0.1), r, "chrome", 18))
    for k in range(coils):
        z = -1.4 - k * (length_ - 0.6) / coils
        m.add(torus("coil", 0.42, 0.10, glow if k % 2 else "chrome", 18, 6).transformed(IDENTITY, (0, 0, z)))
    m.add(cylinder_between("collar", (0, 0, muzzle + 0.15), (0, 0, muzzle - 0.12), 0.3, "chrome", 12))
    m.add(sphere("emitter", tip_r, glow, 14, 8).transformed(IDENTITY, (0, 0, muzzle - 0.1 - tip_r * 0.7)))
    m.add(box("shoe", -0.18, 0.18, 0.7, 1.45, -0.3, 1.5, "steel"))
    m.add(box("rail", -0.42, 0.42, 1.4, 1.6, -0.7, 1.9, "red"))
    for z in (-0.3, 1.5):
        m.add(cylinder_between("bolt", (0, 1.6, z), (0, 1.72, z), 0.14, "chrome", 8))
    return m


def item_blaster():
    """The standard gun: a red body and four cooling discs."""
    return ray_gun("item_blaster", "red", "teal", 4, 2.6)


def item_heat_ray():
    """Short and broad, with many discs to carry the heat off."""
    return ray_gun("item_heat_ray", "cream", "heat", 6, 2.4, 0.42)


def item_ion_ray():
    """Long and slim-barrelled, wound with charging coils."""
    return ray_gun("item_ion_ray", "teal", "ion", 0, 3.8, 0.30, coils=6)


def item_magnet_ray():
    """The barrel ends between the red poles of a horseshoe magnet."""
    m = ray_gun("item_magnet_ray", "steel", "magnet", 2, 1.7, 0.36)
    for sx in (-1, 1):
        m.add(cylinder_between("yoke", (sx * 0.2, 0, -2.0), (sx * 0.95, 0, -2.5), 0.2, "red", 10))
        m.add(sphere("knee", 0.21, "red", 10, 6).transformed(IDENTITY, (sx * 0.95, 0, -2.5)))
        m.add(cylinder_between("pole", (sx * 0.95, 0, -2.5), (sx * 0.95, 0, -4.0), 0.2, "red", 10))
        m.add(cylinder_between("pole_tip", (sx * 0.95, 0, -4.0), (sx * 0.95, 0, -4.5), 0.21, "chrome", 10))
    return m


def item_disintegrator():
    """The Dominion's weapon in a Guard housing: a dish behind three prongs."""
    m = ray_gun("item_disintegrator", "dark", "death", 0, 2.6, 0.40, coils=3)
    dish = [(-2.7, 0.0, "chrome"), (-2.7, 0.3, "chrome"), (-3.3, 1.05, "chrome"), (-3.38, 1.0, "death"), (-2.85, 0.0, "death")]
    m.add(lathe("dish", dish, "chrome", 20, crease=30))
    for a in (0, 120, 240):
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        m.add(cylinder_between("prong", add(mul(d, 0.9), (0, 0, -3.2)), add(mul(d, 0.35), (0, 0, -5.0)), 0.09, "chrome", 6,
                               radius_b=0.03))
    return m


# ---------------------------------------------------------------------------------------
# Rockets and the listening probe
# ---------------------------------------------------------------------------------------

def rocket(name, r, z_nose, z_tail, nose, body, fins, fin_mat="red"):
    """A missile: nose cone, tube with two bands, tail fins and a bell."""
    m = Model(name, GEAR, SHOWPIECE)
    base = z_nose + r * 3.2
    prof = ogive(z_nose, base, r, 6, nose)
    prof += [(base + 0.12, r, "chrome"), (base + 0.3, r, body), (z_tail - 1.3, r, "chrome"), (z_tail - 1.1, r, body),
             (z_tail, r * 0.72, body)]
    m.add(lathe("tube", prof, body, 20))
    m.add(bell("bell", z_tail - 0.05, r * 1.1, r * 0.42, r * 0.7))
    for k in range(fins):
        a = 360.0 / fins * k + 180.0 / fins
        m.add(fin(f"fin{k}", a, [(r * 0.7, z_tail - 1.7), (r * 0.7, z_tail - 0.1), (r * 2.4, z_tail + 0.5),
                                 (r * 2.4, z_tail - 0.3)], fin_mat, 0.12, 0.05))
    return m


def item_paralyzer_ray():
    """The saucers' small gun: a bulb behind three rings, all in their colours."""
    return ray_gun("item_paralyzer_ray", "alloy", "magnet", 0, 1.8, 0.38, coils=3)


def item_death_ray():
    """The raiders' heavy gun: long, dark and wound with green."""
    m = ray_gun("item_death_ray", "dark", "death", 3, 3.4, 0.46, coils=5)
    for a in (60, 180, 300):
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        m.add(cylinder_between("rail", add(mul(d, 0.85), (0, 0, 0.6)), add(mul(d, 0.5), (0, 0, -3.8)), 0.1, "alloy", 6))
    return m


def item_saucer_screen():
    """A saucer's shield generator: a flat drum with a glowing ring round it and a lamp on top."""
    m = Model("item_saucer_screen", GEAR, SHOWPIECE)
    drum = [(0.0, 1.5, "dark"), (0.2, 2.0, "alloy"), (0.7, 2.2, "alloy"), (1.2, 2.0, "chrome"), (1.5, 1.2, "alloy"), (1.8, 0.0, "alloy")]
    m.add(upright(lathe("drum", drum, "alloy", 28)))
    m.add(upright(torus("ring", 2.7, 0.14, "magnet", 32, 6), 0.75))
    for k in range(4):
        d = horizontal(45 + 90 * k)
        m.add(cylinder_between("spoke", add(mul(d, 1.9), (0, 0.75, 0)), add(mul(d, 2.7), (0, 0.75, 0)), 0.1, "chrome", 6))
    m.add(sphere("lamp", 0.5, "magnet", 14, 8).transformed(IDENTITY, (0, 1.95, 0)))
    return m


def item_seeker():
    """Slim, with a glass eye in the nose and small steering fins ahead."""
    m = rocket("item_seeker", 0.42, -3.6, 2.8, "cream", "cream", 4)
    m.add(sphere("eye", 0.2, "teal", 12, 6).transformed(IDENTITY, (0, 0, -3.55)))
    for k in range(4):
        m.add(fin(f"canard{k}", 45 + 90 * k, [(0.36, -1.9), (0.36, -1.2), (0.85, -1.1), (0.85, -1.4)], "red", 0.08, 0.04))
    return m


def item_atomic_torpedo():
    """Fat and blunt, banded in warning yellow."""
    m = rocket("item_atomic_torpedo", 0.95, -3.4, 3.0, "red", "steel", 4)
    for z in (-0.1, 0.5, 1.1):
        m.add(torus("band", 0.93, 0.08, "yellow", 24, 5).transformed(scale_m(1, 1, 2.2), (0, 0, z)))
    m.add(cylinder_between("fuse", (0, 0, -3.3), (0, 0, -4.0), 0.07, "chrome", 6))
    return m


def item_cluster_rocket():
    """A carrier rocket with six small ones round its shoulders."""
    m = rocket("item_cluster_rocket", 0.55, -3.2, 2.8, "chrome", "teal", 3)
    for k in range(6):
        a = math.radians(60 * k)
        c = (math.sin(a) * 0.86, math.cos(a) * 0.86, 0)
        prof = ogive(-1.9, -1.2, 0.27, 4, "red") + [(0.7, 0.27, "cream"), (0.9, 0.18, "cream")]
        m.add(lathe("bomblet", prof, "cream", 10).transformed(IDENTITY, c))
    for z in (-0.8, 0.4):
        m.add(torus("strap", 1.14, 0.06, "chrome", 24, 5).transformed(IDENTITY, (0, 0, z)))
    return m


def item_watch_hound():
    """The Sky-Eye's big brother: a waisted body, two listening dishes and a ring aerial."""
    m = Model("item_watch_hound", GEAR, SHOWPIECE)
    m.add(sphere("body", 1.1, "cream", 18, 10))
    m.add(torus("belt", 1.1, 0.12, "red", 28, 6))
    m.add(torus("aerial", 2.0, 0.07, "chrome", 36, 5))
    for k in range(4):
        a = math.radians(45 + 90 * k)
        d = (math.sin(a), math.cos(a), 0)
        m.add(cylinder_between("stay", mul(d, 1.0), mul(d, 2.0), 0.05, "chrome", 5))
    dish = [(0.0, 0.0, "chrome"), (0.1, 0.4, "chrome"), (0.65, 1.25, "chrome"), (0.70, 1.2, "teal"), (0.18, 0.0, "teal")]
    for s in (-1, 1):
        m.add(cylinder_between("neck", (0, 0, s * 1.0), (0, 0, s * 1.6), 0.14, "steel", 8))
        m.add(lathe("dish", dish, "chrome", 20, crease=30).transformed(frame_from_z((0, 0, s)), (0, 0, s * 1.5)))
        m.add(cylinder_between("feed", (0, 0, s * 1.6), (0, 0, s * 2.5), 0.05, "chrome", 5))
        m.add(sphere("feed_tip", 0.13, "red", 8, 4).transformed(IDENTITY, (0, 0, s * 2.5)))
    return m


# ---------------------------------------------------------------------------------------
# Shields, plates and the captured cell (upright)
# ---------------------------------------------------------------------------------------

def item_deflector_screen():
    """A shield projector: a squat drum, three glass valves and a curved grid."""
    m = Model("item_deflector_screen", GEAR, SHOWPIECE)
    drum = [(0.0, 1.7, "chrome"), (0.15, 1.7, "red"), (0.7, 1.55, "chrome"), (0.85, 1.3, "cream"), (1.0, 1.2, "cream")]
    m.add(upright(lathe("drum", drum, "red", 24)))
    for k in range(3):
        d = horizontal(120 * k)
        c = mul(d, 0.75)
        m.add(cylinder_between("socket", add(c, (0, 0.95, 0)), add(c, (0, 1.25, 0)), 0.3, "dark", 12))
        m.add(ellipsoid("valve", add(c, (0, 1.75, 0)), (0.3, 0.62, 0.3), "glass", 12, 8))
    m.add(cylinder_between("mast", (0, 0.9, 0), (0, 3.4, 0), 0.1, "chrome", 8))
    for k in range(4):  # rings widening upward: the charged grid
        m.add(upright(torus("grid", 0.45 + 0.28 * k, 0.05, "teal", 28, 5), 2.6 + 0.3 * k))
    for k in range(4):
        d = horizontal(45 + 90 * k)
        m.add(cylinder_between("rib", add(mul(d, 0.1), (0, 2.45, 0)), add(mul(d, 1.29), (0, 3.5, 0)), 0.04, "chrome", 5))
    return m


def item_force_field():
    """A glowing globe between two horned pylons."""
    m = Model("item_force_field", GEAR, SHOWPIECE)
    drum = [(0.0, 1.9, "chrome"), (0.2, 1.9, "teal"), (0.6, 1.7, "chrome"), (0.75, 1.1, "dark"), (0.9, 0.9, "dark")]
    m.add(upright(lathe("drum", drum, "teal", 24)))
    m.add(sphere("globe", 0.95, "ion", 20, 12).transformed(IDENTITY, (0, 2.3, 0)))
    m.add(torus("hoop", 1.25, 0.07, "chrome", 32, 6).transformed(IDENTITY, (0, 2.3, 0)))
    m.add(upright(torus("hoop", 1.25, 0.07, "chrome", 32, 6), 2.3))
    for s in (-1, 1):
        m.add(cylinder_between("pylon", (s * 1.5, 0.4, 0), (s * 1.75, 2.6, 0), 0.22, "red", 10, radius_b=0.14))
        m.add(cylinder_between("horn", (s * 1.75, 2.6, 0), (s * 1.0, 3.6, 0), 0.14, "chrome", 10, radius_b=0.04))
        m.add(sphere("joint", 0.17, "chrome", 10, 6).transformed(IDENTITY, (s * 1.75, 2.6, 0)))
    return m


def plates(name, mat, rivet, edge, materials=GEAR):
    """Three curved hull plates, stepped one behind the other, with their rivets."""
    m = Model(name, materials, SHOWPIECE)
    for k in range(3):
        z, y, x = 0.9 * (k - 1), 0.5 * k, 0.45 * (k - 1)
        w, h = 1.7, 1.3
        outline = [(-w, -h + 0.3), (-w + 0.3, -h), (w - 0.3, -h), (w, -h + 0.3), (w, h - 0.3), (w - 0.3, h), (-w + 0.3, h),
                   (-w, h - 0.3)]
        m.add(prism("plate", outline, 0.22, mat, origin=(x, y, z), side_mat=edge))
        for px in (-1.3, -0.45, 0.45, 1.3):
            for py in (-0.98, 0.98):
                for s in (-1, 1):
                    m.add(cylinder_between("rivet", (x + px, y + py, z + s * 0.1), (x + px, y + py, z + s * 0.19), 0.1, rivet, 8))
    return m


def item_steel_plating():
    return plates("item_steel_plating", "steel", "chrome", "dark")


def item_saucer_alloy():
    return plates("item_saucer_alloy", "alloy", "death", "chrome")


def item_power_cell():
    """The Dominion's cell: a glowing core caged between two black caps."""
    m = Model("item_power_cell", dict(DOMINION, brass=((0.80, 0.62, 0.32), None)), SHOWPIECE)
    m.add(cylinder_between("core", (0, -1.3, 0), (0, 1.3, 0), 0.55, "glow", 16))
    for s in (-1, 1):
        cap = [(1.2, 1.0, "violet"), (1.45, 1.05, "violet"), (1.6, 0.95, "black"), (2.0, 0.55, "black"), (2.1, 0.0, "black")]
        m.add(upright(lathe("cap", cap, "black", 16)).transformed(scale_m(1, s, 1)))
        m.add(cylinder_between("contact", (0, s * 2.0, 0), (0, s * 2.5, 0), 0.16, "brass", 8))
    for k in range(6):
        d = mul(horizontal(60 * k), 0.85)
        m.add(cylinder_between("bar", add(d, (0, -1.3, 0)), add(d, (0, 1.3, 0)), 0.08, "chrome", 6))
    m.add(upright(torus("band", 0.86, 0.07, "violet", 24, 5)))
    m.parts = [p.transformed(rot_z(38)) for p in m.parts]  # it leans, as if just set down
    return m


def item_saucer_wreck():
    """A heap of torn saucer plate with a dead lamp among it."""
    m = Model("item_saucer_wreck", dict(DOMINION, alloy=GEAR["alloy"]), SHOWPIECE)
    # Jagged pieces: (outline, tilt, turn, where).
    shards = [([(-2.2, -0.9), (-0.3, -1.3), (1.9, -0.7), (1.2, 0.2), (2.0, 0.9), (0.1, 0.7), (-1.5, 1.2)], 80, 0, (0, -1.0, 0)),
              ([(-1.4, -0.8), (0.9, -1.0), (1.5, 0.1), (0.4, 0.5), (0.7, 1.4), (-1.0, 0.8)], 35, 40, (-0.7, 0.0, -0.4)),
              ([(-1.0, -0.6), (1.3, -0.5), (0.6, 0.2), (0.9, 1.1), (-0.8, 0.9)], -30, 120, (1.0, -0.2, 0.5))]
    for outline, tilt, turn, at in shards:
        plate = prism("shard", outline, 0.16, "alloy", side_mat="black")
        m.add(plate.transformed(rot_x(tilt)).transformed(rot_y(turn), at))
    m.add(sphere("lamp", 0.42, "glow", 14, 8).transformed(IDENTITY, (0.3, -0.45, 1.3)))
    m.add(upright(torus("rim", 0.5, 0.1, "chrome", 18, 5), y=-0.55).transformed(IDENTITY, (0.3, 0, 1.3)))
    return m


def item_hum_engine():
    """A saucer's motor: a shallow black drum, open at the top, with a half ball of green light
    on its floor. The Guard wears its rings round the outside of a rocket; here they
    sit one above another along the drum's own axis, and go right through its wall."""
    m = Model("item_hum_engine", DOMINION, SHOWPIECE)
    # The drum's wall and floor in one closed cross-section: up the outside, down the inside.
    wall = [(-0.75, 0.0, "black"), (-0.75, 2.2, "black"), (0.45, 2.2, "black"), (0.45, 2.02, "black"),
            (-0.55, 2.02, "black"), (-0.55, 0.0, "black")]
    m.add(upright(lathe("drum", wall, "black", 32)))
    m.add(upright(dome("light", -0.5, 1.3, 1.3, "glow", 28, 7)))
    m.add(upright(torus("seat", 1.34, 0.09, "chrome", 32, 5), y=-0.5))
    for k in range(4):
        m.add(upright(torus("ring", 2.11, 0.15, "chrome", 32, 6).transformed(scale_m(1, 1, 0.4)), y=-0.57 + 0.29 * k))
    # Three brackets, where the saucer's hull held it.
    for k in range(3):
        d = horizontal(120 * k + 20)
        m.add(cylinder_between("bracket", mul(d, 2.1), mul(d, 2.6), 0.13, "violet", 8))
        m.add(cylinder_between("bolt", add(mul(d, 2.6), (0, -0.16, 0)), add(mul(d, 2.6), (0, 0.16, 0)), 0.15, "chrome", 8))
    return m


def item_dominion_cape():
    """A Dominion cape on a tailor's stand: black, with a violet lining, folds and a high collar."""
    m = Model("item_dominion_cape", dict(DOMINION, gold=((0.86, 0.68, 0.25), None)), SHOWPIECE)

    def folded(part, bottom, top, count, depth):
        """The same part with folds that are deepest at the hem and gone at the shoulders."""
        def move(p):
            low = min(max((top - p[1]) / (top - bottom), 0.0), 1.0)
            k = 1 + depth * low * math.cos(count * math.atan2(p[0], p[2]))
            return (p[0] * k, p[1], p[2] * k)
        # (Without normals of their own the faces are shaded flat, which suits cloth in folds.)
        def shown(f):
            """The cape hangs open at the front (-Z), where its lining shows between two gold hems."""
            x, z = sum(p[0] for p in f.pts), sum(p[2] for p in f.pts)
            off = abs(math.degrees(math.atan2(x, -z)))
            return "violet" if off < 15 else "gold" if off < 21 else f.mat
        return Part(part.name, [Face(shown(f), [move(p) for p in f.pts]) for f in part.faces], part.closed)

    cloth = [(-2.5, 0.0, "violet"), (-2.35, 1.5, "violet"), (-2.5, 1.62, "gold"), (-2.38, 1.63, "black"), (-1.2, 1.28, "black"),
             (0.2, 1.05, "black"), (1.1, 0.98, "black"), (1.5, 0.72, "black"), (1.75, 0.34, "black"), (1.8, 0.0, "black")]
    m.add(folded(upright(lathe("cloth", cloth, "black", 60)), -2.5, 1.1, 10, 0.09))
    # The collar stands open like a cup, lined; the clasp holds it at the throat.
    collar = [(1.6, 0.0, "black"), (1.6, 0.42, "black"), (2.45, 0.86, "gold"), (2.5, 0.8, "violet"), (1.75, 0.34, "violet"), (1.75, 0.0, "violet")]
    m.add(upright(lathe("collar", collar, "black", 28)))
    for x in (-0.26, 0.26):
        m.add(sphere("clasp", 0.13, "gold", 12, 6).transformed(IDENTITY, (x, 1.52, -0.72)))
    m.add(cylinder_between("chain", (-0.26, 1.5, -0.76), (0.26, 1.5, -0.76), 0.04, "gold", 6))
    # The stand: a knob for a head, a pole and a round base.
    m.add(cylinder_between("neck", (0, 1.7, 0), (0, 2.1, 0), 0.12, "chrome", 10))
    m.add(sphere("knob", 0.3, "chrome", 16, 8).transformed(IDENTITY, (0, 2.25, 0)))
    m.add(cylinder_between("pole", (0, -3.0, 0), (0, -2.4, 0), 0.1, "chrome", 8))
    m.add(cylinder_between("base", (0, -3.2, 0), (0, -2.95, 0), 2.5, "chrome", 32, radius_b=2.35))
    # Turned so that the open front faces the reader when the page opens.
    m.parts = [p.transformed(rot_y(160)) for p in m.parts]
    return m


def chart_regent():
    """Regent Vexor, as the Dominion's own manual shows him: a hat, a coat, a cape, gloves and
    boots, and nobody in them. The monocle hangs where the face would be."""
    m = Model("chart_regent", dict(DOMINION, gold=((0.86, 0.68, 0.25), None), glass=((0.75, 1.0, 0.70), None),
                                   satin=((0.50, 0.12, 0.62), None), cloth=((0.10, 0.09, 0.14), None)), 5600)

    def flat(part, k=0.72):
        """A person is not as deep as he is wide."""
        return part.transformed(scale_m(1, 1, k))

    # Boots, a little apart, with the toes forward (-Z).
    for s in (-1, 1):
        m.add(upright(lathe("boot", [(-9.0, 0.62, "chrome"), (-8.85, 0.62, "black"), (-7.6, 0.5, "black"), (-5.0, 0.62, "gold"),
                                     (-4.9, 0.62, "black")], "black", 14)).transformed(IDENTITY, (s * 0.8, 0, 0)))
        m.add(ellipsoid("toe", (s * 0.8, -8.72, -0.62), (0.52, 0.3, 0.95), "black", 12, 6))
    # The coat: a full skirt with a gold hem, a sash, a broad chest.
    coat = [(-6.4, 2.5, "gold"), (-6.15, 2.48, "cloth"), (-3.0, 1.75, "cloth"), (-0.6, 1.22, "satin"), (0.1, 1.2, "cloth"), (2.0, 1.66, "cloth"),
            (3.6, 1.95, "cloth"), (4.3, 1.6, "cloth"), (4.6, 0.95, "cloth")]
    m.add(flat(upright(lathe("coat", coat, "cloth", 32))))
    # Two rows of four buttons: an admiral has nine.
    for y, r in ((3.3, 1.9), (2.4, 1.74), (1.5, 1.53), (0.6, 1.33)):
        for s in (-1, 1):
            x = s * 0.5
            m.add(sphere("button", 0.13, "gold", 8, 5).transformed(IDENTITY, (x, y, -0.72 * math.sqrt(r * r - x * x) - 0.03)))
    # Shoulder plates, each large enough to dine from.
    for s in (-1, 1):
        plate = [(0.0, 0.0, "gold"), (0.0, 1.05, "gold"), (0.16, 1.0, "violet"), (0.34, 0.0, "violet")]
        m.add(upright(lathe("plate", plate, "gold", 20)).transformed(rot_x(0), (s * 2.05, 4.1, 0)))
    # One hand on the hip, one raised: the glove is about to say something.
    def sleeve(points, hand):
        for a, b, r0, r1 in points:
            m.add(cylinder_between("sleeve", a, b, r0, "cloth", 12, radius_b=r1))
            m.add(sphere("elbow", r1, "cloth", 12, 6).transformed(IDENTITY, b))
        a, b, _, r1 = points[-1]
        d = norm((b[0] - a[0], b[1] - a[1], b[2] - a[2]))
        m.add(cylinder_between("cuff", b, add(b, mul(d, 0.55)), r1 + 0.14, "gold", 14, radius_b=r1 + 0.24))
        m.add(ellipsoid("glove", add(b, mul(d, 0.95)), (0.36, 0.42, 0.3), "chrome", 12, 6))
        for f in hand:
            root = add(b, mul(d, 1.1))
            m.add(cylinder_between("finger", root, add(root, f), 0.11, "chrome", 6, radius_b=0.08))
    sleeve([((-2.0, 3.8, 0), (-3.9, 1.6, 0.3), 0.66, 0.5), ((-3.9, 1.6, 0.3), (-2.1, 0.35, -0.5), 0.5, 0.4)], [])
    sleeve([((2.0, 3.8, 0), (3.5, 1.9, -0.5), 0.66, 0.5), ((3.5, 1.9, -0.5), (4.3, 4.2, -1.3), 0.5, 0.4)],
           [(0.0, 1.05, -0.12), (-0.28, 0.35, -0.3), (0.24, 0.4, -0.25), (-0.42, 0.12, -0.05)])
    # The collar, the highest in use: an open cup, lined, with nothing in it.
    collar = [(4.4, 0.0, "cloth"), (4.4, 0.98, "cloth"), (6.2, 1.55, "gold"), (6.26, 1.44, "satin"), (4.7, 0.8, "dark"), (4.7, 0.0, "dark")]
    m.add(flat(upright(lathe("collar", collar, "cloth", 28)), 0.9))

    # The cape: a sheet round the back from arm to arm, in folds that deepen towards the floor.
    levels, steps = [(4.45, 1.5), (3.9, 2.5), (1.5, 3.0), (-2.0, 3.6), (-5.5, 4.2), (-8.9, 4.9)], 44

    def at(i, k, inner):
        y, r = levels[i]
        a = math.radians(62 + 236 * k / steps)
        low = (levels[0][0] - y) / (levels[0][0] - levels[-1][0])
        r = r * (1 + 0.07 * low * math.cos(11 * (a - math.pi))) - (0.12 if inner else 0.0)
        return (r * math.sin(a), y, -0.8 * r * math.cos(a) + 0.35)
    faces, last = [], len(levels) - 1
    for i in range(last):
        for k in range(steps):
            hem = "gold" if k in (0, steps - 1) else "cloth"
            faces.append(Face(hem, [at(i, k, False), at(i + 1, k, False), at(i + 1, k + 1, False), at(i, k + 1, False)]))
            faces.append(Face("satin", [at(i, k + 1, True), at(i + 1, k + 1, True), at(i + 1, k, True), at(i, k, True)]))
        faces.append(Face("gold", [at(i, 0, True), at(i + 1, 0, True), at(i + 1, 0, False), at(i, 0, False)]))
        faces.append(Face("gold", [at(i, steps, False), at(i + 1, steps, False), at(i + 1, steps, True), at(i, steps, True)]))
    for k in range(steps):
        faces.append(Face("cloth", [at(0, k, False), at(0, k + 1, False), at(0, k + 1, True), at(0, k, True)]))
        faces.append(Face("gold", [at(last, k, True), at(last, k + 1, True), at(last, k + 1, False), at(last, k, False)]))
    cape = Part("cape", faces)
    if signed_volume(cape) < 0:
        cape = Part("cape", [f.reversed() for f in faces])
    m.add(cape)

    # The monocle, and the cord that it does not seem to need.
    eye = (0.55, 7.15, -1.25)
    m.add(torus("rim", 0.52, 0.09, "gold", 28, 8).transformed(IDENTITY, eye))
    m.add(lathe("lens", [(-0.08, 0.0), (-0.03, 0.46), (0.03, 0.46), (0.08, 0.0)], "glass", 24).transformed(IDENTITY, eye))
    cord = [add(eye, (0.5, -0.15, 0)), (1.5, 6.2, -1.45), (1.75, 4.9, -1.5), (1.4, 3.6, -1.45), (0.75, 2.9, -1.35)]
    for a, b in zip(cord, cord[1:]):
        m.add(cylinder_between("cord", a, b, 0.05, "gold", 6))
    # The hat keeps its place above it.
    hat = [(8.1, 1.28, "gold"), (8.35, 1.3, "cloth"), (10.3, 1.5, "gold"), (10.45, 1.5, "cloth"), (10.6, 1.2, "cloth")]
    m.add(flat(upright(lathe("hat", hat, "cloth", 28)), 0.9))
    m.add(lathe("badge", [(-0.06, 0.0), (-0.06, 0.45), (0.06, 0.45), (0.06, 0.0)], "glow", 20).transformed(IDENTITY, (0, 9.3, -1.3)))
    m.add(torus("badge_rim", 0.48, 0.07, "gold", 20, 6).transformed(IDENTITY, (0, 9.3, -1.3)))
    m.parts = [p.transformed(rot_y(160)) for p in m.parts]
    return m


def item_robot_brain():
    """A steel skullcap full of valves, on its socket."""
    m = Model("item_robot_brain", GEAR, SHOWPIECE)
    m.add(cylinder_between("socket", (0, -1.4, 0), (0, -0.7, 0), 0.7, "chrome", 16, radius_b=1.2))
    m.add(cylinder_between("tray", (0, -0.7, 0), (0, -0.3, 0), 1.5, "steel", 24))
    for ring, n, h in ((1.1, 9, 0.6), (0.55, 5, 0.95), (0.0, 1, 1.25)):
        for k in range(n):
            d = mul(horizontal(360 * k / n), ring)
            m.add(cylinder_between("valve", (d[0], -0.3, d[2]), (d[0], h - 0.15, d[2]), 0.18, "heat", 8))
            m.add(sphere("tip", 0.18, "chrome", 8, 5).transformed(IDENTITY, (d[0], h, d[2])))
    m.add(upright(torus("rim", 1.5, 0.12, "red", 28, 5), y=-0.3))
    return m


def item_rocket_motor():
    """A motor on the bench: fuel ball, chamber wound with pipe, and a wide chrome bell."""
    m = Model("item_rocket_motor", GEAR, SHOWPIECE)
    m.add(sphere("tank", 0.95, "cream", 20, 12).transformed(IDENTITY, (0, 0, -1.9)))
    m.add(torus("belt", 0.95, 0.08, "red", 24, 5).transformed(IDENTITY, (0, 0, -1.9)))
    chamber = [(1.0, 0.0, "steel"), (0.95, 0.5, "steel"), (0.4, 0.72, "steel"), (-0.6, 0.72, "steel"),
               (-1.0, 0.5, "steel"), (-1.05, 0.0, "steel")]
    m.add(lathe("chamber", chamber, "steel", 18))
    for k in range(4):
        m.add(torus("pipe", 0.76, 0.09, "chrome", 20, 6).transformed(IDENTITY, (0, 0, -0.45 + 0.28 * k)))
    # The bell is a closed cone with the fire just inside its mouth.
    cone = [(2.9, 0.0, "heat"), (2.9, 1.12, "heat"), (2.95, 1.25, "chrome"), (2.7, 1.2, "chrome"), (1.9, 0.8, "chrome"),
            (1.2, 0.42, "chrome"), (0.8, 0.36, "chrome"), (0.75, 0.0, "chrome")]
    m.add(lathe("bell", cone, "chrome", 24))
    for k in range(3):  # feed pipes from the tank round to the throat
        d = mul(horizontal(120 * k), 1.0)
        side = (d[0] * 0.95, d[2] * 0.95)
        m.add(cylinder_between("feed", (side[0], side[1], -1.7), (side[0], side[1], 0.7), 0.09, "red", 8))
    return m


def item_cosmium_motor():
    """Two slim motors side by side, fed from one glowing ball of cosmium between them."""
    m = Model("item_cosmium_motor", GEAR, SHOWPIECE)
    m.add(sphere("cosmium", 0.95, "ion", 18, 10).transformed(IDENTITY, (0, 0.35, -1.5)))
    m.add(upright(torus("cage", 1.02, 0.1, "chrome", 24, 5), y=0.35).transformed(IDENTITY, (0, 0, -1.5)))
    m.add(torus("cage", 1.02, 0.1, "chrome", 24, 5).transformed(IDENTITY, (0, 0.35, -1.5)))
    bell = [(2.6, 0.0, "heat"), (2.6, 0.72, "heat"), (2.65, 0.82, "chrome"), (2.35, 0.78, "chrome"),
            (1.6, 0.46, "chrome"), (1.1, 0.3, "chrome"), (1.05, 0.0, "chrome")]
    chamber = [(1.2, 0.0, "yellow"), (1.15, 0.36, "yellow"), (0.7, 0.52, "yellow"), (-0.9, 0.52, "yellow"),
               (-1.4, 0.3, "yellow"), (-1.5, 0.0, "yellow")]
    for s in (-1, 1):
        at = (s * 1.05, -0.35, 0)
        m.add(lathe("chamber", chamber, "yellow", 16).transformed(IDENTITY, at))
        m.add(lathe("bell", bell, "chrome", 20).transformed(IDENTITY, at))
        m.add(torus("belt", 0.55, 0.09, "red", 18, 5).transformed(IDENTITY, at))
        m.add(cylinder_between("feed", (s * 0.6, 0.3, -1.1), (s * 1.05, 0.0, -0.3), 0.13, "chrome", 8))
    return m


def item_hum_drive():
    """Our own copy of the saucers' motor: a humming ring round a rocket's chamber, on a sledge."""
    m = Model("item_hum_drive", GEAR, SHOWPIECE)
    m.add(torus("ring", 1.55, 0.34, "steel", 32, 8))
    m.add(torus("glow", 1.55, 0.4, "ion", 32, 4))
    core = [(2.5, 0.0, "heat"), (2.5, 0.85, "heat"), (2.55, 0.95, "chrome"), (1.5, 0.45, "chrome"),
            (1.2, 0.62, "cream"), (-1.4, 0.62, "cream"), (-2.2, 0.0, "cream")]
    m.add(lathe("core", core, "cream", 20))
    for k in range(4):
        d = horizontal(90 * k + 45)
        out = (d[0], d[2], 0)
        m.add(cylinder_between("spoke", mul(out, 0.5), mul(out, 1.45), 0.13, "red", 8))
        m.add(sphere("cell", 0.3, "death", 10, 6).transformed(IDENTITY, mul(out, 1.95)))
    return m


def item_ray_emitter():
    """A ray emitter: a glowing crystal in a wire coil, between two sockets with pins."""
    m = Model("item_ray_emitter", GEAR, SHOWPIECE)
    m.add(cylinder_between("crystal", (0, -1.2, 0), (0, 1.2, 0), 0.38, "ion", 6))
    for k in range(7):
        m.add(upright(torus("coil", 0.66, 0.1, "yellow", 24, 6), y=-0.96 + 0.32 * k))
    for s in (-1, 1):
        m.add(cylinder_between("socket", (0, s * 1.2, 0), (0, s * 1.9, 0), 0.8, "steel", 18, radius_b=0.6))
        for k in range(3):
            d = mul(horizontal(120 * k), 0.3)
            m.add(cylinder_between("pin", (d[0], s * 1.8, d[2]), (d[0], s * 2.4, d[2]), 0.08, "chrome", 6))
    m.parts = [p.transformed(rot_z(30)) for p in m.parts]
    return m


def item_hull_plating():
    """A stack of hull plates on two sleepers, the top one with its rivets showing."""
    m = Model("item_hull_plating", GEAR, SHOWPIECE)
    for x in (-1.3, 1.3):
        m.add(box("sleeper", x - 0.2, x + 0.2, -1.3, -0.95, -1.5, 1.5, "red"))
    for k in range(5):
        shift = 0.12 * (k % 2)
        m.add(box("plate", -2.2 + shift, 2.2 + shift, -0.95 + 0.3 * k, -0.73 + 0.3 * k, -1.4, 1.4, "steel" if k % 2 else "chrome"))
    for x in (-1.9, -0.6, 0.6, 1.9):
        for z in (-1.15, 1.15):
            m.add(sphere("rivet", 0.12, "yellow", 8, 5).transformed(IDENTITY, (x, 0.48, z)))
    return m


def ingots(name, mat, top):
    """A pile of cast bars, three below and two across them, with one more on top."""
    m = Model(name, GEAR, SHOWPIECE)
    for x in (-1.3, 0.0, 1.3):
        m.add(box("bar", x - 0.5, x + 0.5, -1.1, -0.45, -1.8, 1.8, mat))
    for z in (-0.85, 0.85):
        m.add(box("bar", -1.8, 1.8, -0.43, 0.22, z - 0.5, z + 0.5, mat))
    m.add(box("bar", -0.5, 0.5, 0.24, 0.89, -1.6, 1.6, top))
    return m


def item_iron():
    return ingots("item_iron", "steel", "chrome")


def item_gold():
    return ingots("item_gold", "yellow", "yellow")


def item_dilithium():
    """Three glowing six-sided crystals growing out of a piece of rock."""
    m = Model("item_dilithium", GEAR, SHOWPIECE)
    m.add(sphere("rock", 1.3, "steel", 7, 4).transformed(IDENTITY, (0, -1.4, 0)))
    for tip, r in (((0.0, 2.1, 0.0), 0.5), ((-1.5, 1.1, 0.5), 0.36), ((1.4, 0.7, -0.6), 0.32)):
        m.add(cylinder_between("crystal", (tip[0] * 0.2, -1.2, tip[2] * 0.2), tip, r, "ion", 6, radius_b=r * 0.35))
    return m


def item_void_drive():
    """The cosmium-115 drive: a small grey ingot held by three claws inside two crossed rings."""
    m = Model("item_void_drive", GEAR, SHOWPIECE)
    m.add(torus("ring", 2.1, 0.2, "chrome", 40, 8))
    m.add(upright(torus("ring", 1.75, 0.16, "ion", 36, 8)))
    m.add(sphere("ingot", 0.55, "steel", 14, 8))
    for k in range(3):
        d = horizontal(120 * k)
        out = (d[0], d[2], 0)
        m.add(cylinder_between("claw", mul(out, 2.1), mul(out, 0.6), 0.2, "red", 8, radius_b=0.07))
        m.add(sphere("lamp", 0.26, "ion", 10, 6).transformed(IDENTITY, mul(out, 2.4)))
    m.add(cylinder_between("mount", (0, -2.2, 0), (0, -3.0, 0), 0.5, "steel", 12, radius_b=1.1))
    return m


# ---------------------------------------------------------------------------------------
# A chart of the lanes
# ---------------------------------------------------------------------------------------

def chart_hyperspace_lanes():
    """A table model of the lanes: five stars, the glowing ways between them, a rocket on one."""
    m = Model("chart_hyperspace_lanes", GEAR, SHOWPIECE)
    stars = [((0, 0, 0), 0.62, "yellow"), ((-3.0, 1.1, 0.8), 0.45, "heat"), ((2.9, 1.5, -0.6), 0.5, "cream"),
             ((-1.7, -1.8, -1.2), 0.4, "heat"), ((2.2, -1.6, 1.4), 0.45, "ion")]
    for at, r, mat in stars:
        m.add(sphere("star", r, mat, 14, 8).transformed(IDENTITY, at))
    for a, b in ((0, 1), (0, 2), (0, 3), (0, 4), (2, 4), (1, 3)):
        p, q = stars[a][0], stars[b][0]
        way = tuple(q[i] - p[i] for i in range(3))
        turn = frame_from_z(norm(way))
        m.add(cylinder_between("lane", p, q, 0.07, "teal", 8))
        for k in range(3):  # hoops along it, as if space were a pipe there
            m.add(torus("hoop", 0.26, 0.04, "chrome", 12, 3).transformed(turn, add(p, mul(way, 0.32 + k * 0.18))))
    # The rocket, larger than life, on its way to the white star.
    p, way = stars[0][0], norm(stars[2][0])
    body = [(-0.75, 0.0, "red"), (-0.35, 0.15, "red"), (0.1, 0.19, "cream"), (0.5, 0.12, "chrome"), (0.55, 0.0, "heat")]
    m.add(lathe("rocket", body, "cream", 12).transformed(frame_from_z(mul(way, -1)), add(p, mul(way, 1.9))))
    return m


def chart_gateway():
    """The hyperspace gate: a great braced ring, a station on its rim, and a freighter going in."""
    m = Model("chart_gateway", GEAR, SHOWPIECE)
    m.add(torus("ring", 2.7, 0.24, "chrome", 40, 6))
    m.add(torus("coil", 2.42, 0.07, "teal", 40, 3))
    m.add(torus("coil", 1.9, 0.035, "ion", 36, 3).transformed(IDENTITY, (0, 0, 0.12)))
    m.add(torus("coil", 1.3, 0.03, "ion", 28, 3).transformed(IDENTITY, (0, 0, 0.28)))
    m.add(torus("coil", 0.7, 0.025, "ion", 20, 3).transformed(IDENTITY, (0, 0, 0.44)))
    for k in range(12):  # field coils round the rim, a lamp on each
        d = (math.sin(math.radians(30 * k)), math.cos(math.radians(30 * k)), 0)
        m.add(cylinder_between("coil_house", mul(d, 2.3), mul(d, 3.15), 0.27, "red", 10, radius_b=0.2))
        m.add(sphere("lamp", 0.13, "yellow", 6, 4).transformed(IDENTITY, mul(d, 3.25)))
    # The station hangs under the ring: a round house, its deck and its mast.
    m.add(ellipsoid("house", (0, -3.5, 0), (0.85, 0.5, 0.85), "cream", 18, 10))
    m.add(cylinder_between("deck", (0, -3.42, 0), (0, -3.58, 0), 1.2, "chrome", 28))
    m.add(cylinder_between("mast", (0, -3.9, 0), (0, -4.7, 0), 0.06, "chrome", 8, radius_b=0.02))
    # A freighter that has come out through it, well clear of the ring from wherever one looks.
    body = [(-0.95, 0.0, "red"), (-0.5, 0.17, "red"), (0.2, 0.21, "cream"), (0.62, 0.13, "chrome"), (0.68, 0.0, "heat")]
    m.add(lathe("freighter", body, "cream", 14).transformed(IDENTITY, (0, 0, -5.2)))
    return m


def item_energy_focuser():
    """The Guard's energy focuser on its stand-alone test frame: three white rings on four red
    fins round a tapering core that glows inside."""
    m = Model("item_energy_focuser", GEAR, SHOWPIECE)
    core = [(-2.6, 0.0, "chrome"), (-2.4, 0.5, "chrome"), (-1.6, 0.95, "cream"), (0.6, 0.85, "cream"),
            (1.9, 0.45, "chrome"), (2.1, 0.42, "chrome"), (2.1, 0.3, "ion"), (1.7, 0.0, "ion")]
    m.add(lathe("core", core, "cream", 28))
    for k in range(4):
        a = math.radians(45 + 90 * k)
        outline = [(0.7, -2.0), (0.9, -2.0), (2.7, 0.2), (2.7, 0.6), (0.5, 1.9), (0.35, 1.9)]
        m.add(prism("fin", outline, [0.26, 0.26, 0.1, 0.1, 0.26, 0.26], "red", origin=(0, 0, 0),
                    s_axis=(math.sin(a), math.cos(a), 0.0), t_axis=(0.0, 0.0, 1.0)))
    for at, z in ((1.55, -0.9), (2.15, 0.3), (1.45, 1.15)):
        m.add(torus("ring", at, 0.1, "white", 44, 6).transformed(scale_m(1, 1, 2.2), (0, 0, z)))
    return m


def item_plasma_lance():
    """A gun without a barrel: three dark prongs that hold a violet spark between them."""
    m = Model("item_plasma_lance", VISITOR, SHOWPIECE)
    m.add(ellipsoid("body", (0, 0, 1.6), (0.75, 0.75, 1.7), "pearl", 24, 14))
    for k in range(3):
        d = (math.sin(math.radians(120 * k)), math.cos(math.radians(120 * k)), 0)
        a, b, c = add(mul(d, 0.6), (0, 0, 0.6)), add(mul(d, 1.05), (0, 0, -1.2)), add(mul(d, 0.42), (0, 0, -2.9))
        m.add(cylinder_between("prong", a, b, 0.24, "rim", 10, radius_b=0.2))
        m.add(sphere("knuckle", 0.24, "trim", 10, 6).transformed(IDENTITY, b))
        m.add(cylinder_between("prong", b, c, 0.18, "rim", 10, radius_b=0.05))
    m.add(sphere("spark", 0.48, "violet", 16, 10).transformed(IDENTITY, (0, 0, -1.7)))
    m.add(torus("ring", 0.8, 0.08, "lamp", 28, 5).transformed(IDENTITY, (0, 0, 1.0)))
    return m


def item_still_field():
    """The visitors' shield: a pale ball that hangs in a ring and touches nothing."""
    m = Model("item_still_field", VISITOR, SHOWPIECE)
    m.add(sphere("ball", 1.1, "pearl", 26, 16))
    m.add(torus("ring", 2.1, 0.16, "rim", 40, 6))
    m.add(torus("ring", 1.65, 0.07, "violet", 40, 5).transformed(rot_x(55)))
    for k in range(6):
        d = (math.sin(math.radians(60 * k)), math.cos(math.radians(60 * k)), 0)
        m.add(sphere("lamp", 0.17, "lamp", 10, 6).transformed(IDENTITY, mul(d, 2.1)))
    return m


def item_visitor_skin():
    return plates("item_visitor_skin", "pearl", "violet", "rim", VISITOR)


def chart_ruins():
    """What the surveyors photograph: a ring of leaning stones, a stair to nowhere, a cracked eye."""
    m = Model("chart_ruins", dict(VISITOR, stone=((0.50, 0.47, 0.42), None), dust=((0.34, 0.28, 0.23), None)), SHOWPIECE)
    m.add(upright(lathe("ground", [(-0.7, 0.0, "dust"), (-0.6, 4.4, "dust"), (-0.1, 4.8, "dust"), (0.05, 4.4, "dust"),
                                   (0.1, 0.0, "dust")], "dust", 36)))
    for k, (h, lean) in enumerate(((3.6, 4), (3.2, -6), (1.3, 3), (3.4, 8), (2.2, -5), (3.7, 2), (0.8, 0), (3.0, -9))):
        a = 45 * k
        d = horizontal(a)
        stone = box("stone", -0.45, 0.45, -0.3, h, -0.28, 0.28, "stone").transformed(rot_x(lean))
        m.add(stone.transformed(rot_y(-a), mul(d, 3.4)))
        if h > 3:  # the carved line down its face, that still shines a little
            mark = box("mark", -0.06, 0.06, 0.7, h - 0.6, -0.33, -0.26, "violet").transformed(rot_x(lean))
            m.add(mark.transformed(rot_y(-a), mul(d, 3.4)))
    for k in range(4):
        w = 1.7 - 0.38 * k
        m.add(box("stair", -w, w, 0.0 + 0.4 * k, 0.45 + 0.4 * k, -w, w, "stone"))
    m.add(sphere("eye", 0.75, "rim", 20, 12).transformed(IDENTITY, (0, 2.3, 0)))
    m.add(torus("lid", 0.8, 0.09, "violet", 28, 5).transformed(rot_x(20), (0, 2.3, 0)))
    return m


# ---------------------------------------------------------------------------------------
# Station modules (upright, on a round deck)
# ---------------------------------------------------------------------------------------

def deck(m, r):
    """The round plate every module stands on, with a red edge and rim lights."""
    m.add(upright(lathe("deck", [(-0.9, r * 0.8, "steel"), (-0.5, r, "red"), (-0.1, r, "chrome"), (0.0, r * 0.97, "steel")],
                        "steel", 32)))
    for k in range(12):
        m.add(sphere("lamp", r * 0.022, "lights", 6, 4).transformed(IDENTITY, add(mul(horizontal(30 * k + 15), r), (0, -0.3, 0))))
    return m


def module(name, r):
    return deck(Model(name, PLACE, SHOWPIECE), r)


def tower(m, name, x, z, profile, mat="hull", segments=20):
    """An upright turned shape standing at (x, z); `hull` bands carry the station's paint."""
    m.add(upright(lathe(name, profile, mat, segments, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2), 0.0, x, z))


def rot_z(deg):
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return ((c, -s, 0), (s, c, 0), (0, 0, 1))


def centred(m):
    """Moves a model so that the middle of its bounds is the origin, which the views look at."""
    lo, hi = m.bounds()
    m.parts = [p.transformed(IDENTITY, mul(add(lo, hi), -0.5)) for p in m.parts]
    return m


def stood(name, source, lift=0.0):
    """An upright copy of an emplacement that is built facing out along -Z."""
    m = Model(name, source.materials, SHOWPIECE)
    for p in source.parts:
        m.add(p.transformed(rot_x(90), (0, lift, 0)))
    return m


def module_hangar():
    """A half-round shed with its doors open and a rocket on the sill."""
    m = module("module_hangar", 8.0)
    arch = [(3.9 * math.cos(math.pi * k / 12), 3.9 * math.sin(math.pi * k / 12)) for k in range(13)]
    inner = [(3.4 * math.cos(math.pi * k / 12), 3.4 * math.sin(math.pi * k / 12)) for k in range(13)]
    # The shell is one bent plate (an arch outline, closed along the inside), 8 m deep.
    m.add(prism("shell", arch + inner[::-1], 8.0, "cream", origin=(0, 0, 1.0)))
    m.add(prism("back", inner, 0.4, "red", origin=(0, 0, 4.6)))
    for z in (-2.9, 1.0, 4.9):
        rib = [(4.15 * math.cos(math.pi * k / 12), 4.15 * math.sin(math.pi * k / 12)) for k in range(13)]
        edge = [(3.85 * math.cos(math.pi * k / 12), 3.85 * math.sin(math.pi * k / 12)) for k in range(13)]
        m.add(prism("rib", rib + edge[::-1], 0.35, "chrome", origin=(0, 0, z)))
    body = ogive(-6.4, -3.6, 0.85, 5, "chrome") + [(0.5, 0.95, "red"), (0.9, 0.9, "teal"), (2.6, 0.5, "teal")]
    m.add(lathe("rocket", body, "teal", 16).transformed(IDENTITY, (0, 1.4, 0)))
    for a in (0, 120, 240):
        m.add(fin("fin", a, [(0.5, 0.9), (0.5, 2.6), (1.7, 3.2), (1.7, 2.2)], "red", 0.16, 0.06).transformed(IDENTITY, (0, 1.4, 0)))
    m.add(box("cradle", -0.7, 0.7, 0.0, 0.7, -3.4, 1.4, "steel"))
    return m


def module_quarters():
    """A stack of three round cabins with lit portholes under a dome."""
    m = module("module_quarters", 6.5)
    prof = []
    for k in range(3):
        y, r = 2.0 * k, 4.4 - 0.5 * k
        prof += [(y, r, "hull"), (y + 1.6, r, "chrome"), (y + 1.75, r + 0.2, "red"), (y + 1.95, r + 0.2, "chrome")]
    prof.append((6.0, 3.3, "chrome"))
    tower(m, "cabins", 0, 0, prof, segments=24)
    m.add(upright(dome("dome", 6.0, 3.0, 1.7, "glass", 20, 5)))
    m.add(cylinder_between("mast", (0, 7.5, 0), (0, 9.6, 0), 0.1, "chrome", 6))
    m.add(sphere("mast_light", 0.25, "red", 8, 5).transformed(IDENTITY, (0, 9.7, 0)))
    for k in range(3):
        for i in range(10):
            d = horizontal(36 * i + 18 * (k % 2))
            r = 4.4 - 0.5 * k
            c = add(mul(d, r - 0.05), (0, 2.0 * k + 0.85, 0))
            m.add(cylinder_between("porthole", c, add(c, mul(d, 0.16)), 0.34, "lights", 10))
    return m


def module_radar():
    """The station's dish, tipped back to watch the sky."""
    m = module("module_radar", 6.0)
    tower(m, "drum", 0, 0, [(0.0, 2.6, "chrome"), (0.4, 2.6, "red"), (1.4, 2.2, "hull"), (2.4, 1.6, "chrome"), (2.7, 1.0, "chrome")])
    m.add(cylinder_between("mast", (0, 2.5, 0), (0, 4.4, 0), 0.45, "chrome", 10))
    aim = norm((0, 0.75, -1.0))
    dish = [(0.0, 0.0, "cream"), (0.05, 1.0, "cream"), (0.9, 3.0, "cream"), (2.0, 4.4, "chrome"), (2.1, 4.3, "teal"),
            (1.05, 2.9, "teal"), (0.3, 1.0, "teal"), (0.25, 0.0, "teal")]
    hub = (0, 4.6, 0)
    m.add(lathe("dish", dish, "cream", 26, crease=30).transformed(frame_from_z(aim), hub))
    m.add(cylinder_between("feed", hub, add(hub, mul(aim, 3.4)), 0.1, "chrome", 6))
    m.add(sphere("feed_tip", 0.35, "red", 10, 6).transformed(IDENTITY, add(hub, mul(aim, 3.5))))
    return m


def module_deep_radar():
    """A far bigger dish pointing straight up from a lattice tower."""
    m = module("module_deep_radar", 7.0)
    tower(m, "house", 0, 0, [(0.0, 3.0, "chrome"), (0.3, 3.0, "hull"), (1.6, 2.7, "red"), (1.9, 2.4, "red")])
    top = 6.2
    for k in range(4):
        d, e = horizontal(45 + 90 * k), horizontal(135 + 90 * k)
        m.add(cylinder_between("leg", add(mul(d, 2.3), (0, 1.8, 0)), add(mul(d, 0.9), (0, top, 0)), 0.16, "chrome", 6))
        m.add(cylinder_between("brace", add(mul(d, 2.2), (0, 2.1, 0)), add(mul(e, 1.6), (0, 4.0, 0)), 0.09, "steel", 5))
        m.add(cylinder_between("brace", add(mul(d, 1.6), (0, 4.0, 0)), add(mul(e, 0.95), (0, top - 0.1, 0)), 0.09, "steel", 5))
    dish = [(0.0, 0.0, "cream"), (0.0, 1.2, "cream"), (0.9, 4.0, "cream"), (2.6, 6.8, "chrome"), (2.75, 6.7, "teal"),
            (1.1, 3.9, "teal"), (0.25, 1.1, "teal"), (0.2, 0.0, "teal")]
    m.add(upright(lathe("dish", dish, "cream", 32, crease=30), top))
    for k in range(3):
        d = horizontal(120 * k)
        m.add(cylinder_between("stay", add(mul(d, 5.2), (0, top + 1.8, 0)), (0, top + 5.2, 0), 0.08, "chrome", 5))
    m.add(ellipsoid("ear", (0, top + 5.2, 0), (0.5, 0.7, 0.5), "red", 12, 8))
    return m


def module_laboratory():
    """A glass dome with an orrery of rings inside and two flasks of light beside it."""
    m = module("module_laboratory", 6.5)
    tower(m, "house", 0, 0, [(0.0, 3.8, "chrome"), (0.3, 3.8, "hull"), (2.2, 3.8, "chrome"), (2.5, 3.6, "red"), (2.8, 3.3, "red")])
    m.add(upright(dome("dome", 2.8, 2.6, 2.4, "glass", 22, 6)))
    m.add(cylinder_between("spire", (0, 5.0, 0), (0, 8.4, 0), 0.16, "chrome", 8, radius_b=0.05))
    for k in range(3):
        m.add(upright(torus("ring", 1.2 - 0.3 * k, 0.09, "red" if k % 2 else "teal", 24, 6), 6.0 + 0.7 * k))
    m.add(sphere("spark", 0.3, "teal", 10, 6).transformed(IDENTITY, (0, 8.5, 0)))
    for s in (-1, 1):
        x = s * 4.9
        m.add(cylinder_between("stand", (x, 0, 0), (x, 0.8, 0), 0.7, "dark", 12))
        m.add(cylinder_between("flask", (x, 0.8, 0), (x, 2.8, 0), 0.5, "crystal", 14))
        m.add(upright(dome("flask_cap", 2.8, 0.6, 0.6, "chrome", 14, 4), 0.0, x))
        m.add(cylinder_between("pipe", (x, 2.2, 0), (s * 3.6, 2.2, 0), 0.14, "chrome", 6))
    return m


def module_workshop():
    """A saw-toothed factory roof, a chimney and a crane over the yard."""
    m = module("module_workshop", 7.0)
    m.add(box("hall", -4.0, 2.4, 0.0, 2.6, -2.6, 2.6, "hull", uv_scale=1 / 8))
    for k in range(3):  # each roof tooth has its steep side glazed
        x = -4.0 + 2.13 * k
        m.add(prism("tooth", [(x, 2.6), (x + 2.13, 2.6), (x + 0.1, 4.0)], 5.2, "red"))
        m.add(prism("skylight", [(x - 0.06, 2.75), (x + 0.02, 2.75), (x + 0.08, 3.85), (x, 3.85)], 4.6, "lights"))
    tower(m, "chimney", 1.5, -1.6, [(2.5, 0.6, "cream"), (6.6, 0.42, "red"), (7.0, 0.5, "red"), (7.2, 0.5, "dark")], "cream", 14)
    m.add(box("door", -1.6, 0.4, 0.0, 1.9, -2.75, -2.55, "teal"))
    m.add(cylinder_between("crane_post", (4.2, 0, 0.8), (4.2, 5.4, 0.8), 0.24, "yellow", 8))
    m.add(cylinder_between("crane_arm", (4.6, 5.2, 1.4), (4.0, 5.2, -4.0), 0.18, "yellow", 8))
    m.add(cylinder_between("crane_stay", (4.2, 5.4, 0.8), (4.05, 5.25, -3.2), 0.06, "chrome", 5))
    m.add(cylinder_between("cable", (4.05, 5.2, -3.6), (4.05, 2.2, -3.6), 0.05, "dark", 5))
    m.add(box("load", 3.35, 4.75, 1.0, 2.2, -4.3, -2.9, "steel"))
    return m


def module_shipyard():
    """A half-plated hull in a cradle between two gantries."""
    m = module("module_shipyard", 9.0)
    for z in (-3.6, 0.0, 3.6):
        for s in (-1, 1):
            m.add(cylinder_between("post", (s * 3.6, 0, z), (s * 3.6, 6.4, z), 0.22, "yellow", 8))
        m.add(box("beam", -4.0, 4.0, 6.3, 6.8, z - 0.25, z + 0.25, "yellow"))
        m.add(box("cradle", -1.6, 1.6, 0.0, 1.5, z - 0.3, z + 0.3, "steel"))
    for s in (-1, 1):
        m.add(box("rail", s * 3.6 - 0.2, s * 3.6 + 0.2, 6.8, 7.1, -5.4, 5.4, "red"))
    c = (0, 3.1, 0)
    # The finished nose, then bare ribs on a keel where the plates are still to come.
    m.add(lathe("nose", ogive(-7.0, -3.4, 1.8, 6, "chrome") + [(-0.6, 1.9, "teal"), (-0.4, 1.9, "teal")], "teal", 20)
          .transformed(IDENTITY, c))
    for k in range(5):
        r = 1.85 - 0.12 * k
        m.add(torus("rib", r, 0.1, "steel", 24, 5).transformed(IDENTITY, add(c, (0, 0, 0.5 + 1.1 * k))))
    for a in (45, 135, 225, 315):
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        m.add(cylinder_between("stringer", add(c, add(mul(d, 1.85), (0, 0, -0.5))), add(c, add(mul(d, 1.37), (0, 0, 4.9))), 0.08,
                               "chrome", 5))
    m.add(cylinder_between("cable", (0, 6.3, 0), (0, 4.9, 0), 0.06, "dark", 5))
    return m


def module_cosmium_refinery():
    """Raw crystal in a hopper, two columns and a ball tank, all piped together."""
    m = module("module_cosmium_refinery", 7.0)
    for x, h in ((-3.4, 7.0), (-1.2, 5.4)):
        tower(m, "column", x, 1.6, [(0.0, 0.95, "chrome"), (0.3, 0.85, "cream"), (h * 0.5, 0.85, "red"), (h * 0.5 + 0.3, 0.85, "cream"),
                                    (h, 0.85, "chrome"), (h + 0.6, 0.35, "chrome"), (h + 0.7, 0.0, "chrome")], "cream", 16)
        m.add(cylinder_between("pipe", (x, h * 0.8, 1.6), (3.0, h * 0.8 - 1.2, 1.4), 0.14, "chrome", 6))
    m.add(sphere("tank", 1.9, "teal", 20, 12).transformed(IDENTITY, (3.0, 2.9, 1.4)))
    m.add(upright(torus("tank_belt", 1.92, 0.12, "chrome", 28, 5), 2.9, 3.0, 1.4))
    for k in range(4):
        d = mul(horizontal(45 + 90 * k), 1.5)
        m.add(cylinder_between("tank_leg", add(d, (3.0, 0, 1.4)), add(mul(d, 0.95), (3.0, 2.2, 1.4)), 0.14, "steel", 6))
    tower(m, "hopper", 0, -3.0, [(0.0, 0.8, "steel"), (0.9, 0.8, "red"), (2.3, 2.0, "chrome"), (2.5, 2.0, "dark"), (2.5, 0.0, "dark")], "red", 18)
    for x, z, h, lean in ((0, -3.0, 2.3, 0.1), (0.8, -2.6, 1.6, 0.5), (-0.7, -2.5, 1.7, -0.5), (0.4, -3.8, 1.4, 0.3), (-0.6, -3.7, 1.5, -0.3)):
        a, b = (x, 2.3, z), (x + lean, 2.5 + h, z)
        mid = add(mul(a, 0.35), mul(b, 0.65))
        m.add(cylinder_between("crystal", a, mid, 0.32, "crystal", 6, radius_b=0.38, smooth=False))
        m.add(cylinder_between("crystal_tip", mid, b, 0.38, "crystal", 6, radius_b=0.0, smooth=False))
    return m


def module_ray_battery():
    return stood("module_ray_battery", guard_turret())


def module_mind_scanner():
    """A chair under a great helmet, between two humming coils, with the needle's drum beside it."""
    m = module("module_mind_scanner", 6.5)
    tower(m, "dais", 0, 0, [(0.0, 3.4, "chrome"), (0.3, 3.4, "hull"), (0.8, 3.2, "chrome"), (0.9, 0.0, "chrome")], segments=18)
    m.add(box("seat", -0.9, 0.9, 0.9, 1.7, -1.0, 0.9, "red"))
    m.add(box("back", -0.9, 0.9, 1.7, 4.0, 0.9, 1.4, "red"))
    for s in (-1, 1):
        m.add(box("arm", s * 1.15 - 0.22, s * 1.15 + 0.22, 0.9, 2.5, -1.0, 0.9, "steel"))
        x = s * 4.6
        tower(m, "coil_foot", x, 0, [(0.0, 1.2, "chrome"), (0.5, 1.0, "red"), (0.9, 0.4, "red"), (0.95, 0.0, "red")], segments=12)
        m.add(cylinder_between("mast", (x, 0.8, 0), (x, 6.2, 0), 0.22, "chrome", 10))
        for k in range(3):
            m.add(upright(torus("coil", 0.75 - 0.08 * k, 0.12, "teal" if k % 2 else "chrome", 12, 4), 2.0 + 1.3 * k, x))
        m.add(sphere("ball", 0.6, "crystal", 10, 6).transformed(IDENTITY, (x, 6.6, 0)))
        m.add(cylinder_between("beam", (x, 6.2, 0), (s * 1.0, 5.6, 0), 0.1, "steel", 6))
    m.add(upright(dome("helmet", 4.6, 1.5, 1.5, "crystal", 16, 5)))
    m.add(upright(torus("brim", 1.5, 0.16, "chrome", 16, 5), 4.6))
    m.add(cylinder_between("drum", (-1.4, 1.6, -4.4), (1.4, 1.6, -4.4), 0.8, "cream", 18))
    for s in (-1, 1):
        m.add(box("trestle", s * 1.7 - 0.15, s * 1.7 + 0.15, 0.0, 2.6, -5.0, -3.8, "steel"))
    return m


def module_brig():
    """A squat block with six barred windows, a red door, a lamp on a mast and a fence round it."""
    m = module("module_brig", 6.5)
    m.add(box("block", -3.4, 3.4, 0.0, 3.4, -1.6, 3.0, "hull"))
    m.add(box("cornice", -3.7, 3.7, 3.4, 3.9, -1.9, 3.3, "chrome"))
    m.add(box("roof", -2.6, 2.6, 3.9, 4.5, -0.9, 2.4, "steel"))
    for k in range(6):
        x = -2.9 + 1.16 * k
        if k in (2, 3):
            continue  # (the door is there)
        m.add(box("window", x - 0.4, x + 0.4, 1.5, 2.6, -1.75, -1.6, "crystal"))
        for b in range(3):
            m.add(cylinder_between("bar", (x - 0.25 + 0.25 * b, 1.4, -1.85), (x - 0.25 + 0.25 * b, 2.7, -1.85), 0.05, "steel", 6))
    m.add(box("door", -0.8, 0.8, 0.0, 2.2, -1.85, -1.55, "red"))
    m.add(box("step", -1.1, 1.1, 0.0, 0.25, -2.7, -1.6, "steel"))
    posts = [(5.0 * math.cos(math.tau * k / 14 + 0.22), 5.0 * math.sin(math.tau * k / 14 + 0.22)) for k in range(14)]
    for k, (x, z) in enumerate(posts):
        m.add(cylinder_between("post", (x, 0.0, z), (x, 1.9, z), 0.1, "steel", 6))
        x2, z2 = posts[(k + 1) % 14]
        for y in (0.7, 1.7):
            m.add(cylinder_between("wire", (x, y, z), (x2, y, z2), 0.05, "chrome", 5))
    m.add(cylinder_between("mast", (2.4, 4.4, 1.6), (2.4, 7.2, 1.6), 0.15, "chrome", 8))
    m.add(sphere("lamp", 0.6, "yellow", 10, 6).transformed(IDENTITY, (2.4, 7.4, 1.6)))
    return m


def module_supply_depot():
    """The store drum with crates and a clerk's hut on the deck beside it."""
    m = module("module_supply_depot", 7.0)
    tower(m, "drum", -1.6, 1.0, [(0.0, 3.4, "chrome"), (0.4, 3.4, "hull"), (2.4, 3.4, "chrome"), (2.8, 3.4, "hull"), (4.8, 3.4, "red"),
                                (5.4, 2.6, "red"), (6.0, 0.8, "chrome"), (6.2, 0.0, "chrome")], segments=24)
    for x0, y0, z0, s, mat in ((2.6, 0, -2.6, 1.7, "yellow"), (4.0, 0, 0.0, 1.5, "teal"), (2.7, 1.7, -2.5, 1.3, "red"),
                               (0.2, 0, -4.8, 1.6, "teal"), (2.4, 0, -4.6, 1.2, "cream")):
        m.add(box("crate", x0, x0 + s, y0, y0 + s, z0, z0 + s, mat))
        m.add(box("strap", x0 - 0.05, x0 + s + 0.05, y0 + s * 0.42, y0 + s * 0.58, z0 - 0.05, z0 + s + 0.05, "steel"))
    m.add(box("door", -2.6, -0.8, 0.0, 2.0, -2.5, -2.0, "steel"))
    return m


def mounted(name, source, size=1.3):
    """A module as it stands on a station: laid down, its deck on the hull and its top out along
    -Z, and a little larger, for a station is seen from far off."""
    m = Model(name, source.materials, SHOWPIECE)
    lay = rot_x(-90)
    for p in source.parts:
        m.add(p.transformed(scale_m(size, size, size)).transformed(lay))
    return m


def base_hangar():
    """The hangar on the end of an arm: a long half-round shed, its back to the pod and its open
    doors outward, with a rocket on the way out."""
    m = Model("hangar", PLACE, SHOWPIECE)
    bend = lambda r: [(r * math.cos(math.pi * k / 14), r * math.sin(math.pi * k / 14)) for k in range(15)]
    y = -5.0  # the floor, below the middle of the pod
    m.add(prism("shell", bend(8.5) + bend(7.7)[::-1], 21.0, "cream", origin=(0, y, -8.5)))
    m.add(prism("back", bend(7.8), 1.0, "red", origin=(0, y, 1.0)))
    for z in (-18.4, -12.0, -5.6, 0.8):
        m.add(prism("rib", bend(9.0) + bend(8.4)[::-1], 0.9, "red" if z < -18 else "chrome", origin=(0, y, z)))
    m.add(box("floor", -9.0, 9.0, y - 1.2, y, -23.0, 1.5, "steel"))
    for s in (-1, 1):
        m.add(box("kerb", s * 8.2 - 0.5, s * 8.2 + 0.5, y, y + 0.5, -23.0, -19.2, "yellow"))
        for k in range(5):
            m.add(sphere("lamp", 0.42, "lights", 8, 5).transformed(IDENTITY, (s * 6.2, y + 0.2, -22.2 + 4.4 * k)))
    c = (0, y + 3.0, 0)
    body = ogive(-22.0, -16.0, 1.7, 5, "chrome") + [(-8.5, 1.9, "red"), (-7.8, 1.8, "teal"), (-4.6, 1.0, "teal")]
    m.add(lathe("rocket", body, "teal", 16).transformed(IDENTITY, c))
    for a in (0, 120, 240):
        m.add(fin("fin", a, [(1.0, -8.5), (1.0, -4.8), (3.0, -3.6), (3.0, -5.6)], "red", 0.3, 0.12).transformed(IDENTITY, c))
    m.add(box("cradle", -1.3, 1.3, y, y + 1.4, -13.5, -7.0, "steel"))
    # Built at 18 m across, and mounted half as large again: room for a flight of rockets.
    big = Model("base_hangar", m.materials, SHOWPIECE)
    for p in m.parts:
        big.add(p.transformed(scale_m(1.4, 1.4, 1.4)))
    return big


def base_battery():
    """The base's own gun: the station turret, large enough to be seen on the whole station."""
    source = guard_turret()
    m = Model("base_battery", source.materials, SHOWPIECE)
    for p in source.parts:
        m.add(p.transformed(scale_m(2.2, 2.2, 2.2)))
    return m


# What stands on a base's hull (`base_types.guard_base.view`), by the name of its model.
ON_THE_HULL = [base_hangar, base_battery] + [
    (lambda n=n, b=b: mounted(n, b()))
    for n, b in (("base_quarters", module_quarters), ("base_radar", module_radar), ("base_deep_radar", module_deep_radar),
                 ("base_laboratory", module_laboratory), ("base_workshop", module_workshop), ("base_shipyard", module_shipyard),
                 ("base_refinery", module_cosmium_refinery), ("base_depot", module_supply_depot),
                 ("base_mind_scanner", module_mind_scanner), ("base_brig", module_brig))
]


ALL = [item_paralyzer_ray, item_death_ray, item_saucer_screen, module_mind_scanner, module_brig, item_blaster, item_heat_ray, item_ion_ray, item_magnet_ray, item_disintegrator, item_seeker, item_atomic_torpedo,
       item_cluster_rocket, item_watch_hound, item_deflector_screen, item_force_field, item_steel_plating, item_saucer_alloy,
       item_power_cell, item_saucer_wreck, item_hum_engine, item_robot_brain, item_rocket_motor, chart_hyperspace_lanes, item_plasma_lance, item_still_field, item_visitor_skin,
       item_energy_focuser, chart_ruins, chart_gateway, module_hangar, module_quarters, module_radar, module_deep_radar, module_laboratory, module_workshop,
       module_shipyard, module_cosmium_refinery, module_ray_battery, module_supply_depot, item_iron, item_gold, item_dilithium, item_void_drive, item_ray_emitter, item_hull_plating,
       item_cosmium_motor, item_hum_drive, item_dominion_cape, chart_regent]


def build_all():
    """Builds, validates and writes every model; returns report rows like `models.build_all`."""
    rows = []
    # (A mounted module keeps its origin: that is where it is fixed to the hull.)
    for model in [centred(b()) for b in ALL] + [b() for b in ON_THE_HULL]:
        # Only the materials it uses go into its .mtl.
        used = {f.mat for p in model.parts for f in p.faces}
        model.materials = {k: v for k, v in model.materials.items() if k in used}
        validate_model(model)
        write_model(model, os.path.join(PACK, "models"))
        rows.append((model, 0))
    return rows
