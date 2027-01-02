"""The ships, stations, rubble and cockpit of the `default` campaign.

Every model is assembled from the closed primitives in `common.py`:

* Rocket hulls, nose cones, exhaust bells, saucer discs, domes and tori are *lathed*
  profiles - a list of (axial position, radius) points swept around an axis. A profile
  point may switch material, which is how chrome trim bands are made.
* Fins, pylons, claws and deco plates are *prisms*: a flat outline given a thickness
  that can taper from root to tip.
* Barrels, struts, antennae and arm segments are `cylinder_between` two points.

The look is the 1950s film-serial / pulp-cover rocket: needle and cigar hulls with swept
fins and chrome bells for the Interplanetary Guard, domed saucers with rim lights and a
tin-can robot for the Umbral Dominion. Each design is original to this project.

Orientation: metres, +Y up, nose along -Z. Lathes are built around +Z, so a rocket's
profile runs from the nose (negative z) to the tail; saucers and towers are lathed the
same way and then turned upright with `Z_TO_Y` (which maps lathe +Z to world +Y and the
lathe's "top" seam, angle 0, to the nose at -Z).

Every model returned by `build_all()` is validated (closed, outward, non-degenerate,
within its triangle budget) before it is written; then it is cut into debris pieces.
"""
import math
import os
import random
import zlib

from common import (Model, Part, Face, lathe, torus, sphere, cylinder_between, prism, box, oriented_box, frame, icosphere, frame_from_z, triangulate,
                    Z_TO_Y, IDENTITY, rot_x, rot_y, rot_z, scale_m, mat_apply, add, sub, mul, dot, cross, norm, length,
                    validate_model, write_model, make_debris, signed_volume, PACK)

# ---------------------------------------------------------------------------------------
# Material tables. Kd is the diffuse colour; it multiplies the texture, so a textured
# material uses white. Untextured materials are flat colours (chrome, glass, glows).
# ---------------------------------------------------------------------------------------

CHROME = (0.86, 0.88, 0.92)
GLOW_GREEN = (0.55, 1.0, 0.25)

GUARD = {
    "hull": ((1, 1, 1), "guard_hull.png"),
    "red": ((0.82, 0.12, 0.09), None),
    "cream": ((0.96, 0.91, 0.76), None),
    "chrome": (CHROME, None),
    "teal": ((0.10, 0.70, 0.66), None),
    "glass": ((0.55, 0.88, 1.0), None),
    "dark": ((0.10, 0.10, 0.12), None),
    "exhaust": ((1.0, 0.62, 0.18), None),
}
DOMINION = {
    "hull": ((1, 1, 1), "dominion_hull.png"),
    "violet": ((0.42, 0.16, 0.62), None),
    "black": ((0.07, 0.06, 0.09), None),
    "chrome": ((0.62, 0.60, 0.70), None),
    "glow": (GLOW_GREEN, None),
    "dome": ((0.62, 1.0, 0.55), None),
    "dark": ((0.05, 0.05, 0.06), None),
}
ROBOT = dict(DOMINION, tin=((1, 1, 1), "robot_tin.png"), eye=((1.0, 0.25, 0.85), None))
SENATE = {
    "hull": ((1, 1, 1), "senate_hull.png"),
    "white": ((0.95, 0.95, 0.97), None),
    "gold": ((0.95, 0.74, 0.25), None),
    "navy": ((0.10, 0.14, 0.38), None),
    "glass": ((0.55, 0.85, 1.0), None),
    "dark": ((0.10, 0.10, 0.12), None),
    "exhaust": ((0.70, 0.85, 1.0), None),
}
CARTEL = {
    "hull": ((1, 1, 1), "cartel_hull.png"),
    "mustard": ((0.86, 0.66, 0.16), None),
    "brown": ((0.36, 0.22, 0.12), None),
    "brass": ((0.80, 0.62, 0.32), None),
    "glass": ((0.95, 0.80, 0.45), None),
    "dark": ((0.10, 0.08, 0.06), None),
    "exhaust": ((1.0, 0.55, 0.2), None),
}
PROSPECTOR = {
    "hull": ((1, 1, 1), "prospector_hull.png"),
    "orange": ((0.95, 0.45, 0.08), None),
    "grey": ((0.48, 0.50, 0.52), None),
    "steel": ((0.70, 0.72, 0.74), None),
    "glass": ((0.95, 0.85, 0.40), None),
    "dark": ((0.10, 0.10, 0.10), None),
    "exhaust": ((1.0, 0.6, 0.2), None),
}
RAIDER = {
    "hull": ((1, 1, 1), "raider_hull.png"),
    "black": ((0.08, 0.07, 0.07), None),
    "flame": ((1.0, 0.42, 0.06), None),
    "chrome": (CHROME, None),
    "glass": ((1.0, 0.55, 0.25), None),
    "dark": ((0.06, 0.05, 0.05), None),
    "exhaust": ((1.0, 0.75, 0.25), None),
}
# The visitors': metals nobody has a name for. The dark ones are greys, never black, or a craft
# would be a hole in the stars; the lamps are what one sees of it first.
VISITOR = {
    "hull": ((1, 1, 1), "visitor_dark.png"),
    "pearl": ((1, 1, 1), "visitor_pearl.png"),
    "trim": ((0.50, 0.52, 0.57), None),
    "rim": ((0.31, 0.32, 0.37), None),
    "lamp": ((1.0, 1.0, 0.94), None),
    "heart": ((1.0, 0.26, 0.20), None),
    "amber": ((1.0, 0.74, 0.30), None),
    "violet": ((0.70, 0.52, 1.0), None),
    "glass": ((0.62, 0.84, 1.0), None),
}
STATION = dict(GUARD, hull=((1, 1, 1), "guard_station.png"), lights=((1.0, 0.92, 0.55), None),
               white=((0.95, 0.95, 0.97), None))
ROCK = {
    "rock": ((1, 1, 1), "asteroid_rock.png"),
    "crystal": ((0.35, 1.0, 0.75), None),
    "metal": ((0.45, 0.45, 0.48), None),
}

# Attachment points are never drawn; the colour only makes them easy to spot in a viewer.
SLOT = {"slot": ((1.0, 0.0, 1.0), None)}
GUARD_TURRET = dict(GUARD, hull=((1, 1, 1), "guard_turret.png"))
GUARD_SHIELD = dict(GUARD, hull=((1, 1, 1), "guard_shield_generator.png"))
DOMINION_TURRET = dict(DOMINION, hull=((1, 1, 1), "dominion_turret_pod.png"))
DOMINION_SHIELD = dict(DOMINION, hull=((1, 1, 1), "dominion_shield_pod.png"))

# Triangle budgets: the validator fails a model that grows past these.
FIGHTER, CAPITAL = 2200, 6000


# ---------------------------------------------------------------------------------------
# Rocket parts
# ---------------------------------------------------------------------------------------

def ogive(z_tip, z_base, r_base, n, mat, power=0.72):
    """Profile points of a rounded nose cone from its tip (r = 0) to its base. The radius
    follows sin(t * 90 deg) ** power: a power below 1 gives the bullet-like curve of a
    pulp-cover rocket rather than a straight cone."""
    out = []
    for i in range(n + 1):
        t = i / n
        out.append((z_tip + (z_base - z_tip) * t, r_base * math.sin(t * math.pi / 2) ** power, mat))
    return out


def bell(name, z0, length_, r_throat, r_exit, segments=16, out="chrome", inner="dark", glow="exhaust"):
    """An exhaust bell opening toward +Z (the tail), as a closed solid: the outer flare,
    a lip, the inner wall running back into the bell, and a glowing disc at the bottom
    (the 'fire'). The inner wall is traversed back toward -Z, and the lathe's normal
    rule turns its normals toward the axis - out of the solid, into the bell's mouth."""
    L = length_
    prof = [(z0, r_throat, out), (z0 + 0.45 * L, r_throat * 1.12, out), (z0 + L, r_exit, out),
            (z0 + L, r_exit * 0.86, inner), (z0 + 0.4 * L, r_throat * 0.72, glow), (z0 + 0.4 * L, 0.0, glow)]
    return lathe(name, prof, out, segments)


def fin(name, angle_deg, outline, mat, th_root=0.18, th_tip=0.06, root_s=None, centre=(0, 0, 0), axis="z"):
    """A tail fin standing out from a hull's axis at `angle_deg` (0 = straight up,
    measured toward +X like the lathe). `outline` is the fin's shape in (s, t) = (distance
    from the axis, position along the axis); corners at s <= root_s get the root
    thickness and the others the tip thickness, so fins taper to a crisp edge."""
    a = math.radians(angle_deg)
    if axis == "z":
        S, T = (math.sin(a), math.cos(a), 0.0), (0.0, 0.0, 1.0)
    else:  # an upright (Y-axis) body: s is horizontal, t runs up
        S, T = (math.sin(a), 0.0, -math.cos(a)), (0.0, 1.0, 0.0)
    rs = root_s if root_s is not None else min(p[0] for p in outline) + 1e-6
    th = [th_root if p[0] <= rs else th_tip for p in outline]
    return prism(name, outline, th, mat, origin=centre, s_axis=S, t_axis=T)


def curved_fin(name, angle_deg, root, tip, mat, th_root, th_tip, bow=0.0, steps=5):
    """A thick tail fin that curves back like a shark's: a loft of `steps` + 1 lens-shaped
    sections. `root` and `tip` are (s, z_front, z_back): the distance from the axis and where
    the leading and trailing edges lie there. The edges run along curves, not straight
    lines: they leave the hull lying back and turn outward (the square of the way out).
    `bow` bends the whole fin sideways by that much at half span.

    Each section has six points: the two edges and two on either side, at 30 % and 70 % of
    the chord, where the section is thickest."""
    a = math.radians(angle_deg)
    S, N = (math.sin(a), math.cos(a), 0.0), (math.cos(a), -math.sin(a), 0.0)
    rings = []
    for i in range(steps + 1):
        f = i / steps
        dist = root[0] + (tip[0] - root[0]) * f
        # Front edge: swept back early; back edge: late. Together they make the curl.
        z0 = root[1] + (tip[1] - root[1]) * (1 - (1 - f) ** 1.6)
        z1 = root[2] + (tip[2] - root[2]) * f ** 1.6
        th = (th_root + (th_tip - th_root) * f ** 0.8) / 2
        side = bow * 4 * f * (1 - f)
        ch = z1 - z0
        sect = [(0.0, z0), (th, z0 + ch * 0.3), (th, z0 + ch * 0.7), (0.0, z1), (-th, z0 + ch * 0.7),
                (-th, z0 + ch * 0.3)]
        rings.append([add(add(mul(S, dist), mul(N, n + side)), (0.0, 0.0, z)) for n, z in sect])
    faces = []
    for lo, hi in zip(rings, rings[1:]):
        for k in range(6):
            j = (k + 1) % 6
            # Triangles, because a lofted quad is not quite flat.
            faces.append(Face(mat, [lo[k], lo[j], hi[j]]))
            faces.append(Face(mat, [lo[k], hi[j], hi[k]]))
    for k in range(1, 5):
        faces.append(Face(mat, [rings[0][0], rings[0][k + 1], rings[0][k]]))
        faces.append(Face(mat, [rings[-1][0], rings[-1][k], rings[-1][k + 1]]))
    part = Part(name, faces)
    return part if signed_volume(part) > 0 else Part(name, [f.reversed() for f in faces])


def radius_at(profile, z):
    """The hull's radius at `z`, read off its lathe profile: where to seat canopies and guns."""
    for p, q in zip(profile, profile[1:]):
        if p[0] <= z <= q[0] and q[0] > p[0]:
            return p[1] + (q[1] - p[1]) * (z - p[0]) / (q[0] - p[0])
    return profile[-1][1]


def fin_ring(R, tip, z, mat="chrome", width=0.16, segments=24):
    """The ring that ties a craft's fins together, a quarter of the way from the hull's
    surface (radius `R` at `z`) out to the fin tips at `tip`. Broader along the hull than it
    is thick, like a barrel hoop."""
    at = R + (tip - R) * 0.25
    return torus("fin_ring", at, width, mat, segments, 6).transformed(scale_m(1, 1, 2.4), (0, 0, z))


def dome(name, z0, r, h, mat, segments=16, n=5, uv=None):
    """A quarter-ellipse dome rising along +Z from a flat base of radius r."""
    prof = [(z0 + h * math.sin(i / n * math.pi / 2), r * math.cos(i / n * math.pi / 2)) for i in range(n + 1)]
    prof[-1] = (prof[-1][0], 0.0)
    return lathe(name, prof, mat, segments, uv=uv, uv_mode="around")


def ellipsoid(name, centre, radii, mat, segments=12, rings=6):
    """A sphere scaled to the given (x, y, z) radii: canopies, pods, heads."""
    return sphere(name, 1.0, mat, segments, rings).transformed(scale_m(*radii), centre)


def gun(name, a, b, r, mat="chrome", tip_mat="teal", tip_r=None, segments=6):
    """A ray-gun barrel from `a` to the muzzle `b`, with two cooling rings and an emitter
    ball at the muzzle - the finned look of a pulp-magazine blaster."""
    parts = [cylinder_between(name, a, b, r, mat, segments)]
    for f in (0.35, 0.6):
        c = add(a, mul(sub(b, a), f))
        d = mul(norm(sub(b, a)), r * 0.6)
        parts.append(cylinder_between(name + "_ring", sub(c, d), add(c, d), r * 1.7, mat, segments))
    parts.append(sphere(name + "_tip", tip_r or r * 1.6, tip_mat, 8, 4).transformed(IDENTITY, b))
    return parts


def accordion(name, a, b, r, mat, bumps=3, segments=6):
    """A corrugated tube from a to b (robot arms, flexible couplings): the profile
    alternates between two radii."""
    L = length(sub(b, a))
    prof = []
    for i in range(bumps * 2 + 1):
        prof.append((L * i / (bumps * 2), r if i % 2 == 0 else r * 1.3))
    return lathe(name, prof, mat, segments, crease=30).transformed(frame_from_z(sub(b, a)), a)


# ---------------------------------------------------------------------------------------
# Interplanetary Guard rockets
# ---------------------------------------------------------------------------------------

def bullet(z_nose, z_tail, r_max, nose_mat="chrome", band_at=0.7, tail_r=None):
    """Profile of a rocket body between a bullet and the rocketships of the 1930s serials: a
    long rounded chrome nose, a sleek body that widens a little all the way back to a chrome
    band `band_at` of the way along, then a taper to the tail between the fins."""
    length = z_tail - z_nose
    tail_r = r_max * 0.6 if tail_r is None else tail_r
    shoulder = 0.8                     # the body's radius behind the nose, as a share of r_max
    z_base = z_nose + length * 0.27
    prof = ogive(z_nose, z_base, r_max * shoulder, 6, nose_mat, power=0.8)
    z_w = z_nose + length * band_at
    pts = []
    for k in range(1, 5):  # behind the nose to the band: a slow, even widening
        f = k / 4
        pts.append((z_base + (z_w - z_base) * f, r_max * (shoulder + (1 - shoulder) * math.sin(f * math.pi / 2)), "hull"))
    pts += [(z_w + 0.08, r_max * 1.03, "chrome"), (z_w + 0.36, r_max * 1.03, "chrome"), (z_w + 0.44, r_max, "hull")]
    for k in range(1, 5):  # the band to the tail: rounding off, then an even taper
        f = k / 4
        z = z_w + 0.44 + (z_tail - z_w - 0.44) * f
        pts.append((z, r_max + (tail_r - r_max) * (f ** 1.5), "chrome" if k == 4 else "hull"))
    return prof + pts


# A shot hits a fighter in a sphere round it, as wide as the model's outermost point (the engine
# takes it from the model), so the thickness of the hull is looks alone. The fin tips are
# those points. They are given as plain distances, not measured from the hull, so that a slimmer or
# fatter hull leaves every battle as it was. `build_all` checks the reach of each craft.
FIGHTER_REACH = {"comet": 6.987, "meteor": 7.762, "thunderbolt": 11.325}


def comet():
    """Light fighter, ~11 m: a sleek bullet of a hull, widest well aft, with a chrome nose
    and band, bubble canopy, three thick curved tail fins tied by a ring, and two wing-stub ray
    guns."""
    m = Model("comet", GUARD, FIGHTER)
    R = 1.28
    prof = bullet(-5.6, 4.5, R, tail_r=0.8)
    m.add(lathe("hull", prof, "hull", 20, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 4.4, 1.2, 0.54, 0.88))
    m.add(ellipsoid("canopy", (0, radius_at(prof, -2.0) * 0.82, -2.0), (0.5, 0.48, 1.25), "glass"))
    tip = 3.58  # with the fins' length this sets the craft's hit sphere: see FIGHTER_REACH
    for a in (0, 120, 240):
        m.add(curved_fin(f"fin{a}", a, (R * 0.7, 0.4, 4.3), (tip, 4.9, 6.0), "red", 0.36, 0.12))
    m.add(sphere("fin_tip", 0.24, "teal", 8, 4).transformed(IDENTITY, (0, tip + 0.05, 5.5)))
    m.add(fin_ring(radius_at(prof, 3.0), tip, 3.0))
    r = radius_at(prof, -1.2)
    stub = prism("stub", [(r * 0.8, -2.5), (r * 0.8, -0.2), (r + 0.95, -0.7), (r + 0.95, -2.1)], [0.32, 0.32, 0.14, 0.14],
                 "red", origin=(0, -0.3, 0), s_axis=(1, 0, 0), t_axis=(0, 0, 1))
    m.add_mirrored_x(stub)
    for p in gun("gun", (r + 0.95, -0.3, -0.5), (r + 0.95, -0.3, -3.4), 0.11):
        m.add_mirrored_x(p)
    return m


def meteor():
    """Medium fighter, ~14 m: a sleek bullet of a hull, widest well aft, flanked by twin booster
    pods on pylons that are broad and thick at the body and taper towards the boosters; a
    ring ties the pylons, the top fin and the two belly fins together."""
    m = Model("meteor", GUARD, FIGHTER)
    R = 1.55
    prof = bullet(-7.0, 5.3, R, tail_r=0.95)
    m.add(lathe("hull", prof, "hull", 16, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 5.2, 1.4, 0.64, 1.02))
    m.add(ellipsoid("canopy", (0, radius_at(prof, -3.0) * 0.83, -3.0), (0.58, 0.54, 1.45), "glass"))
    tip = 3.92  # sets the hit sphere, like the Comet's
    m.add(curved_fin("fin_top", 0, (R * 0.72, 1.2, 5.1), (tip, 5.5, 6.7), "red", 0.42, 0.14))
    for a in (145, 215):
        m.add(curved_fin(f"fin{a}", a, (R * 0.72, 1.8, 5.0), (3.1, 5.2, 6.2), "red", 0.36, 0.13, steps=4))
    m.add(fin_ring(radius_at(prof, 3.4), tip, 3.4, width=0.18))
    # One booster, built at the origin then moved out to the right; mirrored for the left.
    bprof = ogive(-2.2, -0.9, 0.55, 3, "teal") + [(-0.9, 0.59, "hull"), (3.6, 0.59, "hull"), (4.0, 0.46, "chrome")]
    pod = [lathe("booster", bprof, "hull", 12, uv=(0.1, 0.9, 0, 1)),
           bell("booster_bell", 3.9, 0.8, 0.37, 0.56, 12),
           curved_fin("booster_fin", 90, (0.42, 1.6, 3.8), (1.5, 4.0, 4.7), "red", 0.26, 0.1, steps=3),
           curved_fin("booster_fin_lo", 180, (0.42, 1.6, 3.8), (1.3, 3.9, 4.6), "red", 0.26, 0.1, steps=3)]
    bx = R + 1.4
    off = (bx, -0.45, 0.6)
    for p in pod:
        m.add_mirrored_x(p.transformed(IDENTITY, off))
    # Pylon: a long, thick root along the hull narrowing to a short, thin joint at the pod.
    root, joint = R * 0.8, bx - 0.5
    pylon = prism("pylon", [(root, -1.8), (root, 4.0), (joint, 3.0), (joint, 0.2)], [0.6, 0.6, 0.24, 0.24], "chrome",
                  origin=(0, -0.4, 0), s_axis=(1, 0, 0), t_axis=(0, 0, 1))
    m.add_mirrored_x(pylon)
    y = -radius_at(prof, -2.6) * 0.95
    for p in gun("gun", (0.0, y, -2.0), (0.0, y, -5.0), 0.14):
        m.add(p)
    return m


def thunderbolt():
    """Heavy fighter, ~18 m: a big sleek bullet, widest well aft, with four thick curved fins
    in an X, each ending in a gun pod and tied by a ring, a twin-seat canopy and a chin
    turret."""
    m = Model("thunderbolt", GUARD, FIGHTER)
    R = 2.05
    prof = bullet(-9.0, 6.0, R, tail_r=1.28)
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 5.9, 2.0, 0.92, 1.4, 16))
    m.add(ellipsoid("canopy", (0, radius_at(prof, -3.8) * 0.83, -3.8), (0.74, 0.7, 2.15), "glass"))
    tip = 5.28  # sets the hit sphere, like the Comet's
    for a in (45, 135, 225, 315):
        m.add(curved_fin(f"fin{a}", a, (R * 0.72, 0.4, 5.7), (tip, 6.6, 8.8), "red", 0.56, 0.2))
        r = math.radians(a)
        pod = lathe("finpod", ogive(-2.3, -1.5, 0.33, 2, "teal") + [(-1.5, 0.35, "chrome"), (2.0, 0.35, "chrome"),
                                                                      (2.3, 0.22, "teal")], "chrome", 8)
        m.add(pod.transformed(IDENTITY, (tip * math.sin(r), tip * math.cos(r), 7.6)))
    m.add(fin_ring(radius_at(prof, 4.2), tip, 4.2, width=0.24, segments=28))
    y = -radius_at(prof, -4.3)
    m.add(sphere("turret", 0.64, "chrome", 10, 5).transformed(IDENTITY, (0, y * 0.93, -4.3)))
    for x in (-0.3, 0.3):
        for p in gun("chin", (x, y * 1.0, -4.4), (x, y * 1.0, -7.2), 0.13):
            m.add(p)
    return m


def victory():
    """Flagship, ~120 m: an art-deco battleship-rocket - a long hull with chrome bands,
    a stepped bridge tower, deco speed-line fins, a collar ring, deck turrets, four
    giant tail fins and a cluster of five exhaust bells."""
    m = Model("victory", GUARD, CAPITAL)
    prof = ogive(-60, -44, 7.2, 6, "chrome") + [(-44, 7.6, "hull")]
    z = -44
    for i in range(6):  # body bays separated by stepped chrome bands
        z1 = z + 13
        prof += [(z1 - 1.2, 9.0 - abs(i - 2.5) * 0.35, "chrome"), (z1 - 1.0, 9.6 - abs(i - 2.5) * 0.35, "chrome"),
                 (z1, 9.6 - abs(i - 2.5) * 0.35, "hull"), (z1 + 0.2, 9.0 - abs(i - 2.5) * 0.35, "hull")]
        z = z1
    prof += [(42, 8.0, "hull"), (48, 6.4, "chrome"), (50, 5.6, "chrome")]
    m.add(lathe("hull", prof, "hull", 24, uv=(0, 5, 0, 1)))
    # Five bells: a big centre one and four around it.
    m.add(bell("bell", 49, 9, 3.6, 5.2, 20))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        m.add(bell("bell_s", 46, 7, 1.6, 2.4, 12).transformed(IDENTITY, (5.2 * math.sin(r), 5.2 * math.cos(r), 0)))
    # Stepped bridge tower (art-deco setbacks) on the dorsal spine.
    y = 6.0
    for i, (w, h, z0, z1) in enumerate([(11, 6, -10, 22), (8.5, 5, -6, 17), (6, 4, -2, 12), (3.6, 3.5, 1, 8)]):
        m.add(box(f"bridge{i}", -w / 2, w / 2, y, y + h, z0, z1, "cream" if i % 2 == 0 else "red"))
        m.add(box(f"bridge_trim{i}", -w / 2 - 0.3, w / 2 + 0.3, y + h - 0.4, y + h, z0 - 0.3, z1 + 0.3, "chrome"))
        y += h
    m.add(box("bridge_glass", -4.0, 4.0, 13.4, 14.8, -6.6, -5.8, "glass"))
    m.add(cylinder_between("mast", (0, y, 4.5), (0, y + 14, 4.5), 0.5, "chrome", 6, radius_b=0.0))
    m.add(sphere("mast_ball", 0.9, "teal", 8, 4).transformed(IDENTITY, (0, y + 5, 4.5)))
    # Three deco speed-line fins along the spine ahead of the bridge.
    for x in (-2.5, 0, 2.5):
        m.add(prism("speedline", [(0, -38), (0, -8), (3.4 - abs(x) * 0.4, -10), (1.0, -36)], 0.5, "chrome",
                    origin=(x, 7.0, 0), s_axis=(0, 1, 0), t_axis=(0, 0, 1)))
    # Collar ring on four struts.
    m.add(torus("collar", 15.5, 1.2, "chrome", 32, 6).transformed(IDENTITY, (0, 0, 22)))
    for a in (0, 90, 180, 270):
        r = math.radians(a)
        d = (math.sin(r), math.cos(r), 0)
        m.add(cylinder_between("collar_strut", add(mul(d, 7.5), (0, 0, 22)), add(mul(d, 15), (0, 0, 22)), 0.7, "red", 6))
    # Deck turrets: a domed base with twin barrels, top and bottom.
    for i, (zt, up) in enumerate([(-30, 1), (-18, 1), (-30, -1), (-14, -1), (30, 1)]):
        base_y = up * 7.6
        t = dome("turret", 0, 3.6, 2.8, "red", 12, 3)
        t = t.transformed(rot_x(-90) if up > 0 else rot_x(90), (0, base_y, zt))
        m.add(t)
        for x in (-1.1, 1.1):
            for p in gun("turret_gun", (x, base_y + up * 1.7, zt), (x, base_y + up * 1.7, zt - 11), 0.45):
                m.add(p)
    # Four giant tail fins in an X with teal tip pods.
    outline = [(7.0, 14), (7.0, 44), (24, 58), (24, 47)]
    for a in (45, 135, 225, 315):
        m.add(fin(f"fin{a}", a, outline, "red", th_root=1.4, th_tip=0.6))
        r = math.radians(a)
        m.add(sphere("fintip", 1.6, "teal", 10, 5).transformed(scale_m(1, 1, 3.2), (24 * math.sin(r), 24 * math.cos(r), 52)))
    return m


# ---------------------------------------------------------------------------------------
# Umbral Dominion saucers and robots
# ---------------------------------------------------------------------------------------

def saucer_profile(R, h_bot, h_top, r_top):
    """A classic saucer cross-section from the bottom centre up to the dome ring: a
    shallow underside with an engine ring, a chrome rim at the widest point, then a
    convex upper hull. Returned in lathe (axial, radius) terms - the axis becomes +Y."""
    return [(-h_bot, 0.0, "hull"), (-h_bot * 0.97, R * 0.18, "glow"), (-h_bot * 0.9, R * 0.3, "hull"),
            (-h_bot * 0.62, R * 0.55, "hull"), (-h_bot * 0.3, R * 0.82, "hull"), (-h_bot * 0.08, R * 0.96, "chrome"),
            (0.0, R, "chrome"), (h_top * 0.12, R * 0.97, "hull"), (h_top * 0.4, R * 0.82, "hull"),
            (h_top * 0.75, R * 0.6, "hull"), (h_top, r_top, "hull")]


def upright(part, y=0.0, x=0.0, z=0.0):
    """Stands a Z-axis lathe up along +Y and moves it."""
    return part.transformed(Z_TO_Y, (x, y, z))


def rim_lights(m, R, y, count, size, segs=6):
    for k in range(count):
        a = 2 * math.pi * (k + 0.5) / count
        m.add(sphere("rim_light", size, "glow", segs, 3).transformed(IDENTITY, (R * math.sin(a), y, -R * math.cos(a))))


def scout_saucer():
    """Dominion scout, ~12 m across: a domed disc with rim lights and an antenna."""
    m = Model("scout_saucer", DOMINION, FIGHTER)
    m.add(upright(lathe("disc", saucer_profile(6.0, 1.1, 1.0, 2.5), "hull", 24, uv=(0, 1, 0, 1),
                        uv_mode="around", u_repeat=2)))
    m.add(upright(dome("dome", 0.95, 2.55, 1.9, "dome", 20)))
    rim_lights(m, 6.02, 0.0, 12, 0.22)
    m.add(cylinder_between("antenna", (0, 2.6, 0), (0, 4.2, 0), 0.06, "chrome", 6))
    m.add(sphere("antenna_ball", 0.18, "glow", 8, 4).transformed(IDENTITY, (0, 4.25, 0)))
    for a in (60, 180, 300):  # three short spikes on the upper hull
        r = math.radians(a)
        b = (3.6 * math.sin(r), 0.75, -3.6 * math.cos(r))
        m.add(cylinder_between("spike", b, add(b, (1.6 * math.sin(r), 1.1, -1.6 * math.cos(r))), 0.12, "black", 6,
                               radius_b=0.0))
    return m


def raider_saucer():
    """Dominion raider, ~16 m: a heavier saucer with a ray-gun turret on the front of
    the upper hull, under the dome."""
    m = Model("raider_saucer", DOMINION, FIGHTER)
    m.add(upright(lathe("disc", saucer_profile(8.0, 1.5, 1.4, 3.2), "hull", 24, uv=(0, 1, 0, 1),
                        uv_mode="around", u_repeat=3)))
    m.add(upright(dome("dome", 1.3, 3.25, 2.3, "dome", 20)))
    m.add(upright(torus("dome_ring", 3.3, 0.18, "chrome", 24, 4), y=1.35))
    rim_lights(m, 8.03, 0.0, 12, 0.26)
    # The turret: a black ball half sunk into the hull at the front, with a ray gun.
    m.add(sphere("turret", 0.9, "black", 10, 5).transformed(IDENTITY, (0, 0.95, -4.6)))
    for p in gun("ray", (0, 1.1, -5.2), (0, 1.25, -9.0), 0.16, "chrome", "glow", 0.34):
        m.add(p)
    for a in (120, 240):
        r = math.radians(a)
        b = (4.6 * math.sin(r), 0.95, -4.6 * math.cos(r))
        m.add(cylinder_between("spike", b, add(b, (2.4 * math.sin(r), 1.6, -2.4 * math.cos(r))), 0.16, "black", 6,
                               radius_b=0.0))
    m.add(cylinder_between("antenna", (0, 3.4, 0), (0, 5.4, 0), 0.07, "chrome", 6))
    m.add(sphere("antenna_ball", 0.22, "glow", 8, 4).transformed(IDENTITY, (0, 5.45, 0)))
    return m


def dreadnought():
    """Dominion capital ship, ~70 m: three stacked discs, a crown dome, rim spikes,
    turrets, and the green 'eclipse lens' emitter underneath."""
    m = Model("dreadnought", DOMINION, CAPITAL)
    m.add(upright(lathe("tier1", saucer_profile(35, 5, 4, 22), "hull", 40, uv=(0, 1, 0, 1), uv_mode="around",
                        u_repeat=6)))
    m.add(upright(lathe("tier2", [(0, 23, "black"), (1.5, 23.5, "chrome"), (2.5, 22.5, "hull"), (6, 15, "hull"),
                                  (6.5, 14, "hull")], "hull", 32, uv=(0, 1, 0.55, 1), uv_mode="around", u_repeat=4),
                  y=3.6))
    m.add(upright(lathe("tier3", [(0, 14.5, "black"), (1.0, 15, "chrome"), (2.0, 14, "violet"), (5, 9, "violet"),
                                  (5.5, 8.6, "violet")], "violet", 24), y=9.9))
    m.add(upright(dome("crown", 15.2, 8.7, 7.5, "dome", 24)))
    m.add(cylinder_between("mast", (0, 22.5, 0), (0, 34, 0), 0.6, "black", 6, radius_b=0.0))
    # The underside lens: a hanging cone with a glowing tip.
    m.add(upright(lathe("lens_mount", [(-13, 0.0, "glow"), (-12, 2.5, "black"), (-9, 3.5, "black"),
                                       (-4.5, 6, "black")], "black", 20)))
    rim_lights(m, 35.05, 0.0, 24, 0.9, 6)
    for k in range(12):  # rim spikes
        a = 2 * math.pi * k / 12
        d = (math.sin(a), 0, -math.cos(a))
        m.add(cylinder_between("rim_spike", mul(d, 33.5), mul(d, 42.0), 1.1, "black", 6, radius_b=0.0))
    for k in range(4):  # turrets on tier 2
        a = 2 * math.pi * (k + 0.5) / 4
        d = (math.sin(a), 0, -math.cos(a))
        c = add(mul(d, 19), (0, 7.2, 0))
        m.add(sphere("turret", 2.2, "black", 10, 5).transformed(IDENTITY, c))
        for p in gun("turret_gun", add(c, (0, 1.0, 0)), add(add(c, mul(d, 7)), (0, 2.4, 0)), 0.4, "chrome", "glow", 0.8):
            m.add(p)
    return m


def robot_sentinel():
    """Dominion robot drone, ~6 m tall: a riveted tin-can body, a head with a glass dome
    and glowing eyes, accordion arms ending in claws, and a twin-tank jet pack."""
    m = Model("robot_sentinel", ROBOT, FIGHTER)
    body = [(-1.4, 0.0, "dark"), (-1.4, 0.45, "chrome"), (-0.9, 0.9, "chrome"), (-0.8, 1.1, "tin"),
            (1.2, 1.1, "chrome"), (1.35, 1.2, "chrome"), (1.6, 1.0, "tin"), (1.75, 0.55, "tin")]
    m.add(upright(lathe("body", body, "tin", 14, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2)))
    m.add(upright(lathe("thruster", [(-2.2, 0.0, "glow"), (-2.2, 0.38, "chrome"), (-1.4, 0.6, "chrome")], "chrome", 12)))
    m.add(upright(cylinder_between("neck", (0, 0, 1.7), (0, 0, 2.1), 0.32, "chrome", 10).transformed(IDENTITY)))
    head = [(2.05, 0.0, "tin"), (2.05, 0.72, "tin"), (2.75, 0.72, "chrome"), (2.85, 0.76, "chrome"), (2.95, 0.72, "tin")]
    m.add(upright(lathe("head", head, "tin", 12, uv=(0, 1, 0.2, 0.8), uv_mode="around")))
    m.add(upright(dome("brain_dome", 2.92, 0.66, 0.75, "dome", 12, 4)))
    m.add(cylinder_between("antenna", (0.25, 3.5, 0), (0.55, 4.6, 0), 0.04, "chrome", 5))
    m.add(sphere("antenna_bulb", 0.13, "eye", 6, 3).transformed(IDENTITY, (0.56, 4.66, 0)))
    for x in (-0.28, 0.28):
        m.add(sphere("eye", 0.15, "eye", 6, 3).transformed(IDENTITY, (x, 2.5, -0.66)))
    m.add(box("grille", -0.32, 0.32, 2.12, 2.3, -0.75, -0.6, "dark"))
    # Arms: shoulder ball, accordion upper arm, elbow ball, accordion forearm, claw.
    shoulder, elbow, wrist = (1.25, 1.0, 0.0), (1.7, 0.1, -0.9), (1.45, 0.0, -2.1)
    claw = [(0.0, 0.0), (0.35, 0.12), (0.65, 0.05), (0.9, -0.22), (0.78, -0.28), (0.55, -0.06), (0.25, -0.1)]
    arm = [sphere("shoulder", 0.36, "chrome", 8, 4).transformed(IDENTITY, shoulder),
           accordion("upper_arm", shoulder, elbow, 0.2, "chrome", 2),
           sphere("elbow", 0.27, "chrome", 6, 4).transformed(IDENTITY, elbow),
           accordion("forearm", elbow, wrist, 0.17, "chrome", 2),
           sphere("wrist", 0.24, "black", 6, 4).transformed(IDENTITY, wrist)]
    for up in (1, -1):  # two claw fingers, one bending up, one down
        outline = [(s, t * up) for s, t in claw]
        arm.append(prism("claw", outline, 0.12, "black", origin=add(wrist, (0, 0.08 * up, -0.1)),
                         s_axis=(0, 0, -1), t_axis=(0, 1, 0)))
    for p in arm:
        m.add_mirrored_x(p)
    # Jet pack: two tanks on the back with downward bells.
    for x in (-0.55, 0.55):
        tank = [(-0.7, 0.0, "violet"), (-0.6, 0.3, "violet"), (-0.45, 0.42, "violet"), (1.3, 0.42, "violet"),
                (1.6, 0.3, "violet"), (1.75, 0.0, "violet")]
        m.add(upright(lathe("tank", tank, "violet", 8), x=x, z=1.35))
        m.add(bell("pack_bell", 0, 0.6, 0.25, 0.4, 8, "chrome", "dark", "glow").transformed(
            Z_TO_Y, (0, 0, 0)).transformed(scale_m(1, -1, 1), (x, -0.55, 1.35)))
    m.add(box("pack_frame", -0.95, 0.95, 0.2, 1.1, 1.0, 1.25, "black"))
    # Built at a comfortable working size; scale the whole drone to ~6 m tall.
    m.parts = [p.transformed(scale_m(0.86, 0.86, 0.86)) for p in m.parts]
    return m


def grappler():
    """Dominion tug, ~25 m: a flat saucer with a forward cab dome and three jointed
    grappling arms with hooked claws hanging below."""
    m = Model("grappler", DOMINION, FIGHTER)
    m.add(upright(lathe("disc", saucer_profile(10.0, 1.6, 1.5, 4.0), "hull", 20, uv=(0, 1, 0, 1),
                        uv_mode="around", u_repeat=3)))
    m.add(upright(lathe("hub", [(1.4, 4.2, "black"), (2.6, 3.6, "violet"), (2.8, 3.2, "violet")], "violet", 16)))
    m.add(upright(dome("dome", 2.75, 3.2, 1.6, "dome", 16)))
    rim_lights(m, 10.03, 0.0, 10, 0.3)
    m.add(upright(lathe("winch", [(-2.5, 0.0, "glow"), (-2.5, 1.2, "black"), (-1.2, 2.0, "black")], "black", 12)))
    claw = [(0.0, 0.25), (1.6, 0.6), (2.6, -0.2), (2.8, -1.4), (2.4, -1.5), (2.1, -0.6), (1.3, -0.1), (0.0, -0.25)]
    for k in range(3):
        a = 2 * math.pi * k / 3
        d = (math.sin(a), 0, -math.cos(a))
        root = add(mul(d, 5.0), (0, -1.0, 0))
        knee = add(mul(d, 9.5), (0, -4.0, 0))
        hand = add(mul(d, 9.0), (0, -8.0, 0))
        m.add(sphere("joint", 0.9, "chrome", 6, 3).transformed(IDENTITY, root))
        m.add(cylinder_between("arm", root, knee, 0.5, "black", 6))
        m.add(sphere("joint", 0.75, "chrome", 6, 3).transformed(IDENTITY, knee))
        m.add(cylinder_between("arm", knee, hand, 0.42, "black", 6))
        m.add(sphere("joint", 0.6, "chrome", 6, 3).transformed(IDENTITY, hand))
        side = norm(cross(d, (0, 1, 0)))
        for sgn in (1, -1):
            # A hooked finger in the vertical plane through the arm, curling inward.
            s_axis = norm(add(mul(d, sgn * 0.8), (0, -0.6, 0)))
            t_axis = norm(cross(side, s_axis)) if sgn > 0 else norm(cross(s_axis, side))
            m.add(prism("claw", claw, 0.35, "chrome", origin=hand, s_axis=s_axis, t_axis=t_axis))
    return m


def cargo_orb():
    """Dominion freighter, ~40 m: a banded sphere with an engine cluster behind and a
    small cab saucer in front."""
    m = Model("cargo_orb", DOMINION, FIGHTER + 1000)
    m.add(upright(sphere("orb", 15.0, "hull", 24, 12, uv=(0, 1, 0, 1), u_repeat=4)))
    for y, r in ((0.0, 15.15), (7.5, 13.05), (-7.5, 13.05)):
        m.add(upright(torus("band", r, 0.7, "chrome", 28, 4), y=y))
    for x, y in ((0, 0), (5, 3), (-5, 3), (0, -5)):
        m.add(bell("engine", 0, 6, 2.0, 3.0, 12, "chrome", "dark", "glow").transformed(IDENTITY, (x, y, 13.5)))
    cab = [(-1.3, 0.0, "black"), (-1.0, 4.8, "black"), (0.0, 5.8, "chrome"), (0.6, 4.8, "violet"), (1.3, 2.6, "violet")]
    m.add(lathe("cab", cab, "violet", 16).transformed(Z_TO_Y, (0, 3.0, -18.0)))
    m.add(dome("cab_dome", 1.25, 2.7, 2.1, "dome", 14).transformed(Z_TO_Y, (0, 3.0, -18.0)))
    m.add(cylinder_between("cab_neck", (0, 2.4, -16.0), (0, 2.4, -13.0), 1.8, "black", 8))
    for a in (30, 150, 270):
        r = math.radians(a)
        d = (math.sin(r), math.cos(r), 0)
        m.add(cylinder_between("spike", mul(d, 14.0), mul(d, 20.0), 0.6, "black", 6, radius_b=0.0))
    return m


def dominion_launch():
    """Dominion dispatch boat, ~28 m: a slim black and violet transport with a glazed cabin on
    its bow, a banded strongbox amidships and two engine pods on outriggers. No saucer: it must
    be told from its escort at a glance."""
    m = Model("dominion_launch", dict(DOMINION, **SLOT), FIGHTER + 1000)
    prof = ogive(-14, -8, 2.7, 5, "black") + [(-7.6, 2.9, "chrome"), (-7.0, 2.9, "hull"), (7.5, 2.9, "hull"),
                                              (8.1, 3.0, "chrome"), (8.7, 2.7, "violet"), (12.0, 1.7, "violet"), (12.4, 1.2, "black")]
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1), u_repeat=2))
    m.add(ellipsoid("cabin", (0, 2.1, -8.6), (1.5, 1.5, 3.0), "dome"))
    # The strongbox the boat is built round: half sunk in its back, strapped down.
    m.add(box("strongbox", -2.3, 2.3, 1.6, 4.0, -3.6, 4.6, "violet"))
    for z in (-2.6, 0.5, 3.6):
        m.add(box("strap", -2.5, 2.5, 1.6, 4.2, z - 0.25, z + 0.25, "chrome"))
    m.add(box("seal", -0.9, 0.9, 3.9, 4.35, -1.6, 0.0, "glow"))
    for s in (-1, 1):
        x = s * 6.4
        m.add(cylinder_between("outrigger", (s * 2.4, -0.3, 4.5), (x, -0.9, 6.0), 0.7, "black", 8))
        pod = ogive(-0.5, 3.0, 1.5, 4, "violet") + [(8.5, 1.6, "violet"), (9.0, 1.7, "chrome"), (9.6, 1.4, "chrome")]
        m.add(lathe("pod", pod, "violet", 14).transformed(IDENTITY, (x, -0.9, 0)))
        m.add(bell("engine", 9.4, 2.4, 1.1, 1.6, 14, "chrome", "dark", "glow").transformed(IDENTITY, (x, -0.9, 0)))
    for a in (0, 130, 230):
        m.add(fin(f"fin{a}", a, [(2.0, 8.0), (2.0, 11.0), (5.2, 13.6), (5.2, 12.2)], "black", 0.4, 0.15))
    # A gun under its belly, looking aft.
    m.add(slot("slot_tail", (0, -2.9, 3.0), (0, -1, 0)))
    return m


def shuttle(name, palette, body, trim, tip, dark, glass):
    """A shuttle, ~20 m: a stubby box of a boat with a rounded nose and a big window, an
    airlock collar on its bow to dock with, two engine drums and a gun ring on its back."""
    m = Model(name, dict(palette, **SLOT), FIGHTER)
    prof = ogive(-9.0, -5.4, 2.4, 5, trim) + [(-5.0, 2.7, "chrome"), (-4.5, 2.7, "hull"), (5.5, 2.7, "hull"),
                                              (6.0, 2.8, "chrome"), (6.5, 2.4, body), (8.2, 1.7, body)]
    # Wider than it is high: people, not cargo.
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1), u_repeat=2).transformed(scale_m(1.25, 0.9, 1)))
    m.add(ellipsoid("window", (0, 1.15, -6.0), (1.9, 1.0, 1.7), glass))
    m.add(torus("collar", 1.0, 0.28, "chrome", 18, 6, phase=0.0).transformed(IDENTITY, (0, -0.2, -8.3)))
    for s in (-1, 1):
        x = s * 4.1
        m.add(cylinder_between("strut", (s * 2.6, -0.2, 3.6), (x, -0.2, 3.6), 0.6, dark, 8))
        drum = ogive(-0.2, 1.6, 1.25, 4, tip) + [(6.8, 1.3, "chrome"), (7.4, 1.1, "chrome")]
        m.add(lathe("drum", drum, body, 14).transformed(IDENTITY, (x, -0.2, 0)))
        m.add(bell("engine", 7.2, 1.7, 0.8, 1.2, 14, "chrome", "dark", "exhaust").transformed(IDENTITY, (x, -0.2, 0)))
        m.add(box("skid", x - 0.2, x + 0.2, -2.5, -1.2, 0.5, 6.0, dark))
    m.add(fin("tail", 0, [(1.8, 4.6), (1.8, 8.0), (4.9, 9.4), (4.9, 8.0)], trim, 0.4, 0.15))
    m.add(slot("slot_tail", (0, 2.45, 0.5), (0, 1, 0)))
    return m


def guard_shuttle():
    return shuttle("guard_shuttle", GUARD, "cream", "red", "red", "teal", "glass")


def raider_shuttle():
    return shuttle("raider_shuttle", RAIDER, "black", "flame", "flame", "black", "glass")


def dominion_shuttle():
    return shuttle("dominion_shuttle", dict(DOMINION, exhaust=(GLOW_GREEN, None)), "violet", "black", "violet", "black", "dome")


def senate_shuttle():
    return shuttle("senate_shuttle", dict(SENATE, chrome=(CHROME, None)), "white", "gold", "gold", "navy", "glass")


def senate_courier():
    """Solar Senate courier, ~90 m: a small capital ship with the lines of a yacht. A white needle
    with gold bands and a long glass gallery, a hangar with a lit mouth under its bow, four swept
    navy fins and two slim engine drums, and one gun on its back."""
    m = Model("senate_courier", dict(SENATE, chrome=(CHROME, None), **SLOT), CAPITAL)
    prof = [(-46.0, 0.0, "gold"), (-42.0, 0.35, "gold"), (-39.0, 0.6, "white")] + ogive(-39.0, -24.0, 5.4, 6, "white")[1:] + [
        (-23.6, 5.9, "gold"), (-22.4, 5.9, "gold"), (-22.0, 5.6, "hull"), (4.0, 7.2, "hull"), (4.4, 7.6, "gold"),
        (6.0, 7.6, "gold"), (6.4, 7.1, "hull"), (26.0, 5.4, "hull"), (26.4, 5.8, "gold"), (28.0, 5.4, "gold"), (33.0, 4.0, "white")]
    m.add(lathe("hull", prof, "hull", 28, uv=(0, 1, 0, 1), u_repeat=4))
    # The envoys' gallery: a long window on a raised deck.
    m.add(box("deck", -2.6, 2.6, 4.6, 8.6, -19.0, 0.0, "white"))
    m.add(ellipsoid("gallery", (0, 8.6, -10.5), (2.3, 1.9, 8.4), "glass", 20, 10))
    # The hangar: a white keel with a lit mouth, open to the front.
    m.add(box("hangar", -4.6, 4.6, -12.6, -4.4, -16.0, 12.0, "white"))
    m.add(box("frame", -5.2, 5.2, -13.2, -4.0, -17.4, -16.0, "gold"))
    m.add(box("mouth", -4.0, 4.0, -12.0, -5.2, -17.8, -17.2, "exhaust"))
    for a in (45, 135, 225, 315):
        m.add(fin(f"fin{a}", a, [(5.8, 10.0), (4.6, 28.0), (17.0, 39.0), (17.0, 32.0)], "navy", 1.0, 0.35))
    for s in (-1, 1):
        x = s * 11.0
        for z in (10.0, 22.0):
            m.add(cylinder_between("spar", (s * 5.0, 0, z), (x, 0, z), 0.7, "gold", 8))
        drum = ogive(2.0, 8.0, 2.4, 5, "gold") + [(28.0, 2.5, "white"), (29.0, 2.8, "gold"), (31.0, 2.2, "gold")]
        m.add(lathe("drum", drum, "white", 16).transformed(IDENTITY, (x, 0, 0)))
        m.add(bell("engine", 30.6, 4.4, 1.5, 2.4, 16, "gold", "dark", "exhaust").transformed(IDENTITY, (x, 0, 0)))
    m.add(bell("engine", 32.5, 6.5, 2.6, 4.0, 18, "gold", "dark", "exhaust"))
    m.add(slot("slot_gun1", (0, 7.4, 9.0), (0, 1, 0), 1.6))
    m.add(slot("slot_hangar", (0, -8.6, -18.2), (0, 0, -1), 2.0))
    return m


def dominion_frigate():
    """Dominion frigate, ~120 m: a long black keel with a saucer for a bridge, a hangar mouth
    under it that the grapplers come out of, two outrigger drums and four guns."""
    m = Model("dominion_frigate", dict(DOMINION, **SLOT), CAPITAL)
    prof = [(-58.0, 0.0, "glow"), (-56.0, 2.0, "chrome"), (-54.0, 3.4, "black"), (-30.0, 7.5, "hull"), (22.0, 9.0, "hull"),
            (24.0, 10.0, "chrome"), (28.0, 10.0, "chrome"), (30.0, 8.6, "violet"), (48.0, 6.0, "violet")]
    # Deeper than it is wide.
    m.add(lathe("keel", prof, "hull", 28, uv=(0, 1, 0, 1), u_repeat=5).transformed(scale_m(0.8, 1.1, 1)))
    m.add(upright(lathe("bridge", saucer_profile(20, 3.0, 4.0, 11), "hull", 32, uv=(0, 1, 0, 1), uv_mode="around",
                        u_repeat=4), y=12.0, z=-6.0))
    m.add(upright(dome("crown", 15.6, 9.0, 5.5, "dome", 20), z=-6.0))
    m.add(box("neck", -3.2, 3.2, 7.0, 11.0, -14.0, 6.0, "black"))
    # The hangar: a dark mouth in a chrome frame.
    m.add(box("hangar", -5.0, 5.0, -15.5, -7.5, -20.0, 12.0, "violet"))
    m.add(box("frame", -5.6, 5.6, -16.1, -7.0, -21.4, -20.0, "chrome"))
    m.add(box("mouth", -4.4, 4.4, -14.9, -8.2, -21.8, -21.2, "glow"))
    for s in (-1, 1):
        x = s * 21.0
        for z in (8.0, 30.0):
            m.add(cylinder_between("spar", (s * 6.0, 0, z), (x, -1.0, z), 1.1, "black", 8))
        drum = ogive(-6.0, 2.0, 5.0, 5, "violet") + [(34.0, 5.2, "hull"), (36.0, 5.6, "chrome"), (40.0, 4.4, "black")]
        m.add(lathe("drum", drum, "hull", 18, uv=(0, 1, 0, 1), u_repeat=2).transformed(IDENTITY, (x, -1.0, 0)))
        m.add(bell("engine", 39.5, 7.0, 3.0, 4.6, 16, "chrome", "dark", "glow").transformed(IDENTITY, (x, -1.0, 0)))
    m.add(bell("engine", 47.5, 9.0, 3.6, 5.6, 18, "chrome", "dark", "glow"))
    m.add(fin("fin_top", 0, [(8.0, 26.0), (8.0, 44.0), (24.0, 56.0), (24.0, 50.0)], "black", 1.2, 0.4))
    m.add(slot("slot_gun1", (0, 8.4, -34.0), (0, 1, 0), 2.0))
    m.add(slot("slot_gun2", (0, -8.4, -34.0), (0, -1, 0), 2.0))
    m.add(slot("slot_gun3", (21.0, 4.2, 18.0), (0, 1, 0), 2.0))
    m.add(slot("slot_gun4", (-21.0, 4.2, 18.0), (0, 1, 0), 2.0))
    return m


def dominion_harvester():
    """Dominion mining ship, ~46 m: a fat ore drum between chrome hoops, a violet cab high on
    its shoulder and four hooked claws round a glowing maw at the bow, to hold on to a rock."""
    m = Model("dominion_harvester", DOMINION, FIGHTER + 1800)
    prof = [(-12.0, 3.4, "black"), (-10.0, 5.6, "chrome"), (-9.2, 6.8, "hull"), (12.0, 6.8, "hull"),
            (12.8, 6.4, "chrome"), (13.6, 5.2, "violet"), (17.0, 3.6, "violet")]
    m.add(lathe("drum", prof, "hull", 24, uv=(0, 1, 0, 1), u_repeat=3))
    for z in (-5.5, 1.4, 8.3):
        m.add(torus("hoop", 6.95, 0.45, "chrome", 24, 5).transformed(IDENTITY, (0, 0, z)))
    m.add(lathe("maw", [(-13.4, 2.2, "glow"), (-12.0, 3.0, "chrome"), (-11.4, 3.2, "chrome")], "glow", 18))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        d = (math.sin(r), math.cos(r), 0)
        elbow = add(mul(d, 8.6), (0, 0, -16.0))
        m.add(cylinder_between("arm", add(mul(d, 5.6), (0, 0, -9.0)), elbow, 0.75, "black", 8))
        m.add(sphere("joint", 1.15, "chrome", 10, 6).transformed(IDENTITY, elbow))
        m.add(cylinder_between("claw", elbow, add(mul(d, 3.6), (0, 0, -22.5)), 0.8, "violet", 8, radius_b=0.1))
    m.add(box("neck", -1.2, 1.2, 6.0, 8.2, 4.0, 8.0, "black"))
    m.add(ellipsoid("cab", (0, 9.0, 5.0), (2.3, 1.7, 3.6), "violet"))
    m.add(ellipsoid("cab_window", (0, 9.5, 2.6), (1.5, 1.0, 1.7), "dome"))
    for s in (-1, 1):
        m.add(bell("engine", 16.6, 3.6, 1.2, 1.9, 14, "chrome", "dark", "glow").transformed(IDENTITY, (s * 1.9, 0, 0)))
    return m


def dominion_science():
    """Dominion research ship, ~34 m: a slim spine with a glowing glass observatory at the bow,
    a great dish on its back and three ringed instrument booms round its waist."""
    m = Model("dominion_science", dict(DOMINION, **SLOT), FIGHTER + 1800)
    prof = [(-10.0, 1.6, "chrome"), (-9.4, 2.0, "violet"), (-4.0, 2.2, "hull"), (9.0, 2.2, "hull"), (9.6, 2.4, "chrome"),
            (10.2, 2.1, "violet"), (14.0, 1.4, "black")]
    m.add(lathe("spine", prof, "hull", 18, uv=(0, 1, 0, 1), u_repeat=2))
    m.add(sphere("observatory", 3.2, "dome", 18, 10).transformed(IDENTITY, (0, 0, -12.0)))
    m.add(torus("sill", 3.25, 0.25, "chrome", 22, 5).transformed(IDENTITY, (0, 0, -12.0)))
    m.add(cylinder_between("mast", (0, 2.0, 3.0), (0, 5.6, 3.0), 0.45, "chrome", 8))
    dish = [(0.0, 0.5, "black"), (0.6, 2.8, "violet"), (2.0, 4.8, "chrome"), (2.2, 4.8, "glow"), (1.0, 2.6, "glow"), (0.6, 0.0, "glow")]
    m.add(lathe("dish", dish, "violet", 22).transformed(Z_TO_Y, (0, 5.4, 3.0)))
    m.add(cylinder_between("feed", (0, 6.0, 3.0), (0, 9.4, 3.0), 0.16, "chrome", 6))
    for a in (90, 180, 270):
        r = math.radians(a)
        d = (math.sin(r), math.cos(r), 0)
        end = add(mul(d, 7.6), (0, 0, 2.0))
        m.add(cylinder_between("boom", add(mul(d, 1.8), (0, 0, 2.0)), end, 0.32, "chrome", 8))
        m.add(ellipsoid("pod", end, (1.0, 1.0, 2.2), "black"))
        m.add(torus("ring", 1.7, 0.2, "glow", 18, 5).transformed(IDENTITY, end))
    m.add(bell("engine", 13.6, 3.0, 1.2, 2.0, 16, "chrome", "dark", "glow"))
    m.add(slot("slot_tail", (0, -2.4, 7.0), (0, -1, 0)))
    return m


def dominion_resonator():
    """The scholars' ring, ~150 m across: a black hoop studded with violet coils, and in the
    middle a green star held by six thin needles. Nobody knows what it is for."""
    m = Model("dominion_resonator", DOMINION, 6000)
    m.add(torus("hoop", 68.0, 4.2, "hull", 40, 8, uv=(0, 12, 0, 1)))
    m.add(torus("inner", 62.6, 0.9, "glow", 40, 5))
    m.add(torus("outer", 73.0, 0.8, "chrome", 40, 4))
    for k in range(12):
        r = math.radians(30 * k)
        d = (math.sin(r), math.cos(r), 0)
        m.add(cylinder_between("coil", add(mul(d, 68.0), (0, 0, -8.0)), add(mul(d, 68.0), (0, 0, 8.0)), 3.2, "violet", 12))
        for z in (-8.0, 8.0):
            m.add(sphere("cap", 3.3, "chrome", 9, 5).transformed(IDENTITY, add(mul(d, 68.0), (0, 0, z))))
        if k % 2 == 0:
            m.add(cylinder_between("needle", mul(d, 63.0), mul(d, 11.5), 1.1, "chrome", 8, radius_b=0.1))
    m.add(sphere("star", 9.0, "glow", 20, 10))
    m.add(torus("halo", 12.5, 0.5, "dome", 32, 6).transformed(Z_TO_Y, (0, 0, 0)))
    return m


def laser_mine():
    """A Dominion laser mine, ~7 m (drawn larger, rules/stations.yaml): a black ball with a glowing belt, and eight stubby lenses
    that look every way, so that whoever sees it can tell it from a mine that goes off."""
    m = Model("laser_mine", DOMINION, FIGHTER)
    m.add(sphere("ball", 3.2, "black", 14, 8))
    m.add(torus("belt", 3.3, 0.35, "glow", 24, 5))
    for x in (-1, 1):
        for y in (-1, 1):
            for z in (-1, 1):
                d = mul((x, y, z), 1 / math.sqrt(3))
                m.add(cylinder_between("barrel", mul(d, 2.8), mul(d, 5.0), 0.75, "chrome", 8))
                m.add(sphere("lens", 0.7, "glow", 8, 4).transformed(IDENTITY, mul(d, 5.0)))
    return m


def flak_battery():
    """A Dominion flak battery, ~18 m high, standing on the ground (+Y up): a black plinth that goes
    down into the slope, a violet drum, and an orb with a ring of ray guns that look up and out."""
    m = Model("flak_battery", DOMINION, FIGHTER)
    plinth = [(-9.0, 0.0, "black"), (-9.0, 7.5, "black"), (0.0, 6.5, "black"), (0.4, 6.0, "chrome"), (0.8, 4.6, "hull"),
              (4.2, 3.6, "hull"), (4.6, 4.0, "chrome"), (5.0, 3.6, "chrome"), (5.0, 0.0, "chrome")]
    m.add(upright(lathe("plinth", plinth, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2)))
    m.add(sphere("orb", 3.4, "dome", 20, 10).transformed(IDENTITY, (0, 7.2, 0)))
    m.add(upright(torus("band", 3.45, 0.3, "glow", 28, 5), y=7.2))
    for k in range(4):
        a = math.radians(90 * k + 45)
        d = (math.sin(a) * 0.62, 0.78, math.cos(a) * 0.62)
        b, e = add((0, 7.2, 0), mul(d, 3.0)), add((0, 7.2, 0), mul(d, 9.0))
        m.add(cylinder_between("barrel", b, e, 0.55, "chrome", 10, radius_b=0.35))
        m.add(sphere("muzzle", 0.6, "glow", 8, 5).transformed(IDENTITY, e))
    return m


def power_house():
    """The generator that feeds a flak battery, ~40 m across: a broad black hall with a glowing band,
    two violet coils on its roof and a fuel ball at each end. (+Y up; it goes down into the slope.)"""
    m = Model("power_house", DOMINION, FIGHTER)
    hall = [(-14.0, 0.0, "black"), (-14.0, 17.0, "black"), (4.0, 17.0, "chrome"), (5.0, 17.0, "hull"), (9.0, 15.0, "hull"),
            (10.0, 13.0, "chrome"), (10.0, 0.0, "chrome")]
    m.add(upright(lathe("hall", hall, "hull", 8, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2)))
    m.add(upright(torus("band", 17.0, 0.7, "glow", 24, 5), y=2.0))
    for x in (-6.0, 6.0):
        m.add(cylinder_between("coil", (x, 9.5, 0), (x, 20.0, 0), 2.6, "violet", 14))
        for y in (12.0, 15.0, 18.0):
            m.add(upright(torus("ring", 2.9, 0.45, "glow", 14, 4), y=y, x=x))
        m.add(sphere("cap", 2.7, "chrome", 14, 7).transformed(IDENTITY, (x, 20.0, 0)))
    for z in (-19.0, 19.0):
        m.add(sphere("tank", 5.0, "chrome", 16, 9).transformed(IDENTITY, (0, 3.0, z)))
        m.add(cylinder_between("foot", (0, -14.0, z), (0, 1.0, z), 3.0, "black", 8))
    return m


def crashed_saucer():
    """The derelict, ~90 m across: a great saucer that came down hard. It lies tilted with one rim
    in the ground, its dome stove in, its lamps out, and torn plate all round it."""
    m = Model("crashed_saucer", DOMINION, CAPITAL)
    R = 45.0
    body = [upright(lathe("disc", saucer_profile(R, 9.0, 8.0, 17.0), "hull", 48, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=5)),
            upright(dome("dome", 7.5, 17.0, 11.0, "black", 28)),
            upright(torus("dome_ring", 17.2, 1.0, "chrome", 36, 5), y=7.8)]
    for k in range(14):  # dead lamps in the rim
        a = 2 * math.pi * (k + 0.5) / 14
        body.append(sphere("lamp", 1.3, "black", 8, 4).transformed(IDENTITY, (R * math.sin(a), 0, -R * math.cos(a))))
    for k, (x, z, n) in enumerate(((9, -20, 9), (-14, -9, 7), (4, 13, 8))):  # broken ribs through the skin
        a = math.radians(70 * k)
        body.append(cylinder_between("rib", (x, 3, z), (x + 4 * math.sin(a), 12 + n, z + 4 * math.cos(a)), 0.9, "chrome", 8, radius_b=0.3))
    for p in body:
        m.add(p.transformed(rot_x(17)).transformed(rot_z(6), (0, 0, 0)))
    outline = [(-6, -3), (-1, -5), (6, -2), (4, 1), (7, 4), (0, 3), (-5, 5)]
    for k, (x, y, z, tilt) in enumerate(((52, -6, 18, 70), (60, -8, -12, 25), (-54, -6, 22, 50), (-30, -8, 58, 80), (22, -8, 62, 35))):
        plate = prism("shard", outline, 0.6, "hull", side_mat="black")
        m.add(plate.transformed(rot_x(tilt)).transformed(rot_y(50 * k), (x, y, z)))
    return m


# ---------------------------------------------------------------------------------------
# Third parties
# ---------------------------------------------------------------------------------------

def senate_patrol():
    """Solar Senate patrol, ~14 m: a sleek white needle with a long chrome nose spike,
    gold bands, swept delta fins and gold canards."""
    m = Model("senate_patrol", SENATE, FIGHTER)
    prof = [(-7.0, 0.0, "gold"), (-6.2, 0.06, "gold"), (-5.6, 0.1, "white")] + ogive(-5.6, -3.4, 0.62, 4, "white")[1:] + [
        (-3.4, 0.64, "hull"), (-1.0, 0.82, "hull"), (-0.3, 0.84, "gold"), (0.0, 0.88, "gold"), (0.3, 0.84, "hull"),
        (3.5, 0.78, "hull"), (4.8, 0.6, "gold"), (5.2, 0.52, "gold")]
    m.add(lathe("hull", prof, "hull", 16, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 5.1, 1.1, 0.42, 0.62, 16, "gold", "dark", "exhaust"))
    m.add(ellipsoid("canopy", (0, 0.52, -2.2), (0.36, 0.38, 1.1), "glass"))
    for a in (0, 110, 250):
        m.add(fin(f"fin{a}", a, [(0.5, 0.0), (0.5, 4.6), (2.6, 6.2), (2.6, 5.6)], "navy" if a else "white"))
    canard = [(0.4, -3.6), (0.4, -2.6), (1.4, -2.4), (1.4, -2.8)]
    m.add(fin("canard_r", 90, canard, "gold", 0.1, 0.04))
    m.add(fin("canard_l", 270, canard, "gold", 0.1, 0.04))
    return m


def senate_scout():
    """The Senate's light rocket, ~11 m: a short white needle with one tall navy fin, two gold
    ones swept low, and a gold ring round the tail. Quick, and mostly seen at parades."""
    m = Model("senate_scout", SENATE, FIGHTER)
    prof = [(-5.6, 0.0, "gold"), (-5.0, 0.05, "gold")] + ogive(-4.6, -2.6, 0.52, 4, "white")[1:] + [
        (-0.6, 0.66, "hull"), (0.2, 0.7, "gold"), (0.5, 0.66, "hull"), (2.9, 0.58, "hull"), (3.8, 0.42, "gold")]
    m.add(lathe("hull", prof, "hull", 16, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 3.7, 0.9, 0.33, 0.5, 14, "gold", "dark", "exhaust"))
    m.add(ellipsoid("canopy", (0, 0.42, -1.7), (0.3, 0.32, 0.9), "glass"))
    for a in (0, 115, 245):
        m.add(fin(f"fin{a}", a, [(0.4, 0.6), (0.4, 3.6), (2.3, 5.2), (2.3, 4.5)], "gold" if a else "navy"))
    m.add(torus("ring", 1.15, 0.07, "gold", 20, 5).transformed(IDENTITY, (0, 0, 3.0)))
    return m


def senate_heavy():
    """The Senate's heavy rocket, ~19 m: a stout white hull with three gold bands, four broad navy
    fins in an X that end in gold gun barrels, and a long window for two."""
    m = Model("senate_heavy", SENATE, FIGHTER)
    prof = [(-9.4, 0.0, "gold"), (-8.6, 0.1, "gold")] + ogive(-7.8, -4.4, 1.25, 5, "white")[1:] + [
        (-3.0, 1.45, "hull"), (-2.6, 1.56, "gold"), (-2.2, 1.5, "hull"), (1.0, 1.55, "hull"), (1.4, 1.66, "gold"),
        (1.8, 1.55, "hull"), (4.6, 1.35, "hull"), (5.8, 1.05, "gold")]
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 5.7, 1.7, 0.75, 1.15, 16, "gold", "dark", "exhaust"))
    m.add(ellipsoid("canopy", (0, 1.1, -3.9), (0.6, 0.62, 2.0), "glass"))
    for a in (45, 135, 225, 315):
        m.add(fin(f"fin{a}", a, [(1.1, 0.4), (1.1, 5.4), (4.2, 7.6), (4.2, 4.6)], "navy", 0.34, 0.14))
        r = math.radians(a)
        x, y = 4.2 * math.sin(r), 4.2 * math.cos(r)
        m.add(cylinder_between("gun", (x, y, 1.6), (x, y, 7.6), 0.24, "gold", 10, radius_b=0.3))
    return m


def cartel_freighter():
    """Nebula Cartel freighter, ~50 m: a bulbous pear-shaped hull, strapped cargo pods,
    stubby fins and one big bell."""
    m = Model("cartel_freighter", CARTEL, FIGHTER + 1000)
    prof = ogive(-25, -14, 8.5, 5, "hull") + [(-8, 10.5, "hull"), (-1, 11.0, "brass"), (0, 11.3, "brass"),
                                              (1.0, 11.0, "hull"), (8, 9.5, "hull"), (14, 6.5, "hull"),
                                              (17, 5.0, "brass"), (18, 4.6, "brass")]
    m.add(lathe("hull", prof, "hull", 20, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 17.5, 7, 3.6, 5.6, 18, "brass", "dark", "exhaust"))
    m.add(box("bridge", -2.2, 2.2, 7.8, 11.4, -16, -9, "brown"))
    m.add(box("bridge_glass", -1.9, 1.9, 10.0, 10.9, -16.3, -15.9, "glass"))
    for a in (60, 180, 300):
        m.add(fin(f"fin{a}", a, [(5.5, 7), (5.5, 16), (11.5, 20), (11.5, 16.5)], "brown", 0.9, 0.5))
    pod_prof = ogive(-9, -6, 2.4, 3, "mustard") + [(-6, 2.5, "mustard"), (6, 2.5, "mustard")] + \
        [(z, r, "mustard") for z, r, _ in ogive(9, 6, 2.4, 3, "mustard")[::-1][1:]]
    for a in (90, 270, 135, 225):
        r = math.radians(a)
        rad = 11.6 if a in (90, 270) else 10.6
        c = (rad * math.sin(r), rad * math.cos(r), -1.0)
        m.add(lathe("pod", pod_prof, "mustard", 12).transformed(IDENTITY, c))
        for zz in (-4.0, 3.0):
            m.add(torus("strap", 2.55, 0.25, "brown", 12, 4).transformed(IDENTITY, add(c, (0, 0, zz))))
    return m


def prospector_hauler():
    """Belt Prospectors ore hauler, ~30 m: a boxy hull with a cab, an ore hopper, four
    corner thrusters and a big drill nose."""
    m = Model("prospector_hauler", PROSPECTOR, FIGHTER)
    m.add(box("hull", -5, 5, -3.5, 3.5, -7, 11, "hull", uv_scale=1 / 8))
    m.add(box("cab", -3.4, 3.4, 3.5, 6.0, -6.5, -1.5, "hull", uv_scale=1 / 8))
    m.add(box("cab_glass", -3.0, 3.0, 4.3, 5.5, -6.8, -6.4, "glass"))
    hopper = [(-4.6, 0), (4.6, 0), (3.6, 3.8), (-3.6, 3.8)]
    m.add(prism("hopper", hopper, 9.0, "grey", origin=(0, 3.5, 5.5), s_axis=(1, 0, 0), t_axis=(0, 1, 0)))
    m.add(box("ore", -3.4, 3.4, 6.9, 7.6, 1.4, 9.6, "dark"))
    for x0, x1 in ((-5.4, -5.0), (5.0, 5.4)):  # hazard rails along the sides
        m.add(box("rail", x0, x1, -1.0, 1.0, -6.5, 10.5, "orange"))
    # Drill: a stepped cone of grinding rings ending in a point.
    drill = [(-7.2, 3.2, "grey"), (-8.4, 3.0, "steel")]
    z, r = -8.4, 3.0
    for i in range(5):
        drill += [(z - 0.9, r * 0.82, "steel"), (z - 0.9, r * 0.62, "steel")]
        z, r = z - 0.9, r * 0.62
    drill += [(z - 1.6, 0.0, "steel")]
    m.add(lathe("drill", drill[::-1], "steel", 12, smooth=False))
    m.add(box("drill_mount", -3.8, 3.8, -3.0, 3.0, -7.6, -6.9, "grey"))
    for x in (-3.6, 3.6):
        for y in (-2.2, 2.2):
            m.add(cylinder_between("pod", (x, y, 9.0), (x, y, 12.5), 1.1, "grey", 10))
            m.add(bell("thruster", 12.4, 2.4, 0.8, 1.25, 10, "steel", "dark", "exhaust").transformed(IDENTITY, (x, y, 0)))
    for x in (-4.0, 4.0):
        m.add(cylinder_between("lamp", (x, 2.9, -7.0), (x, 2.9, -7.6), 0.45, "glass", 8))
    return m


def hotrod():
    """Black Comet raider, ~10 m: a stubby hot-rod rocket with flame paint,
    chrome side pipes, thick curved tail fins tied by a ring, and an oversized exhaust."""
    m = Model("hotrod", RAIDER, FIGHTER)
    prof = ogive(-5.0, -2.8, 0.9, 5, "chrome", power=0.8) + [(-2.8, 0.95, "hull"), (-1.0, 1.08, "hull"), (0.6, 1.18, "hull"),
                                                 (1.8, 1.2, "hull"), (2.8, 1.08, "chrome"), (3.2, 0.96, "chrome")]
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 3.0, 2.0, 0.9, 1.68, 18, "chrome", "dark", "exhaust"))
    m.add(ellipsoid("canopy", (0, radius_at(prof, -1.2) * 0.8, -1.2), (0.55, 0.52, 1.05), "glass"))
    tip = 2.7
    m.add(curved_fin("fin_top", 0, (0.88, 0.0, 2.8), (tip, 3.6, 4.7), "flame", 0.34, 0.12))
    for a in (125, 235):
        m.add(curved_fin(f"fin{a}", a, (0.88, 0.2, 2.9), (tip - 0.3, 3.8, 4.8), "black", 0.34, 0.12))
    m.add(fin_ring(radius_at(prof, 2.4), tip, 2.4, width=0.13, segments=20))
    for k, y in enumerate((-0.15, -0.5)):  # side exhaust pipes
        pipe = cylinder_between("pipe", (0.95, y, -2.3 + k * 0.4), (1.45, y - 0.1, 2.6), 0.135, "chrome", 6)
        end = bell("pipe_tip", 0, 0.5, 0.135, 0.22, 6, "chrome", "dark", "exhaust").transformed(
            IDENTITY, (1.45, y - 0.1, 2.55))
        m.add_mirrored_x(pipe)
        m.add_mirrored_x(end)
    y = -radius_at(prof, -2.0) * 0.98
    for p in gun("gun", (0, y, -1.4), (0, y, -4.4), 0.12, "chrome", "flame"):
        m.add(p)
    return m


# ---------------------------------------------------------------------------------------
# Stations and rocks
# ---------------------------------------------------------------------------------------

def horizontal(deg):
    """A horizontal unit direction, 0 degrees = the nose (-Z), 90 = +X."""
    r = math.radians(deg)
    return (math.sin(r), 0.0, -math.cos(r))


def slot(name, at, normal, size=1.0):
    """An attachment point: a group `slot_<name>` holding one small square face centred
    on the mount point and wound counter-clockwise seen from `normal`, so its face normal
    is the direction the mounted module's -Z (its front) will point. The engine does
    not draw it, and it is not a solid, so it is marked open (`closed=False`): the
    validator still checks it for degeneracy but not for closure or volume, and debris
    cutting leaves it out."""
    h = size / 2
    quad = Face("slot", [(-h, -h, 0.0), (h, -h, 0.0), (h, h, 0.0), (-h, h, 0.0)])
    return Part(name, [quad], closed=False).transformed(frame_from_z(normal), at)


def guard_station():
    """Guard station, ~300 m tall: an art-deco spire with setback tiers, buttress fins,
    a habitat ring on spokes and four docking arms."""
    m = Model("guard_station", dict(STATION, **SLOT), CAPITAL)
    # (Both ends of the spire are flat: the gun platforms.)
    prof = [(-131, 0.0, "chrome"), (-131, 6.5, "chrome"), (-127, 6.5, "red"), (-124, 5, "chrome"), (-120, 6, "chrome"), (-95, 16, "hull"), (-70, 26, "hull"), (-55, 30, "chrome"),
            (-52, 32, "chrome"), (-49, 30, "hull"), (-10, 30, "hull"), (-8, 31.5, "chrome"), (-5, 31.5, "chrome"),
            (-5, 25, "hull"), (30, 25, "hull"), (30, 27, "chrome"), (32, 27, "chrome"), (32, 19, "hull"),
            (60, 19, "hull"), (60, 20.5, "chrome"), (62, 20.5, "chrome"), (62, 13, "hull"), (85, 13, "hull"),
            (85, 14, "chrome"), (87, 14, "chrome"), (87, 7, "hull"), (100, 7, "teal"), (104, 5, "chrome"),
            (124, 4.2, "chrome"), (127, 6.5, "red"), (131, 6.5, "chrome"), (131, 0.0, "chrome")]
    # Parts are tagged (see T) for the construction stages; tags do not change the mesh.
    m.add(T(upright(lathe("tower", prof, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=4)),
            "column", (0, -131, 0), (0, 131, 0), 32))
    for a in (45, 135, 225, 315):  # deco buttress fins
        m.add(fin(f"buttress{a}", a, [(12, -60), (12, 80), (24, 72), (38, -10), (38, -50)], "red", 3.0, 3.0,
                  root_s=13, axis="y"))
    # The energy focuser, as on the back of every Guard rocket: white rings held by four red
    # fins, which run the height of the tapering foot and come to a point half way.
    for a in (0, 90, 180, 270):
        m.add(fin(f"focuser{a}", a, [(4, -119), (24, -50), (30, -50), (66, -82), (66, -88), (7, -119)], "red", 5.0,
                  2.0, root_s=30, axis="y"))
    for at, y in ((41, -67), (53, -85), (35, -103)):
        hoop = torus("focuser_ring", at, 1.5, "white", 40, 6).transformed(scale_m(1, 1, 2.4))
        m.add(upright(hoop, y=y))
    m.add(T(upright(torus("ring", 115, 7, "hull", 40, 8, uv=(0, 6, 0, 1)), y=-25), "ring", (0, -25, 0), 115, 14))
    for a in (0, 90, 180, 270):
        r = math.radians(a)
        d = (math.sin(r), 0, -math.cos(r))
        p0, p1 = add(mul(d, 28), (0, -25, 0)), add(mul(d, 110), (0, -25, 0))
        m.add(T(cylinder_between("spoke", p0, p1, 3.0, "chrome", 8), "column", p0, p1, 3.0))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        d = (math.sin(r), 0, -math.cos(r))
        root = add(mul(d, 22), (0, 45, 0))
        tip = add(mul(d, 75), (0, 45, 0))
        m.add(T(cylinder_between("arm", root, tip, 3.5, "cream", 8), "column", root, tip, 3.5))
        c0, c1 = add(tip, (0, -9, 0)), add(tip, (0, 8, 0))
        m.add(T(cylinder_between("cradle", c0, c1, 10, "red", 16), "column", c0, c1, 10))
        m.add(T(cylinder_between("cradle_light", add(tip, (0, 8, 0)), add(tip, (0, 10, 0)), 5.5, "lights", 12), "detail"))
    m.add(T(upright(torus("beacon", 5.2, 0.9, "lights", 20, 6), 116), "detail"))
    # Module mounts. Turret 1 at the top of the spire and 2 at the bottom, 3-6 on the outer
    # rim of the habitat ring (between the spokes' outer ends, at torus vertices so they sit
    # exactly on the surface), hangar bays on the outer faces of the four pods at the ends of
    # the arms, shields on the upper spire tier.
    m.add(slot("slot_turret1", (0, 131, 0), (0, 1, 0)))
    m.add(slot("slot_turret2", (0, -131, 0), (0, -1, 0)))
    for k, a in enumerate((0, 90, 180, 270)):
        d = horizontal(a)
        m.add(slot(f"slot_turret{k + 3}", add(mul(d, 122), (0, -25, 0)), d))
    for k, a in enumerate((45, 225, 135, 315)):
        d = horizontal(a)
        m.add(slot(f"slot_bay{k + 1}", add(mul(d, 84.5), (0, 45, 0)), d))
    for k, a in enumerate((90, 270)):
        d = horizontal(a)
        m.add(slot(f"slot_shield{k + 1}", add(mul(d, 13), (0, 72, 0)), d))
    # Berths for a base's other modules: eight round each of the two lower tiers of the
    # spire, between the spokes and the buttress fins.
    for k in range(16):
        d = horizontal(22.5 + 45 * (k % 8))
        r, y = (29.5, -40) if k < 8 else (24.6, 14)
        m.add(slot(f"slot_dock{k + 1}", add(mul(d, r), (0, y, 0)), d))
    return m


def dominion_outpost():
    """Dominion outpost, ~200 m: a squat black hub bristling with spikes, pods on struts
    and a glowing ring."""
    m = Model("dominion_outpost", dict(DOMINION, **SLOT), CAPITAL)
    m.add(upright(sphere("hub", 32, "hull", 28, 12, uv=(0, 1, 0, 1), u_repeat=4).transformed(scale_m(1, 1, 0.7))))
    m.add(upright(torus("glow_ring", 38, 2.5, "glow", 40, 6)))
    m.add(upright(torus("ring_frame", 38, 3.2, "black", 40, 4), y=-3.5))
    for k in range(8):
        a = 2 * math.pi * k / 8
        d = (math.sin(a), 0, -math.cos(a))
        m.add(cylinder_between("spike", mul(d, 28), mul(d, 100 if k % 2 == 0 else 75), 4.0, "black", 6, radius_b=0.0))
    m.add(cylinder_between("spike", (0, -18, 0), (0, -80, 0), 5.0, "black", 6, radius_b=0.0))
    for k in range(6):
        a = 2 * math.pi * (k + 0.5) / 6
        up = 1 if k % 2 == 0 else -1
        d = norm((math.sin(a), 0.55 * up, -math.cos(a)))
        root, tip = mul(d, 26), mul(d, 62)
        m.add(cylinder_between("strut", root, tip, 2.0, "chrome", 6))
        m.add(sphere("pod", 9.0, "violet", 14, 7).transformed(IDENTITY, tip))
        m.add(torus("pod_band", 9.1, 0.8, "glow", 16, 4).transformed(IDENTITY, tip))
    m.add(upright(dome("crown", 21.5, 10, 9, "dome", 20)))
    # Module mounts: six pods on the hub's surface between the spikes and struts,
    # alternately 25 degrees above and below the equator, facing along the surface
    # normal; one shield mount on the crown's apex (the top is left clear for it).
    a_r, b_r = 32.0, 32.0 * 0.7  # the hub's equatorial and polar radii
    for k in range(6):
        el = math.radians(25 if k % 2 == 0 else -25)
        h = horizontal(60 * k)
        d = (h[0] * math.cos(el), math.sin(el), h[2] * math.cos(el))
        # The ray along d meets the ellipsoid x^2/a^2 + y^2/b^2 + z^2/a^2 = 1 at t:
        t = 1 / math.sqrt((d[0] ** 2 + d[2] ** 2) / a_r ** 2 + d[1] ** 2 / b_r ** 2)
        p = mul(d, t)
        normal = norm((p[0] / a_r ** 2, p[1] / b_r ** 2, p[2] / a_r ** 2))  # the gradient
        m.add(slot(f"slot_pod{k + 1}", p, normal))
    m.add(slot("slot_shield1", (0, 30.5, 0), (0, 1, 0)))
    return m


def dominion_minehead():
    """Dominion mining station, ~170 m: a black hub under a violet crown, an ore drum on a
    gantry to either side, and a crusher with a glowing throat hanging below it on three legs."""
    m = Model("dominion_minehead", dict(DOMINION, **SLOT), CAPITAL)
    m.add(upright(sphere("hub", 26, "hull", 26, 12, uv=(0, 1, 0, 1), u_repeat=3).transformed(scale_m(1, 1, 0.75))))
    m.add(upright(dome("crown", 0, 16, 9, "violet", 20), y=15))
    m.add(upright(torus("belt", 26.5, 2.0, "chrome", 34, 6)))
    for s in (-1, 1):
        for z in (-9, 9):
            m.add(cylinder_between("gantry", (s * 20, 0, z), (s * 48, 0, z), 1.8, "chrome", 8))
        prof = [(-26, 6, "black"), (-23, 13, "chrome"), (-21, 15, "hull"), (21, 15, "hull"), (23, 13, "chrome"), (26, 6, "black")]
        m.add(lathe("drum", prof, "hull", 22, uv=(0, 1, 0, 1), u_repeat=3).transformed(IDENTITY, (s * 62, 0, 0)))
        for z in (-12, 0, 12):
            m.add(torus("hoop", 15.3, 0.9, "violet", 24, 5).transformed(IDENTITY, (s * 62, 0, z)))
        m.add(cylinder_between("jib", (s * 62, 14, 0), (s * 40, 44, -14), 1.4, "chrome", 8, radius_b=0.7))
        m.add(sphere("lamp", 2.2, "glow", 10, 6).transformed(IDENTITY, (s * 40, 44, -14)))
    m.add(upright(torus("throat", 15, 4.0, "chrome", 28, 8), y=-52))
    m.add(upright(torus("throat_glow", 11, 1.6, "glow", 28, 6), y=-51))
    for a in (30, 150, 270):
        d = horizontal(a)
        m.add(cylinder_between("leg", add(mul(d, 15), (0, -12, 0)), add(mul(d, 15), (0, -52, 0)), 1.8, "black", 8))
        m.add(cylinder_between("tooth", add(mul(d, 14), (0, -54, 0)), add(mul(d, 8), (0, -70, 0)), 3.0, "violet", 7, radius_b=0.2))
    # Module mounts: four pods round the hub between the gantries, one shield mount on the crown.
    a_r, b_r = 26.0, 26.0 * 0.75
    for k, a in enumerate((35, 145, 215, 325)):
        el = math.radians(28 if k % 2 == 0 else -28)
        h = horizontal(a)
        d = (h[0] * math.cos(el), math.sin(el), h[2] * math.cos(el))
        t = 1 / math.sqrt((d[0] ** 2 + d[2] ** 2) / a_r ** 2 + d[1] ** 2 / b_r ** 2)
        p = mul(d, t)
        m.add(slot(f"slot_pod{k + 1}", p, norm((p[0] / a_r ** 2, p[1] / b_r ** 2, p[2] / a_r ** 2))))
    m.add(slot("slot_shield1", (0, 24.0, 0), (0, 1, 0)))
    return m


def cosmium_asteroid():
    """A ~120 m asteroid with clusters of glowing cosmium crystals. The rock is a rough
    icosphere; each crystal is a six-sided lathe with a pointed tip, rooted inside it."""
    m = Model("cosmium_asteroid", ROCK, 2500)
    rock = icosphere("rock", 44, "rock", 2, rough=0.16, seed=7, uv=True).transformed(scale_m(1.1, 0.78, 0.92))
    m.add(rock)
    rng = random.Random(11)
    for c in range(6):
        centre = norm((rng.uniform(-1, 1), rng.uniform(-0.7, 1), rng.uniform(-1, 1)))
        for k in range(4):
            d = norm(add(centre, (rng.uniform(-0.3, 0.3), rng.uniform(-0.3, 0.3), rng.uniform(-0.3, 0.3))))
            L = rng.uniform(10, 22)
            r = L * rng.uniform(0.16, 0.22)
            base = (d[0] * 24, d[1] * 18, d[2] * 22)  # well inside the rock
            tip = add(base, mul(d, 26 + L))
            crystal = lathe("crystal", [(0, r), (26 + L * 0.75, r * 1.1), (26 + L, 0.0)], "crystal", 6, smooth=False)
            m.add(crystal.transformed(frame_from_z(sub(tip, base)), base))
    return m


def chunks():
    """Generic rubble, 1-3 m: a rock, a torn hull plate and a jagged lump of metal."""
    out = []
    a = Model("chunk1", ROCK, 400)
    a.add(icosphere("rock", 0.75, "rock", 1, rough=0.3, seed=21, uv=True).transformed(scale_m(1.3, 0.8, 1.0)))
    out.append(a)
    b = Model("chunk2", ROCK, 400)
    rng = random.Random(22)
    outline = []
    for k in range(11):
        ang = 2 * math.pi * k / 11
        rad = (1.3 if k % 2 == 0 else 0.8) * rng.uniform(0.85, 1.15)
        outline.append((rad * math.cos(ang) * 1.2, rad * math.sin(ang) * 0.8))
    b.add(prism("plate", outline, 0.14, "metal", s_axis=(1, 0, 0), t_axis=norm((0, 0.3, 1))))
    out.append(b)
    c = Model("chunk3", ROCK, 400)
    c.add(icosphere("lump", 0.6, "metal", 0, rough=0.45, seed=23).transformed(scale_m(1.6, 0.9, 1.1)))
    out.append(c)
    return out


# ---------------------------------------------------------------------------------------
# Station modules. Each stands on its base at the origin and extends along -Z: the
# engine turns the module so its -Z follows the slot's normal, out of the hull.
# Lathe profiles here run from the base (z = 0) toward -Z; `lathe` notices the reversed
# direction and turns the surface the right way out.
# ---------------------------------------------------------------------------------------

def guard_turret():
    """Guard turret, ~6 m: a stepped round base, a fluted drum with deco fins and twin
    ray guns pointing straight out."""
    m = Model("guard_turret", GUARD_TURRET, FIGHTER)
    prof = [(0.0, 2.8, "chrome"), (-0.35, 2.8, "chrome"), (-0.4, 2.5, "red"), (-0.9, 2.5, "red"), (-0.95, 2.2, "chrome"),
            (-1.2, 2.2, "hull"), (-2.6, 2.0, "hull"), (-3.0, 1.6, "chrome"), (-3.3, 1.0, "chrome"), (-3.4, 0.0, "chrome")]
    m.add(lathe("base", prof, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    for a in (45, 135, 225, 315):
        m.add(fin(f"fin{a}", a, [(1.9, -1.2), (1.9, -2.8), (2.9, -2.4), (2.9, -1.4)], "red", 0.2, 0.12))
    for x in (-0.75, 0.75):
        m.add(cylinder_between("mantlet", (x, 0, -2.6), (x, 0, -3.6), 0.45, "red", 10))
        for p in gun("gun", (x, 0, -3.6), (x, 0, -6.0), 0.2, "chrome", "teal", 0.32, 8):
            m.add(p)
    return m


def guard_shield_generator():
    """Guard shield generator, ~8 m: a chrome dome on a drum, crowned by a mast wound
    with a tapering coil and a glowing teal ball."""
    m = Model("guard_shield_generator", GUARD_SHIELD, FIGHTER)
    drum = [(0.0, 3.2, "chrome"), (-0.4, 3.2, "red"), (-1.2, 3.0, "hull"), (-1.3, 3.0, "hull")]
    m.add(lathe("drum", drum, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    m.add(dome("dome", 1.25, 2.9, 2.6, "chrome", 20, 5).transformed(scale_m(1, 1, -1)))
    m.add(cylinder_between("mast", (0, 0, -3.6), (0, 0, -7.2), 0.25, "chrome", 8))
    for k in range(5):  # the coil: rings shrinking toward the tip
        z = -4.0 - k * 0.65
        m.add(torus("coil", 1.2 - k * 0.18, 0.12, "red" if k % 2 == 0 else "chrome", 16, 4).transformed(IDENTITY, (0, 0, z)))
    m.add(sphere("ball", 0.55, "teal", 10, 5).transformed(IDENTITY, (0, 0, -7.5)))
    return m


def dominion_turret_pod():
    """Dominion turret pod, ~7 m: a violet orb on a black collar with a death-ray
    emitter pointing straight out."""
    m = Model("dominion_turret_pod", DOMINION_TURRET, FIGHTER)
    m.add(lathe("collar", [(0.0, 2.2, "black"), (-0.6, 2.0, "black"), (-1.0, 1.4, "black"), (-1.0, 0.0, "black")],
                "black", 16))
    m.add(sphere("orb", 2.6, "hull", 18, 9, uv=(0, 1, 0, 1), u_repeat=2).transformed(IDENTITY, (0, 0, -3.2)))
    m.add(torus("band", 2.62, 0.18, "glow", 24, 4).transformed(IDENTITY, (0, 0, -3.2)))
    m.add(cylinder_between("emitter_base", (0, 0, -5.4), (0, 0, -6.0), 0.75, "black", 10, radius_b=0.45))
    for p in gun("ray", (0, 0, -6.0), (0, 0, -7.0), 0.25, "chrome", "glow", 0.42, 8):
        m.add(p)
    for a in (0, 120, 240):  # three short spikes around the orb
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        b = add(mul(d, 2.3), (0, 0, -3.6))
        m.add(cylinder_between("spike", b, add(add(mul(d, 3.6), (0, 0, -4.6)), (0, 0, 0)), 0.2, "black", 6, radius_b=0.0))
    return m


def dominion_shield_pod():
    """Dominion shield pod, ~8 m: an acid-green glowing sphere held in a cage of bars
    between two rings, with a spike on top."""
    m = Model("dominion_shield_pod", DOMINION_SHIELD, FIGHTER)
    m.add(lathe("collar", [(0.0, 2.4, "black"), (-0.5, 2.2, "black"), (-1.0, 1.6, "black"), (-1.0, 0.0, "black")],
                "black", 16))
    m.add(sphere("core", 2.7, "hull", 18, 9, uv=(0, 1, 0, 1), u_repeat=2).transformed(IDENTITY, (0, 0, -4.4)))
    for z in (-1.4, -7.4):
        m.add(torus("cage_ring", 3.0, 0.2, "violet", 20, 4).transformed(IDENTITY, (0, 0, z)))
    for k in range(6):
        a = math.radians(60 * k)
        d = (math.sin(a), math.cos(a), 0)
        m.add(cylinder_between("cage_bar", add(mul(d, 3.0), (0, 0, -1.4)), add(mul(d, 3.0), (0, 0, -7.4)), 0.16, "chrome", 6))
    m.add(lathe("cap", [(-7.2, 1.2, "violet"), (-7.6, 0.9, "violet"), (-7.6, 0.0, "violet")], "violet", 12))
    m.add(cylinder_between("spike", (0, 0, -7.5), (0, 0, -8.6), 0.35, "black", 6, radius_b=0.0))
    return m


# ---------------------------------------------------------------------------------------
# Probes
# ---------------------------------------------------------------------------------------

def sky_eye_probe():
    """Guard sensor probe, ~6 m: a polished sphere trailing four long swept antennas,
    with a small dish and feed horn on the nose."""
    m = Model("sky_eye_probe", dict(GUARD, hull=((1, 1, 1), "sky_eye_probe.png")), FIGHTER)
    m.add(sphere("body", 0.9, "hull", 16, 8, uv=(0, 1, 0, 1), u_repeat=2))
    for sx in (-1, 1):
        for sy in (-1, 1):
            d = norm((sx * 0.35, sy * 0.35, 1.0))
            m.add(cylinder_between("antenna", mul(d, 0.8), mul(d, 4.6), 0.035, "chrome", 5, radius_b=0.015))
            m.add(sphere("antenna_root", 0.09, "red", 6, 3).transformed(IDENTITY, mul(d, 0.88)))
    m.add(cylinder_between("dish_stem", (0, 0, -0.8), (0, 0, -1.35), 0.08, "chrome", 6))
    m.add(lathe("dish", [(-1.3, 0.0, "cream"), (-1.6, 0.75, "chrome"), (-1.68, 0.72, "cream"), (-1.42, 0.0, "cream")],
                "cream", 16, crease=30))
    m.add(cylinder_between("feed", (0, 0, -1.4), (0, 0, -2.1), 0.05, "chrome", 5))
    m.add(sphere("feed_tip", 0.08, "teal", 6, 3).transformed(IDENTITY, (0, 0, -2.12)))
    return m


def jammer_buoy():
    """Dominion jamming buoy, ~5 m: a spiked violet and black orb split around a
    glowing acid-green core, inside a striped ring on three struts."""
    m = Model("jammer_buoy", dict(DOMINION, hull=((1, 1, 1), "jammer_buoy.png")), FIGHTER)
    m.add(sphere("core", 1.3, "glow", 14, 7))
    upper = dome("shell", 0.25, 1.5, 1.35, "hull", 18, 4, uv=(0, 1, 0.5, 1))
    m.add(upper.transformed(Z_TO_Y))
    m.add(upper.transformed(Z_TO_Y).transformed(scale_m(1, -1, 1)))  # the mirrored lower half
    ring = torus("ring", 2.6, 0.16, "hull", 32, 5, uv=(0, 8, 0, 0.2))
    m.add(upright(ring))
    for a in (0, 120, 240):
        d = horizontal(a)
        m.add(cylinder_between("strut", mul(d, 1.2), mul(d, 2.5), 0.07, "chrome", 5))
    for d in ((0, 1, 0), (0, -1, 0), norm((1, 0.9, 1)), norm((-1, 0.9, -1)), norm((1, -0.9, -1)), norm((-1, -0.9, 1))):
        m.add(cylinder_between("spike", mul(d, 1.2), mul(d, 2.5), 0.16, "black", 6, radius_b=0.0))
    return m


# ---------------------------------------------------------------------------------------
# Logistics: Guard facilities, the supply clipper and its cargo pod
# ---------------------------------------------------------------------------------------
#
# Facility parts carry a `tag` describing their rough shape, which the construction
# stages below use to put scaffolding where the part will be:
#   ("column", a, b, r) - something round of radius r from point a to point b;
#   ("ring", centre, R, h) - a horizontal ring of radius R and height h;
#   ("box", lo, hi)     - an axis-aligned block;
#   ("base",)           - present from the start (the anchoring asteroid);
#   ("detail",)         - fitted last (domes, dishes, antennas, lamps).
# Untagged parts are small hull pieces: built, but never scaffolded.

def T(part, *tag):
    """Tags a part (see above) and returns it, so a builder can write m.add(T(...))."""
    part.tag = tag
    return part


def facility_mats(texture):
    return dict(STATION, hull=((1, 1, 1), texture), rock=((1, 1, 1), "asteroid_rock.png"),
                ore=((0.22, 0.2, 0.18), None), glass=((0.75, 0.92, 1.0), None), **SLOT)


def ring_slot(m, name, R, y, deg):
    d = horizontal(deg)
    m.add(slot(name, add(mul(d, R), (0, y, 0)), d))


def mining_facility():
    """Guard ore refinery, ~200 m: a refinery tower anchored in an asteroid, three
    drilling derricks, three ore hoppers on legs feeding conveyor booms, and a docking
    cradle on a long arm."""
    m = Model("mining_facility", facility_mats("mining_facility.png"), CAPITAL)
    rock = icosphere("rock", 46, "rock", 2, rough=0.15, seed=31, uv=True).transformed(scale_m(1.2, 0.7, 1.0), (0, -10, 0))
    m.add(T(rock, "base"))
    prof = [(10, 16, "hull"), (20, 16, "chrome"), (22, 18, "chrome"), (24, 18, "hull"), (24, 15, "hull"), (70, 15, "chrome"),
            (70, 17, "chrome"), (72, 17, "hull"), (72, 13, "hull"), (100, 13, "chrome"), (100, 15, "chrome"),
            (102, 15, "hull"), (102, 11, "hull"), (112, 11, "chrome"), (114, 9, "chrome")]
    m.add(T(upright(lathe("tower", prof, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3)),
            "column", (0, 10, 0), (0, 114, 0), 18))
    for k, a in enumerate((0, 120, 240)):
        c = mul(horizontal(a), 48)
        hop = [(28, 0.0, "chrome"), (30, 3, "red"), (46, 12, "hull"), (60, 12, "chrome"), (61, 12.8, "chrome"),
               (62, 12.8, "ore"), (62, 0.0, "ore")]
        m.add(T(upright(lathe("hopper", hop, "hull", 16, uv=(0, 1, 0, 1), uv_mode="around"), x=c[0], z=c[2]),
                "column", (c[0], 28, c[2]), (c[0], 62, c[2]), 13))
        for b in (0, 120, 240):
            leg = add(c, mul(horizontal(b + 60), 9))
            m.add(cylinder_between("leg", add(leg, (0, 44, 0)), add(leg, (0, -4, 0)), 1.2, "chrome", 6))
        top = add(c, (0, 62, 0))
        end = add(mul(horizontal(a), 15), (0, 88, 0))
        m.add(T(cylinder_between("conveyor", top, end, 2.4, "red", 4), "column", top, end, 3))
        m.add(T(sphere("hopper_lamp", 1.6, "lights", 8, 4).transformed(IDENTITY, add(top, (0, 2, 0))), "detail"))
    for a in (60, 180, 300):  # drilling derricks: square tapered towers over drill pipes
        c = mul(horizontal(a), 30)
        der = lathe("derrick", [(12, 7, "red"), (70, 1.6, "chrome"), (75, 1.6, "chrome")], "red", 4, phase=45,
                    smooth=False)
        m.add(T(upright(der, x=c[0], z=c[2]), "column", (c[0], 12, c[2]), (c[0], 75, c[2]), 7))
        m.add(cylinder_between("drill_pipe", add(c, (0, 14, 0)), add(c, (0, -12, 0)), 1.0, "chrome", 6))
        m.add(T(sphere("derrick_lamp", 1.2, "lights", 8, 4).transformed(IDENTITY, add(c, (0, 77, 0))), "detail"))
    arm_a, arm_b = (14, 106, 0), (92, 106, 0)
    m.add(T(cylinder_between("dock_arm", arm_a, arm_b, 3.5, "cream", 8), "column", arm_a, arm_b, 3.5))
    m.add(T(box("cradle", 84, 102, 96, 100, -12, 12, "red"), "box", (84, 96, -12), (102, 100, 12)))
    for z0 in (-12, 9):
        m.add(T(box("cradle_side", 84, 102, 100, 110, z0, z0 + 3, "red"), "box", (84, 100, z0), (102, 110, z0 + 3)))
    m.add(T(cylinder_between("mast", (92, 110, 0), (92, 128, 0), 0.6, "chrome", 6), "detail"))
    m.add(T(sphere("beacon", 1.8, "lights", 8, 4).transformed(IDENTITY, (92, 129, 0)), "detail"))
    for k, a in enumerate((45, 135, 225, 315)):
        ring_slot(m, f"slot_turret{k + 1}", 13, 86, a)
    m.add(slot("slot_shield1", (0, 114, 0), (0, 1, 0)))
    return m


def research_station():
    """Guard observatory, ~180 m: a hub with a telescope dome and its tube, two
    laboratory rings on spokes, and three radio dishes on the outer ring."""
    m = Model("research_station", facility_mats("research_station.png"), CAPITAL)
    prof = [(-60, 6, "chrome"), (-40, 10, "chrome"), (-22, 22, "hull"), (-20, 26, "chrome"), (-17, 26, "hull"),
            (-17, 24, "hull"), (17, 24, "chrome"), (17, 26, "chrome"), (20, 26, "hull"), (22, 20, "hull"), (24, 18, "hull")]
    m.add(T(upright(lathe("hub", prof, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3)),
            "column", (0, -60, 0), (0, 24, 0), 26))
    m.add(T(upright(torus("lab_ring", 75, 6, "hull", 36, 8, uv=(0, 8, 0, 1))), "ring", (0, 0, 0), 75, 12))
    for a in (30, 90, 150, 210, 270, 330):
        p0, p1 = mul(horizontal(a), 24), mul(horizontal(a), 69.5)
        m.add(T(cylinder_between("spoke", p0, p1, 2.5, "chrome", 8), "column", p0, p1, 2.5))
    m.add(T(upright(torus("lab_ring2", 45, 4, "hull", 28, 6, uv=(0, 5, 0, 1)), y=-35), "ring", (0, -35, 0), 45, 8))
    for a in (0, 90, 180, 270):
        p0, p1 = add(mul(horizontal(a), 17), (0, -35, 0)), add(mul(horizontal(a), 41.5), (0, -35, 0))
        m.add(T(cylinder_between("spoke2", p0, p1, 1.8, "chrome", 6), "column", p0, p1, 1.8))
    # Observatory: a drum, a dome and the telescope tube poking out of its slit.
    m.add(T(upright(lathe("dome_drum", [(23, 17, "cream"), (32, 17, "chrome"), (33, 16, "chrome")], "cream", 24)), "detail"))
    m.add(T(upright(dome("dome", 32.5, 16, 14, "chrome", 24, 5)), "detail"))
    m.add(T(cylinder_between("telescope", (0, 40, 0), (11, 68, -13), 3.6, "cream", 12), "detail"))
    m.add(T(cylinder_between("telescope_ring", (8.2, 61, -9.7), (9.0, 63, -10.6), 4.2, "red", 12), "detail"))
    for a in (0, 120, 240):  # radio dishes on masts, tilted outward
        base = add(mul(horizontal(a), 75), (0, 5, 0))
        top = add(base, (0, 16, 0))
        m.add(T(cylinder_between("dish_mast", base, top, 0.9, "chrome", 6), "detail"))
        aim = norm(add(mul(horizontal(a), 0.6), (0, 1, 0)))
        dish = lathe("dish", [(0.0, 0.0, "cream"), (2.6, 9.0, "chrome"), (3.2, 8.6, "cream"), (0.6, 0.0, "cream")],
                     "cream", 16, crease=30)
        m.add(T(dish.transformed(frame_from_z(aim), top), "detail"))
        m.add(T(cylinder_between("feed", top, add(top, mul(aim, 7)), 0.3, "chrome", 5), "detail"))
    for k, a in enumerate((60, 180, 300)):
        ring_slot(m, f"slot_turret{k + 1}", 81, 0, a)
    m.add(slot("slot_shield1", (0, -60, 0), (0, -1, 0)))
    return m


def manufacturing_center():
    """Guard orbital factory, ~250 m long: a spine with two smelter drums, side cargo
    bays, and two assembly gantries around a rocket hull under construction."""
    m = Model("manufacturing_center", facility_mats("manufacturing_center.png"), CAPITAL)
    spine = [(-125, 10, "chrome"), (-121, 12, "hull"), (-100, 12, "chrome"), (-99, 13.5, "chrome"), (-97, 13.5, "hull"),
             (-96, 12, "hull"), (96, 12, "chrome"), (97, 13.5, "chrome"), (99, 13.5, "hull"), (100, 12, "hull"),
             (121, 12, "chrome"), (125, 10, "chrome")]
    m.add(T(lathe("spine", spine, "hull", 16, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2),
            "column", (0, 0, -125), (0, 0, 125), 13.5))
    drum1 = [(-84, 18, "chrome"), (-80, 30, "hull"), (-62, 30, "chrome"), (-61, 31.5, "chrome"), (-59, 31.5, "hull"),
             (-58, 30, "hull"), (-40, 30, "chrome"), (-36, 18, "chrome")]
    m.add(T(lathe("smelter1", drum1, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3),
            "column", (0, 0, -84), (0, 0, -36), 31.5))
    drum2 = [(-24, 16, "chrome"), (-20, 26, "hull"), (16, 26, "chrome"), (20, 16, "chrome")]
    m.add(T(lathe("smelter2", drum2, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3),
            "column", (0, 0, -24), (0, 0, 20), 26))
    m.add(T(torus("furnace_glow", 26.2, 1.2, "exhaust", 32, 4).transformed(IDENTITY, (0, 0, 10)), "detail"))
    for sx in (-1, 1):  # cargo bays either side
        lo, hi = (min(sx * 14, sx * 44), -14, 26), (max(sx * 14, sx * 44), 14, 56)
        m.add(T(box("cargo_bay", lo[0], hi[0], lo[1], hi[1], lo[2], hi[2], "hull", uv_scale=1 / 16), "box", lo, hi))
        m.add(box("bay_door", lo[0] + 2, hi[0] - 2, 14, 15, 29, 53, "red"))
    for z in (66, 110):  # assembly gantries: two legs and a beam each
        for x0 in (-46, 40):
            m.add(T(box("gantry_leg", x0, x0 + 6, -16, 46, z, z + 5, "red"), "box", (x0, -16, z), (x0 + 6, 46, z + 5)))
        m.add(T(box("gantry_beam", -46, 46, 40, 46, z, z + 5, "cream"), "box", (-46, 40, z), (46, 46, z + 5)))
        m.add(T(box("gantry_hook", -2, 2, 30, 40, z + 1, z + 4, "chrome"), "detail"))
    rocket = ogive(64, 76, 8, 4, "chrome") + [(76, 8.5, "red"), (104, 8.5, "red"), (108, 7, "chrome")]
    m.add(T(lathe("rocket_in_build", rocket, "red", 16).transformed(IDENTITY, (0, 26, 0)), "detail"))
    for z in (-110, 70):
        m.add(T(cylinder_between("mast", (0, 13, z), (0, 34, z), 0.8, "chrome", 6), "detail"))
        m.add(T(sphere("beacon", 1.6, "lights", 8, 4).transformed(IDENTITY, (0, 35, z)), "detail"))
    m.add(slot("slot_turret1", (30, 0, -70), (1, 0, 0)))
    m.add(slot("slot_turret2", (-30, 0, -70), (-1, 0, 0)))
    m.add(slot("slot_turret3", (0, 26, -8), (0, 1, 0)))
    m.add(slot("slot_turret4", (0, -26, -8), (0, -1, 0)))
    m.add(slot("slot_shield1", (0, 0, -125), (0, 0, -1)))
    m.add(slot("slot_shield2", (0, 0, 125), (0, 0, 1)))
    return m


POD_MATS = dict(GUARD, pod=((1, 1, 1), "cargo_pod.png"))


def pod_parts(centre=(0, 0, 0)):
    """A 6 x 6 x 14 m cargo container with chrome ribs, red end frames, lifting lugs and
    a docking latch on top, centred on `centre`."""
    cx, cy, cz = centre
    parts = [box("container", cx - 3, cx + 3, cy - 3, cy + 3, cz - 7, cz + 7, "pod", uv_scale=1 / 8)]
    for z in (-3.5, 3.5):
        parts.append(box("rib", cx - 3.2, cx + 3.2, cy - 3.2, cy + 3.2, cz + z - 0.3, cz + z + 0.3, "chrome"))
    for z in (-7.2, 6.6):
        parts.append(box("end_frame", cx - 3.3, cx + 3.3, cy - 3.3, cy + 3.3, cz + z, cz + z + 0.6, "red"))
    parts.append(cylinder_between("latch", (cx, cy + 3, cz), (cx, cy + 3.8, cz), 0.6, "chrome", 8))
    return parts


def supply_pod():
    """Detachable Guard cargo container, ~15 m."""
    m = Model("supply_pod", POD_MATS, FIGHTER)
    for p in pod_parts():
        m.add(p)
    return m


def supply_ship():
    """Guard cargo clipper, ~85 m: a rocket-nosed cab with portholes, a spine with mounts
    for twelve cargo pods (separate objects), a point-defence turret mount, and a chunky
    four-bell engine block."""
    m = Model("supply_ship", {**POD_MATS, **SLOT}, 3000)
    cab = ogive(-42, -30, 7.0, 5, "chrome") + [(-30, 7.3, "hull"), (-21, 8.0, "hull"), (-19, 8.6, "chrome"),
                                               (-17, 8.6, "hull"), (-15, 7.6, "hull"), (-14, 7.0, "chrome")]
    m.add(lathe("cab", cab, "hull", 16, uv=(0, 1, 0, 1)))
    m.add(ellipsoid("canopy", (0, 6.2, -26), (3.0, 2.4, 5.0), "glass"))
    m.add(box("spine", -3, 3, -3, 3, -16, 33, "red"))
    # The twelve cargo pods are separate objects (supply_pod), mounted at these points so
    # they can be shot off or towed away one by one; a point-defence turret rides on the
    # cab. Each pod's front (-Z) faces forward, like the ship.
    k = 0
    for z in (-8, 7.5, 23):
        for sx in (-1, 1):
            for sy in (-1, 1):
                k += 1
                m.add(slot(f"slot_pod{k}", (sx * 6.4, sy * 3.4, z), (0, 0, -1)))
    m.add(slot("slot_pd", (0, 8.4, -21), (0, 1, 0)))
    m.add(box("engine_block", -11, 11, -9, 9, 31, 40, "cream"))
    m.add(box("engine_trim", -11.4, 11.4, -9.4, 9.4, 33, 34.5, "chrome"))
    for sx in (-5.5, 5.5):
        for sy in (-4.5, 4.5):
            m.add(bell("bell", 39, 8, 2.6, 4.0, 12).transformed(IDENTITY, (sx, sy, 0)))
    m.add(fin("fin_top", 0, [(8.5, 24), (8.5, 39), (16, 46), (16, 41)], "red", 0.8, 0.4))
    m.add(fin("fin_bottom", 180, [(8.5, 24), (8.5, 39), (14, 45), (14, 41)], "red", 0.8, 0.4))
    return m


def survey_ship():
    """Guard survey ship, ~34 m: a light, slim rocket hull with a sensor dish on its
    back, two sample containers (cargo pods, separate objects) slung at its sides, and
    a pair of engine bells. The strategy layer sends it to survey systems; when it is
    attacked it fights the convoy-ambush battle with its two pods as the cargo."""
    m = Model("survey_ship", {**POD_MATS, **SLOT}, 1500)
    body = ogive(-17, -8, 2.8, 5, "chrome") + [(-8, 3.0, "hull"), (6, 3.2, "hull"), (8, 3.4, "chrome"),
                                              (10, 3.4, "hull"), (13, 2.6, "hull"), (14, 2.0, "chrome")]
    m.add(lathe("body", body, "hull", 16, uv=(0, 1, 0, 1)))
    m.add(ellipsoid("canopy", (0, 2.6, -9), (1.5, 1.2, 2.6), "glass"))
    # Sensor dish on a short mast: what the ship is for.
    m.add(cylinder_between("mast", (0, 2.8, 1), (0, 5.4, 1), 0.35, "chrome", 8))
    m.add(lathe("dish", [(0.0, 0.0, "teal"), (0.0, 0.5, "teal"), (0.9, 2.4, "teal"), (1.3, 3.4, "teal")], "teal", 16)
          .transformed(frame_from_z((0, 1, 0)), (0, 5.2, 1)))
    # The two sample containers ride outboard on stub pylons; each pod's front faces forward.
    for k, sx in enumerate((-1, 1), start=1):
        m.add(box("pylon", min(sx * 2.6, sx * 3.6), max(sx * 2.6, sx * 3.6), -0.5, 0.5, -2, 4, "red"))
        m.add(slot(f"slot_pod{k}", (sx * 6.6, 0, 1), (0, 0, -1)))
    for sx in (-1.3, 1.3):
        m.add(bell("bell", 13.5, 4, 1.0, 1.6, 12).transformed(IDENTITY, (sx, 0, 0)))
    m.add(fin("fin_top", 0, [(2.6, 6), (2.6, 13), (6.5, 17), (6.5, 14)], "red", 0.4, 0.2))
    m.add(fin("fin_left", 240, [(2.6, 7), (2.6, 13), (5.5, 16), (5.5, 13.5)], "red", 0.4, 0.2))
    m.add(fin("fin_right", 120, [(2.6, 7), (2.6, 13), (5.5, 16), (5.5, 13.5)], "red", 0.4, 0.2))
    return m


# ---------------------------------------------------------------------------------------
# Capital ships, the colony ship and the rescue
# ---------------------------------------------------------------------------------------

def mounts(m, points):
    """Attachment points `slot_mount1`... in the order a ship's modules take them."""
    for k, (at, normal) in enumerate(points, start=1):
        m.add(slot(f"slot_mount{k}", at, normal, 2.0))


def carrier():
    """Guard carrier, ~290 m: a fat rocket with a hangar barrel on either side, its
    mouth lit, a bridge tower, three swept fins and a crown of engine bells."""
    m = Model("carrier", dict(GUARD, **SLOT, lights=((1.0, 0.92, 0.55), None)), CAPITAL)
    body = ogive(-145, -85, 24, 7, "chrome") + [
        (-85, 25, "red"), (-80, 25, "hull"), (-20, 28, "hull"), (-20, 30, "chrome"), (-16, 30, "chrome"),
        (-16, 28, "hull"), (60, 27, "hull"), (60, 29, "red"), (66, 29, "red"), (66, 26, "hull"), (105, 19, "hull"),
        (112, 17, "chrome")]
    m.add(lathe("body", body, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=4))
    for sx in (-1, 1):
        # The hangar barrel, its lit mouth set back behind the rim.
        x = sx * 47
        barrel = [(-60, 0.0, "lights"), (-60, 12.5, "lights"), (-62, 13, "chrome"), (-58, 15.5, "cream"),
                  (48, 15.5, "hull"), (56, 12, "red"), (66, 0.0, "chrome")]
        m.add(lathe("hangar", barrel, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3)
              .transformed(IDENTITY, (x, -4, 0)))
        for z in (-38, 0, 36):
            m.add(cylinder_between("strut", (sx * 24, -2, z), (sx * 34, -4, z), 3.2, "chrome", 8))
    # The bridge on its tower, with a band of windows.
    m.add(box("tower", -7, 7, 24, 40, 8, 34, "cream"))
    m.add(ellipsoid("bridge", (0, 43, 18), (11, 5, 15), "red", 16, 8))
    m.add(ellipsoid("windows", (0, 44, 8), (8, 3, 7), "glass", 14, 6))
    for a in (0, 120, 240):
        m.add(fin(f"fin{a}", a, [(20, 58), (20, 104), (52, 128), (52, 108)], "red", 3.0, 1.2))
    m.add(bell("bell", 108, 22, 7, 13, 16))
    for a in (60, 180, 300):
        r = math.radians(a)
        m.add(bell("bell", 100, 18, 4, 7, 12).transformed(IDENTITY, (19 * math.sin(r), 19 * math.cos(r), 0)))
    mounts(m, [((0, 25.2, -62), (0, 1, 0)), ((0, -25.2, -62), (0, -1, 0)), ((62.4, -4, -30), (1, 0, 0)),
               ((-62.4, -4, -30), (-1, 0, 0)), ((0, -27.5, 36), (0, -1, 0)), ((0, 27.4, 52), (0, 1, 0)),
               ((62.4, -4, 26), (1, 0, 0)), ((-62.4, -4, 26), (-1, 0, 0))])
    return m


def destroyer():
    """Guard destroyer, ~170 m: a long spindle with a ram nose, a bridge tower and four
    fins that carry engine pods."""
    m = Model("destroyer", dict(GUARD, **SLOT), CAPITAL)
    body = ogive(-88, -44, 11, 6, "chrome") + [
        (-44, 12, "red"), (-40, 12, "hull"), (10, 14, "hull"), (10, 15, "chrome"), (13, 15, "chrome"), (13, 14, "hull"),
        (52, 11, "hull"), (62, 8.5, "chrome")]
    m.add(lathe("body", body, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3))
    # The carrier's bridge at a smaller size: a red deck on a cream tower, windows forward.
    m.add(box("tower", -4.5, 4.5, 11, 22, -5, 12, "cream"))
    m.add(ellipsoid("bridge", (0, 24, 2), (7, 3.4, 10), "red", 16, 8))
    m.add(ellipsoid("windows", (0, 24.7, -4.6), (5.2, 2.1, 4.8), "glass", 14, 6))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        m.add(fin(f"fin{a}", a, [(11, 24), (11, 54), (25, 66), (25, 50)], "red", 1.8, 0.8))
        c = (25 * math.sin(r), 25 * math.cos(r), 0)
        pod = [(40, 0.0, "chrome"), (46, 2.6, "chrome"), (50, 3.2, "hull"), (66, 3.2, "hull"), (70, 2.4, "chrome")]
        m.add(lathe("engine_pod", pod, "hull", 12, uv=(0, 1, 0, 1)).transformed(IDENTITY, c))
        m.add(bell("bell", 69, 8, 1.8, 3.4, 12).transformed(IDENTITY, c))
    m.add(bell("bell", 60, 14, 4, 7, 14))
    mounts(m, [((0, 12.4, -28), (0, 1, 0)), ((0, -12.4, -28), (0, -1, 0)), ((13.4, 0, -4), (1, 0, 0)),
               ((-13.4, 0, -4), (-1, 0, 0)), ((0, -14, 24), (0, -1, 0))])
    return m


def frigate():
    """Guard frigate, ~110 m: a stout rocket with a bridge tower and three fins."""
    m = Model("frigate", dict(GUARD, **SLOT), CAPITAL)
    body = ogive(-56, -26, 9, 6, "chrome") + [
        (-26, 9.6, "red"), (-23, 9.6, "hull"), (12, 10.4, "hull"), (12, 11, "chrome"), (14, 11, "chrome"),
        (14, 10.2, "hull"), (36, 7.5, "hull"), (42, 6.2, "chrome")]
    m.add(lathe("body", body, "hull", 18, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    # A bridge tower like the carrier's, so that it is not taken for a large fighter.
    m.add(box("tower", -3.2, 3.2, 8, 16, -19, -7, "cream"))
    m.add(ellipsoid("bridge", (0, 17.6, -13.5), (5, 2.5, 7.2), "red", 16, 8))
    m.add(ellipsoid("windows", (0, 18.1, -18.2), (3.7, 1.6, 3.5), "glass", 14, 6))
    for a in (0, 120, 240):
        m.add(fin(f"fin{a}", a, [(8, 14), (8, 38), (21, 52), (21, 40)], "red", 1.4, 0.6))
    m.add(bell("bell", 40, 12, 3.4, 6.2, 14))
    mounts(m, [((0, 10.0, 0), (0, 1, 0)), ((0, -10.0, -12), (0, -1, 0)), ((0, -10.3, 8), (0, -1, 0))])
    return m


def guard_radar():
    """Radar emplacement, ~12 m: a turning mast with a teal dish and a feed horn."""
    m = Model("guard_radar", GUARD_SHIELD, FIGHTER)
    drum = [(0.0, 3.0, "chrome"), (-0.4, 3.0, "red"), (-1.4, 2.6, "hull"), (-1.5, 2.4, "hull")]
    m.add(lathe("drum", drum, "hull", 18, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    m.add(cylinder_between("mast", (0, 0, -1.4), (0, 0, -5.0), 0.5, "chrome", 8))
    dish = [(0.0, 0.0, "teal"), (0.0, 0.8, "teal"), (1.4, 3.8, "teal"), (2.4, 5.4, "teal")]
    m.add(lathe("dish", dish, "teal", 18).transformed(frame_from_z((0, 0, -1)), (0, 0, -4.8)))
    m.add(cylinder_between("horn", (0, 0, -5.0), (0, 0, -8.8), 0.22, "chrome", 6))
    m.add(sphere("feed", 0.55, "red", 8, 4).transformed(IDENTITY, (0, 0, -9.0)))
    return m


def guard_depot():
    """Supply depot, ~10 m: a ribbed store drum standing on a ship's hull."""
    m = Model("guard_depot", GUARD_SHIELD, FIGHTER)
    drum = [(0.0, 4.6, "chrome"), (-0.6, 4.6, "red"), (-0.6, 4.1, "hull"), (-4.0, 4.1, "hull"), (-4.0, 4.5, "chrome"),
            (-4.6, 4.5, "chrome"), (-4.6, 4.1, "hull"), (-8.0, 4.1, "hull"), (-9.2, 2.6, "red"), (-9.6, 0.0, "red")]
    m.add(lathe("drum", drum, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    return m


def colony_ship():
    """Colony ship from Earth, ~340 m: a glass garden dome for a nose, a long spine with six
    habitat modules hung on it (separate objects), a docking tower and a great engine."""
    m = Model("colony_ship", dict(SENATE, **SLOT, garden=((0.35, 0.85, 0.45), None)), CAPITAL)
    m.add(ellipsoid("garden", (0, 0, -140), (26, 26, 30), "garden", 20, 10))
    collar = [(-138, 27, "gold"), (-134, 28, "white"), (-118, 24, "hull"), (-108, 14, "navy")]
    m.add(lathe("collar", collar, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3))
    m.add(cylinder_between("spine", (0, 0, -112), (0, 0, 104), 9, "white", 12))
    for z in (-84, -22, 40, 98):
        m.add(torus("frame", 13, 3, "gold", 20, 6).transformed(IDENTITY, (0, 0, z)))
    engine = [(98, 14, "navy"), (104, 25, "hull"), (134, 27, "hull"), (134, 28.5, "gold"), (138, 28.5, "gold"),
              (138, 26, "hull"), (150, 19, "navy")]
    m.add(lathe("engine", engine, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3))
    m.add(bell("bell", 146, 26, 9, 17, 16, "gold"))
    for a in (90, 210, 330):
        m.add(fin(f"fin{a}", a, [(24, 108), (24, 138), (52, 160), (52, 142)], "navy", 2.4, 1.0))
    m.add(cylinder_between("dock_tower", (0, 8, 9), (0, 40, 9), 4, "white", 12))
    m.add(cylinder_between("dock_ring", (0, 40, 9), (0, 43, 9), 7, "gold", 16))
    m.add(slot("slot_dock", (0, 43, 9), (0, 1, 0), 2.0))
    k = 0
    for z in (-53, 9, 69):
        for sx in (-1, 1):
            k += 1
            m.add(cylinder_between("hanger", (sx * 8, 0, z), (sx * 15, 0, z), 2.5, "gold", 8))
            m.add(slot(f"slot_habitat{k}", (sx * 31, 0, z), (0, 0, -1), 2.0))
    return m


def habitat_module():
    """A colony ship's habitat, ~50 m: a drum with rows of lit windows and domed ends."""
    m = Model("habitat_module", dict(SENATE, lights=((1.0, 0.92, 0.55), None)), FIGHTER)
    drum = [(-25, 0.0, "white"), (-24, 7, "white"), (-19, 13, "white"), (-17, 15, "gold"), (-15, 15, "hull"),
            (-6, 15, "hull"), (-6, 15.4, "lights"), (-4, 15.4, "lights"), (-4, 15, "hull"), (4, 15, "hull"),
            (4, 15.4, "lights"), (6, 15.4, "lights"), (6, 15, "hull"), (15, 15, "hull"), (17, 15, "gold"),
            (19, 13, "white"), (24, 7, "white"), (25, 0.0, "white")]
    m.add(lathe("drum", drum, "hull", 20, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    return m


def rescue_transport():
    """Guard rescue transport, ~46 m: a round-bellied rocket with a docking collar beneath
    and a white cross-banded hull."""
    m = Model("rescue_transport", GUARD, FIGHTER)
    body = ogive(-23, -12, 5.4, 5, "chrome") + [(-12, 5.8, "red"), (-10, 5.8, "cream"), (4, 6.2, "cream"),
                                                (4, 6.5, "red"), (6, 6.5, "red"), (6, 6.0, "hull"), (15, 4.2, "hull"),
                                                (17, 3.6, "chrome")]
    m.add(lathe("body", body, "cream", 18, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    m.add(ellipsoid("canopy", (0, 4.6, -12), (2.6, 2.4, 4.6), "glass"))
    m.add(cylinder_between("collar", (0, -5.4, -1), (0, -8.2, -1), 2.6, "chrome", 14))
    for a in (0, 120, 240):
        m.add(fin(f"fin{a}", a, [(4.6, 6), (4.6, 15), (11, 22), (11, 17)], "red", 0.8, 0.4))
    m.add(bell("bell", 16, 6, 2.0, 3.6, 12))
    return m


def guard_grappler():
    """Guard grappler, ~24 m: a stubby cream and red tug with a glazed cab, a ringed tractor
    lens in its nose and three jointed steel arms folded forward round it."""
    m = Model("guard_grappler", GUARD, FIGHTER)
    body = ogive(-9, -4, 3.2, 4, "chrome") + [(-4, 3.7, "red"), (-3, 3.7, "cream"), (3, 3.9, "cream"), (3, 4.3, "red"),
                                              (4.4, 4.3, "red"), (4.4, 3.8, "hull"), (8, 3.0, "hull"), (9.4, 2.5, "chrome")]
    m.add(lathe("body", body, "cream", 16, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    m.add(ellipsoid("canopy", (0, 2.7, -3.4), (1.6, 1.6, 2.8), "glass"))
    m.add(torus("lens_ring", 1.5, 0.35, "chrome", 16, 5).transformed(IDENTITY, (0, 0, -8.6)))
    for a in (60, 180, 300):
        r = math.radians(a)
        d = (math.sin(r), math.cos(r), 0)
        root, knee, hand = add(mul(d, 3.6), (0, 0, 1.0)), add(mul(d, 7.0), (0, 0, -5.0)), add(mul(d, 4.2), (0, 0, -11.5))
        for n, (p, size) in enumerate(((root, 0.9), (knee, 0.8), (hand, 0.6))):
            m.add(sphere(f"joint{n}", size, "chrome", 8, 4).transformed(IDENTITY, p))
        m.add(cylinder_between("arm", root, knee, 0.5, "red", 8))
        m.add(cylinder_between("arm", knee, hand, 0.42, "chrome", 8))
        m.add(cylinder_between("claw", hand, add(mul(d, 1.8), (0, 0, -13.4)), 0.4, "chrome", 6, radius_b=0.08))
    for a in (0, 120, 240):
        m.add(fin(f"fin{a}", a, [(3.0, 4), (3.0, 9), (6.4, 12), (6.4, 9.5)], "red", 0.6, 0.3))
    m.add(bell("bell", 9, 4, 1.4, 2.6, 12))
    return m


def escape_pod(name, palette, body, trim, dark, glass):
    """An escape pod, ~7 m: a riveted ball of a cabin with a round window, a heat shield behind
    it, four stub nozzles and a hoop on top for somebody to catch hold of."""
    m = Model(name, palette, FIGHTER)
    prof = ogive(-3.4, -1.2, 1.7, 5, body) + [(-0.9, 1.85, trim), (-0.4, 1.85, trim), (-0.4, 1.7, "hull"),
                                            (1.4, 1.7, "hull"), (1.9, 2.1, "chrome"), (2.4, 1.9, dark)]
    m.add(lathe("body", prof, "hull", 16, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    m.add(ellipsoid("window", (0, 0.9, -2.0), (0.8, 0.6, 0.9), glass))
    m.add(torus("hoop", 0.7, 0.12, "chrome", 12, 5).transformed(IDENTITY, (0, 2.3, 0.2)))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        at = (math.sin(r) * 1.1, math.cos(r) * 1.1, 0)
        m.add(bell(f"nozzle{a}", 2.3, 0.9, 0.25, 0.5, 8, "chrome", "dark", "exhaust").transformed(IDENTITY, at))
    return m


def guard_escape_pod():
    return escape_pod("guard_escape_pod", GUARD, "cream", "red", "dark", "glass")


def dominion_escape_pod():
    return escape_pod("dominion_escape_pod", dict(DOMINION, exhaust=(GLOW_GREEN, None)), "violet", "black", "black", "dome")


def raider_escape_pod():
    return escape_pod("raider_escape_pod", RAIDER, "black", "flame", "dark", "glass")


def dominion_prison_ship():
    """Dominion prison ship, ~85 m: a dreadnought's hull with its guns taken out, cell
    blocks around the crown and four mounts for turret pods."""
    m = dreadnought()
    m.name = "dominion_prison_ship"
    m.materials = dict(m.materials, **SLOT)
    m.parts = [p for p in m.parts if not p.name.startswith("turret")]
    for k in range(6):
        d = horizontal(60 * k)
        at = add(mul(d, 18.5), (0, 5.5, 0))
        m.add(box("cell", at[0] - 2.6, at[0] + 2.6, at[1], at[1] + 6.5, at[2] - 2.6, at[2] + 2.6, "violet"))
    for k, a in enumerate((45, 135, 225, 315), start=1):
        m.add(slot(f"slot_pod{k}", add(mul(horizontal(a), 28.5), (0, 3.2, 0)), (0, 1, 0), 2.0))
    m.add(slot("slot_dock", (0, 35, 0), (0, 1, 0), 2.0))
    return m


def dominion_prison():
    """Dominion prison on the ground, ~90 m: a black drum under a glowing dome, four gun
    bastions joined to it by walls, and a landing pad on its roof."""
    m = Model("dominion_prison", dict(DOMINION, **SLOT), CAPITAL)
    keep = [(0, 30, "black"), (3, 30, "violet"), (3, 26, "hull"), (18, 23, "hull"), (18, 25, "violet"),
            (21, 25, "violet"), (21, 20, "black"), (24, 12, "black")]
    m.add(upright(lathe("keep", keep, "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=4)))
    m.add(upright(dome("dome", 23.5, 11.5, 8, "dome", 18)))
    for k, a in enumerate((45, 135, 225, 315), start=1):
        d = horizontal(a)
        at = mul(d, 46)
        tower = [(0, 8, "black"), (12, 6.5, "hull"), (12, 8, "violet"), (14, 8, "violet"), (14, 5, "black")]
        m.add(upright(lathe("bastion", tower, "hull", 14, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2),
                      y=0.0, x=at[0], z=at[2]))
        m.add(cylinder_between("wall", add(mul(d, 26), (0, 4, 0)), add(mul(d, 40), (0, 4, 0)), 3, "black", 8))
        m.add(slot(f"slot_pod{k}", add(at, (0, 14, 0)), (0, 1, 0), 2.0))
    # Transports set down beside the dome.
    m.add(slot("slot_dock", (0, 32, 0), (0, 1, 0), 2.0))
    return m


# ---------------------------------------------------------------------------------------
# Construction stages
# ---------------------------------------------------------------------------------------

def beam(name, a, b, w, mat="scaffold"):
    """A triangular girder from a to b, about `w` thick, its texture running
    along it (one hazard repeat per 8 widths)."""
    L = length(sub(b, a))
    reps = max(1, round(L / (8 * w)))
    # Three sides: a triangular girder is 12 triangles against a square one's 16, and
    # scaffolding is mostly girders.
    part = lathe(name, [(0.0, w * 1.4), (L, w * 1.4)], mat, 3, uv=(0, reps, 0, 1), smooth=False)
    return part.transformed(frame_from_z(sub(b, a)), a)


def scaffold(tag, full=True):
    """Scaffolding around a tagged part: returns (girder parts, node points). A column
    gets posts, rings of girders and diagonal braces; a ring gets a truss of two
    polygons with posts; a box gets its twelve edges. `full=False` gives the sparse
    remnant left over once a part is finished (posts and a top ring only)."""
    parts, nodes = [], []
    kind = tag[0]
    if kind == "column":
        a, b, r = tag[1], tag[2], tag[3] * 1.12
        L = length(sub(b, a))
        M = frame_from_z(sub(b, a))
        posts = 6 if r > 12 else 4
        rings = max(2, min(4, round(L / max(2 * r, 12)) + 1))
        w = max(0.25, min(1.0, r * 0.035))

        def P(k, i):
            ang = 2 * math.pi * k / posts + math.pi / posts
            return add(a, mat_apply(M, (r * math.cos(ang), r * math.sin(ang), L * i / (rings - 1))))

        for k in range(posts) if full else range(0, posts, 2):
            parts.append(beam("post", P(k, 0), P(k, rings - 1), w))
        for i in range(rings) if full else (rings - 1,):
            for k in range(posts):
                parts.append(beam("girder", P(k, i), P(k + 1, i), w))
                nodes.append(P(k, i))
        if full and posts == 6:  # braces only on the big columns, to save triangles
            for i in range(rings - 1):
                for k in range(0, posts, 2):
                    parts.append(beam("brace", P(k, i), P(k + 1, i + 1), w * 0.8))
    elif kind == "ring":
        c, R, h = tag[1], tag[2], tag[3]
        segs, w = 12, 0.8

        def P(k, s):
            d = horizontal(360 * k / segs + 15)
            return add(add(c, mul(d, R)), (0, s * (h * 0.65), 0))

        for k in range(segs):
            for s in (-1, 1) if full else (1,):
                parts.append(beam("girder", P(k, s), P(k + 1, s), w))
                nodes.append(P(k, s))
            if full or k % 3 == 0:
                parts.append(beam("post", P(k, -1), P(k, 1), w))
            if full and k % 2 == 0:
                parts.append(beam("brace", P(k, -1), P(k + 1, 1), w * 0.8))
    elif kind == "box":
        lo, hi = tag[1], tag[2]
        pad = 1.0
        lo, hi = sub(lo, (pad, pad, pad)), add(hi, (pad, pad, pad))
        w = max(0.25, min(0.8, min(sub(hi, lo)) * 0.06))
        corners = [(x, y, z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]
        for i in range(8):
            for j in range(i + 1, 8):
                diff = sum(1 for q in range(3) if corners[i][q] != corners[j][q])
                if diff == 1 and (full or corners[i][1] == hi[1] or corners[j][1] == hi[1]):
                    parts.append(beam("girder", corners[i], corners[j], w))
        nodes += corners
    return parts, nodes


def lamps(nodes, rng, every, size):
    """Construction lights on some scaffold nodes, and a red blinker on the highest."""
    out = [sphere("work_light", size, "lights", 6, 3).transformed(IDENTITY, p) for i, p in enumerate(nodes) if i % every == 0]
    if nodes:
        top = max(nodes, key=lambda p: (p[1], p[0], p[2]))
        out.append(sphere("blinker", size * 1.4, "blinker", 6, 3).transformed(IDENTITY, add(top, (0, size * 2, 0))))
    return out


def build_stage(builder, stage):
    """`<name>_build1..3`: the facility under construction, in the finished model's own
    space so the stages swap in place. Stage 3 (~90%) is the whole hull without its
    details (domes, dishes, antennas, lamps) and a few scaffold remnants; stage 2 (~60%)
    keeps the core and a seeded selection of hull parts, scaffolding the rest; stage 1
    (~25%) is bare scaffolding over every part's outline with a few hull plates."""
    model = builder()
    name = f"{model.name}_build{stage}"
    rng = random.Random(zlib.crc32(name.encode()))  # a seed from the name: stable across runs
    mats = dict(model.materials, scaffold=((1, 1, 1), "scaffold.png"), lights=((1.0, 0.92, 0.55), None),
                blinker=((1.0, 0.15, 0.1), None), cream=GUARD["cream"])
    out = Model(name, mats, CAPITAL)
    parts = [p for p in model.parts if not p.name.startswith("slot_")]
    tag = lambda p: getattr(p, "tag", ("plain",))
    base = [p for p in parts if tag(p)[0] == "base"]
    hull = [p for p in parts if tag(p)[0] not in ("base", "detail")]
    shaped = [p for p in hull if tag(p)[0] in ("column", "ring", "box")]

    def extent(p):
        lo, hi = p.bounds()
        return length(sub(hi, lo))

    core = max(shaped, key=extent)
    out.parts = list(base)
    nodes = []
    if stage == 3:
        out.parts += hull
        for p in rng.sample(sorted(shaped, key=lambda q: q.name)[1:], 2):
            g, nd = scaffold(tag(p), full=False)
            out.parts += g
            nodes += nd
        every = 6
    elif stage == 2:
        others = [p for p in hull if p is not core]
        keep = set(id(p) for p in rng.sample(others, max(0, round(0.6 * len(hull)) - 1)))
        for p in hull:
            if p is core or id(p) in keep:
                out.parts.append(p)
            elif tag(p)[0] in ("column", "ring", "box"):
                g, nd = scaffold(tag(p))
                out.parts += g
                nodes += nd
        every = 4
    else:
        for p in shaped:
            g, nd = scaffold(tag(p))
            out.parts += g
            nodes += nd
        # A few hull plates already hung on the core's scaffold.
        kind = tag(core)
        if kind[0] == "column":
            a, b, r = kind[1], kind[2], kind[3]
            M = frame_from_z(sub(b, a))
            L = length(sub(b, a))
            for k in range(5):
                ang = 2 * math.pi * rng.random()
                t = rng.uniform(0.15, 0.85)
                radial = mat_apply(M, (math.cos(ang), math.sin(ang), 0))
                centre = add(a, mat_apply(M, (r * math.cos(ang), r * math.sin(ang), L * t)))
                axis = norm(sub(b, a))
                tangent = cross(axis, radial)
                from common import oriented_box
                out.parts.append(oriented_box("plate", centre, (tangent, axis, radial),
                                              (r * 0.35, min(L * 0.08, r * 0.6), max(0.3, r * 0.03)), "cream"))
        every = 3
    size = max(0.6, min(2.5, extent(core) * 0.006))
    out.parts += lamps(nodes, rng, every, size)
    return out


# ---------------------------------------------------------------------------------------
# The Guard 3D cockpit
# ---------------------------------------------------------------------------------------

# The engine's cockpit camera: eye at the origin looking down -Z, vertical field of view
# 60 degrees, aspect 16:9; instrument rectangles are in a 1280 x 720 design space.
DESIGN_W, DESIGN_H = 1280, 720
TAN_V = math.tan(math.radians(30))
TAN_H = TAN_V * 16 / 9


def project(p):
    """3D point (in front of the eye, z < 0) -> design-space pixel."""
    x, y, z = p
    return ((x / -z / TAN_H + 1) / 2 * DESIGN_W, (1 - y / -z / TAN_V) / 2 * DESIGN_H)


def unproject_dir(px, py):
    """Design-space pixel -> direction of the ray from the eye through it."""
    return ((2 * px / DESIGN_W - 1) * TAN_H, (1 - 2 * py / DESIGN_H) * TAN_V, -1.0)


COCKPIT = {
    "ivory": ((0.93, 0.88, 0.74), None),    # the dash face: cream enamel
    "lacquer": ((0.74, 0.10, 0.07), None),  # rocket-red lacquer panels, fascia and consoles
    "chrome": ((0.90, 0.92, 0.96), None),   # polished bezels and trim
    "shine": ((1.0, 1.0, 1.0), None),       # the bright highlight band on each bezel
    "screen": ((0.02, 0.05, 0.04), None),   # dark glass behind the 2D instruments
    "bakelite": ((0.28, 0.13, 0.06), None),  # brown knob bodies
    "brass": ((0.88, 0.68, 0.30), None),
    "teal": ((0.10, 0.66, 0.62), None),
    "lamp": ((1.0, 0.75, 0.3), None),
}
# The panes the engine shows an instrument on: the material's name says which one, its UV map
# where. Its colour is the dark glass behind the instrument.
COCKPIT.update({f"instrument_{k}": COCKPIT["screen"] for k in (
    "radar_front", "radar_rear", "mfd", "speed", "gauge2", "ship_status", "gauge4", "power", "systems", "message", "comms", "enemy_lock",
    "missile", "beam", "beam_charge", "link", "status", "jammer", "lock_warning", "burn", "incoming", "guns")})


def face_tools(m, P0, U, V, n):
    """What lays things out on a flat instrument panel of model `m`: the plane through `P0`
    with its right `U`, its up `V` and its normal `n` toward the pilot. Everything is given in
    design-space pixels and lifted onto the plane along the line of sight (see
    [`guard_cockpit`]). `rects` collects the openings, measured back from the geometry."""
    def lift(px, py, offset=0.0):
        """Where the ray through pixel (px, py) meets the dash face (moved `offset`
        toward the pilot), as plane coordinates (u, v)."""
        d = unproject_dir(px, py)
        q = add(P0, mul(n, offset))
        t = dot(n, q) / dot(n, d)
        p = mul(d, t)
        return (dot(sub(p, q), U), dot(sub(p, q), V))

    def plane_point(uv, off=0.0):
        return add(add(P0, mul(n, off)), add(mul(U, uv[0]), mul(V, uv[1])))

    def plate(name, outline_px, mat, off, th):
        """A flat plate on the dash face, from `off` to `off + th` toward the pilot."""
        m.add(prism(name, [lift(px, py) for px, py in outline_px], th, mat,
                    origin=add(P0, mul(n, off + th / 2)), s_axis=U, t_axis=V))

    def circle_px(cx, cy, r, k=28):
        return [(cx + r * math.cos(2 * math.pi * i / k), cy - r * math.sin(2 * math.pi * i / k)) for i in range(k)]

    def rrect_px(x0, y0, x1, y1, rad, k=4):
        """A rounded rectangle outline (counter-clockwise on screen, i.e. with y up)."""
        pts = []
        # Screen y grows downward; angles below are measured with y up (hence -sin).
        corners = [(x1 - rad, y0 + rad, 0), (x0 + rad, y0 + rad, 90), (x0 + rad, y1 - rad, 180), (x1 - rad, y1 - rad, 270)]
        for cx, cy, a0 in corners:
            for i in range(k + 1):
                a = math.radians(a0 + 90 * i / k)
                pts.append((cx + rad * math.cos(a), cy - rad * math.sin(a)))
        return pts

    rects = {}

    def ring(name, inner_px, outer_px, depth, mat):
        # Back and front outlines are both lifted from the same pixels, so the inner
        # wall runs along the line of sight and the opening projects exactly onto
        # the pixel outline from the eye.
        inner = [lift(px, py) for px, py in inner_px]
        outer = [lift(px, py) for px, py in outer_px]
        inner_f = [lift(px, py, depth) for px, py in inner_px]
        outer_f = [lift(px, py, depth) for px, py in outer_px]
        m.add(frame(name, inner, outer, depth, mat, P0, U, V, inner_f, outer_f))
        return inner, inner_f

    def bezel(name, outline, rim, depth=0.02, is_round=False):
        """A polished chrome bezel `rim` pixels wide with a raised highlight band, the
        dark glass of the opening, and the measured instrument rectangle."""
        inner, inner_f = ring(name, outline(0), outline(rim), depth, "chrome")
        ring(name + "_shine", outline(rim * 0.38), outline(rim * 0.62), depth + 0.004, "shine")
        # The pane, lifted at the height of its front (6 mm) so that it fills the opening.
        pane = [lift(px, py, 0.006) for px, py in outline(0)]
        glass = prism(name + "_glass", pane[::-1], 0.004, f"instrument_{name}", origin=add(P0, mul(n, 0.004)),
                      s_axis=U, t_axis=V)
        # Its UV map is what the pilot sees: 0..1 across the opening on screen (v up). A
        # round scope takes it at every corner of its rim, so that its rings follow the
        # bezel. On a screen with bars and text the map must be the same straight one over
        # the whole pane (u = a + b·s + c·t), or lines would bend from face to face: there
        # it is the slope at the pane's middle.
        xs, ys = [p[0] for p in outline(0)], [p[1] for p in outline(0)]
        ow, oh = max(xs) - min(xs), max(ys) - min(ys)
        mid = lift((max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2, 0.006)
        h = 0.001
        at = lambda s, t: project(plane_point((mid[0] + s, mid[1] + t), 0.006))
        c0, cs, ct = at(0, 0), at(h, 0), at(0, h)
        for f in glass.faces:
            f.uvs = []
            for p in f.pts:
                if is_round:
                    q = project(p)
                    f.uvs.append(((q[0] - min(xs)) / ow, 1 - (q[1] - min(ys)) / oh))
                    continue
                s, t = dot(sub(p, P0), U) - mid[0], dot(sub(p, P0), V) - mid[1]
                dx = ((cs[0] - c0[0]) * s + (ct[0] - c0[0]) * t) / h
                dy = ((cs[1] - c0[1]) * s + (ct[1] - c0[1]) * t) / h
                f.uvs.append((0.5 + dx / ow, 0.5 - dy / oh))
        m.add(glass)
        # What the pilot sees through is where the front and back edges of the opening
        # overlap, so take the intersection of the two projected extents, shrunk to
        # whole pixels inside it.
        ext = []
        for off, loop in ((depth, inner_f), (0.0, inner)):
            pts = [project(plane_point(uv, off)) for uv in loop]
            ext.append((min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts)))
        x0, y0 = math.ceil(max(e[0] for e in ext)), math.ceil(max(e[1] for e in ext))
        x1, y1 = math.floor(min(e[2] for e in ext)), math.floor(min(e[3] for e in ext))
        rects[name] = (x0, y0, x1 - x0, y1 - y0)

    def round_instrument(name, cx, cy, r, rim, k=16):
        # k is a multiple of 4, so the outline touches its extreme left/right/top/bottom.
        bezel(name, lambda g: circle_px(cx, cy, r + g, k), rim, is_round=True)

    def rect_instrument(name, x0, y0, x1, y1, rad, rim):
        bezel(name, lambda g: rrect_px(x0 - g, y0 - g, x1 + g, y1 + g, rad + g), rim)

    return lift, plane_point, plate, circle_px, rrect_px, round_instrument, rect_instrument, rects


def guard_cockpit():
    """The Guard's 3D cockpit, in metres around the pilot's eye at the origin: a 1950s
    rocket-ship dashboard in ivory enamel and red lacquer with polished chrome.

    The dashboard's face is a plane tilted back 20 degrees about 0.8 m ahead of the eye.
    Every instrument is first laid out in design-space pixels (where the HUD will draw
    it), then *lifted* onto that plane by casting the ray from the eye through each
    outline pixel. The bezel therefore frames exactly the rectangle the engine draws in,
    and the rectangles written to the .ini are measured back from the 3D geometry by
    projecting each opening (so the two can never disagree).

    The design space is 16:9, but on a squarer window the engine widens the vertical
    field of view (to about 76 degrees on 4:3), so the red lower fascia carries the dash
    face down to about 52 degrees below the horizon and side consoles fill the lower
    corners - parts a 16:9 screen never shows.
    Returns (model, {instrument: (x, y, w, h)})."""
    m = Model("guard_cockpit", COCKPIT, CAPITAL)
    tilt = math.radians(20)
    n = (0.0, math.sin(tilt), math.cos(tilt))     # the dash face's normal, toward the pilot
    P0 = (0.0, -0.33, -0.80)                       # a point on the dash face
    U = (1.0, 0.0, 0.0)                            # right, along the face
    V = cross(n, U)                                # up the face; (U, V, n) is right-handed

    lift, plane_point, plate, circle_px, rrect_px, round_instrument, rect_instrument, rects = face_tools(m, P0, U, V, n)

    # Dashboard body: an ivory upper face (stepped deco top edge with a raised crest
    # for the badge) over a red lower fascia, both extruded 0.3 m away from the pilot.
    top = [(-80, 505), (260, 505), (300, 462), (540, 462), (575, 410), (705, 410), (740, 462), (980, 462),
           (1020, 505), (1360, 505)]
    join, bottom = 722, 1150
    dash_th = 0.3
    back = sub(P0, mul(n, dash_th / 2))
    for name, outline_px, mat in (("dash", [(-80, join), (1360, join)] + top[::-1], "ivory"),
                                  ("fascia", [(-80, bottom), (1360, bottom), (1360, join), (-80, join)], "lacquer")):
        m.add(prism(name, [lift(px, py) for px, py in outline_px], dash_th, mat, origin=back, s_axis=U, t_axis=V))
    plate("fascia_trim", [(-80, join + 5), (1360, join + 5), (1360, join - 5), (-80, join - 5)], "chrome", 0.0, 0.008)
    for k, py in enumerate((792, 816, 840)):  # chrome speed lines across the fascia
        x0, x1 = 120 + k * 60, 1160 - k * 60
        plate("fascia_line", [(x0, py + 4), (x1, py + 4), (x1, py - 4), (x0, py - 4)], "chrome", 0.0, 0.006)

    # Chrome trim tube along the top edge of the dash.
    tpts = [plane_point(lift(px, py), 0.012) for px, py in top]
    for a, b in zip(tpts, tpts[1:]):
        m.add(cylinder_between("trim", a, b, 0.012, "chrome", 6))
    for p in tpts[1:-1]:
        m.add(sphere("trim_joint", 0.0125, "chrome", 6, 3).transformed(IDENTITY, p))

    # Red lacquer panels behind the two instrument clusters (under the bezels).
    plate("lacquer_l", rrect_px(272, 497, 512, 712, 14), "lacquer", 0.0, 0.002)
    plate("lacquer_r", rrect_px(768, 497, 1008, 712, 14), "lacquer", 0.0, 0.002)

    # The openings are fixed (the rules reference these rectangles); only rims changed.
    round_instrument("radar_front", 178, 618, 78, 20, 24)
    round_instrument("radar_rear", 1102, 618, 78, 20, 24)
    rect_instrument("mfd", 548, 514, 732, 700, 20, 10)
    round_instrument("speed", 334, 562, 40, 12)
    round_instrument("gauge2", 444, 562, 40, 12)
    round_instrument("ship_status", 836, 562, 40, 12)   # the X-Wing-style shield display (was gauge 3)
    round_instrument("gauge4", 946, 562, 40, 12)
    rect_instrument("power", 292, 628, 488, 692, 6, 10)
    rect_instrument("systems", 792, 632, 988, 664, 6, 10)
    rect_instrument("message", 404, 474, 876, 500, 8, 6)

    # Winged-star badge on the crest above the message strip and MFD.
    cx, cy = 640, 437
    for side in (-1, 1):
        for k in range(3):  # three swept chrome feathers per wing
            y0 = cy - 9 + k * 7
            reach = 62 - k * 12
            feather = [(cx + side * 16, y0), (cx + side * (16 + reach), y0 - 3), (cx + side * (16 + reach * 0.8), y0 + 5),
                       (cx + side * 16, y0 + 5)]
            plate("badge_wing", feather, "chrome", 0.0, 0.006)
    plate("badge_disc", circle_px(cx, cy, 17, 20), "chrome", 0.0, 0.008)
    plate("badge_field", circle_px(cx, cy, 13, 20), "lacquer", 0.008, 0.002)
    star = []
    for i in range(10):
        a = math.radians(90 + 36 * i)
        r = 11 if i % 2 == 0 else 4.5
        star.append((cx + r * math.cos(a), cy - r * math.sin(a)))
    plate("badge_star", star, "ivory", 0.010, 0.002)

    # Chrome deco speed lines flanking the message strip.
    for k, py in enumerate((478, 488, 498)):
        for x0, x1 in ((318 + k * 18, 392), (888, 962 - k * 18)):
            plate("speedline", [(x0, py + 3), (x1, py + 3), (x1, py - 3), (x0, py - 3)], "chrome", 0.0, 0.006)

    # Bakelite knobs with brass caps, and two warning lamps flanking the MFD.
    def knob(px, py, r=0.022):
        c = plane_point(lift(px, py), 0.0)
        m.add(cylinder_between("knob", c, add(c, mul(n, 0.035)), r, "bakelite", 8))
        m.add(cylinder_between("knob_cap", add(c, mul(n, 0.035)), add(c, mul(n, 0.043)), r * 0.75, "brass", 8))

    knob(258, 700)
    knob(1022, 700)
    for px in (340, 500, 780, 940):
        knob(px, 756, 0.022)
    for px in (520, 760):
        c = plane_point(lift(px, 690), 0.0)
        m.add(sphere("lamp", 0.011, "lamp", 8, 4).transformed(IDENTITY, c))

    # Side consoles beside the pilot's knees, in front of the dash plane so they fill
    # the lower corners of a tall view without covering any instrument.
    for sx in (-1, 1):
        x_in, x_out = sx * 0.55, sx * 0.97
        lo, hi = min(x_in, x_out), max(x_in, x_out)
        m.add(box("console", lo, hi, -0.80, -0.47, -0.70, -0.05, "lacquer"))
        m.add(box("console_top", lo + 0.02, hi - 0.02, -0.47, -0.455, -0.68, -0.07, "ivory"))
        m.add(box("console_trim", lo - 0.005, hi + 0.005, -0.475, -0.465, -0.705, -0.045, "chrome"))
        for z in (-0.5, -0.25):
            c = (sx * 0.76, -0.455, z)
            m.add(cylinder_between("console_knob", c, add(c, (0, 0.03, 0)), 0.02, "bakelite", 8))
            m.add(cylinder_between("console_cap", add(c, (0, 0.03, 0)), add(c, (0, 0.037, 0)), 0.015, "brass", 8))

    # Canopy frame: slim chrome ribs from the dash corners up past the top corners of
    # the view, and an overhead hoop, each with a red lacquer strip on its inner edge.
    def rib(a, b, inward):
        m.add(cylinder_between("rib", a, b, 0.009, "chrome", 6))
        m.add(cylinder_between("rib_inner", add(a, inward), add(b, inward), 0.005, "lacquer", 6))

    for sx in (-1, 1):
        base = plane_point(lift(640 + sx * 655, 505), 0.0)
        mid = (sx * 0.9, 0.2, -1.0)
        top_p = (sx * 0.45, 0.62, -0.9)
        rib(base, mid, (-sx * 0.008, 0.0, 0.004))
        rib(mid, top_p, (-sx * 0.006, -0.006, 0.004))
        m.add(sphere("rib_joint", 0.0095, "chrome", 6, 4).transformed(IDENTITY, mid))
    rib((-0.45, 0.62, -0.9), (0.45, 0.62, -0.9), (0.0, -0.008, 0.004))
    return m, rects


def guard_console():
    """The console that hangs from the canopy's hoop over the pilot's view: the wide screen of
    the radio, and under it the weapons and the engine's readings between two square lamps.

    It is laid out at the top edge of a 16:9 window. A squarer window shows more above that
    edge, and there the engine tips the console up about the pilot's eye (`overhead: {rise}`),
    so that it covers as little of the view as the window allows."""
    m = Model("guard_console", COCKPIT, CAPITAL)
    # The face looks straight at the pilot, 0.85 m along the ray to its middle.
    P0 = mul(unproject_dir(640, 64), 0.85)
    n = norm(mul(P0, -1.0))
    U = (1.0, 0.0, 0.0)
    V = cross(n, U)
    lift, plane_point, plate, circle_px, rrect_px, _, rect_instrument, rects = face_tools(m, P0, U, V, n)

    # The body, narrower at the foot, with a red panel on its face and a chrome edge round it.
    outline = [(352, -12), (928, -12), (928, 112), (908, 131), (372, 131), (352, 112)]
    th = 0.10
    m.add(prism("console_body", [lift(px, py) for px, py in outline[::-1]], th, "ivory",
                origin=sub(P0, mul(n, th / 2)), s_axis=U, t_axis=V))
    plate("console_panel", rrect_px(360, 84, 920, 127, 8), "lacquer", 0.0, 0.002)
    edge = [plane_point(lift(px, py), 0.0) for px, py in outline]
    for a, b in zip(edge, edge[1:] + edge[:1]):
        m.add(cylinder_between("console_edge", a, b, 0.006, "chrome", 6))
    for p in edge:
        m.add(sphere("console_joint", 0.0063, "chrome", 6, 3).transformed(IDENTITY, p))

    rect_instrument("comms", 372, 5, 908, 81, 8, 4)
    # Two rows of one height; the signs at both ends are as high as the two together. As seen from
    # the seat the red above, between and below them is equally high: the screen's frame above and
    # the chrome edge below both stand out and hide some of the panel, so the numbers are not even.
    top, bottom = (90.3, 102.3), (109.7, 121.7)
    rect_instrument("incoming", 372, top[0], 402, bottom[1], 4, 2)
    rect_instrument("guns", 878, top[0], 908, bottom[1], 4, 2)
    rect_instrument("missile", 412, top[0], 620, top[1], 3, 2)
    rect_instrument("beam", 628, top[0], 752, top[1], 3, 2)
    rect_instrument("beam_charge", 760, top[0], 868, top[1], 3, 2)
    rect_instrument("status", 412, bottom[0], 676, bottom[1], 3, 2)
    # Three lamps with their names across them: the jammer, an enemy's lock, the afterburner.
    for k, name in enumerate(("jammer", "lock_warning", "burn")):
        rect_instrument(name, 684 + 64 * k, bottom[0], 740 + 64 * k, bottom[1], 3, 2)
    return m, rects


def write_instruments(rects):
    """Writes guard_cockpit.instruments.yaml: each instrument as a 2D rectangle in the
    1280x720 design space, for the views that do not show the model. (On the model its place
    is the faces with the material `instrument_<name>`.)
    Written by hand (no YAML library) in a fixed order, so the file is deterministic.
    Replaces the older guard_cockpit.instruments.ini, which is removed."""
    folder = os.path.join(PACK, "models")
    old = os.path.join(folder, "guard_cockpit.instruments.ini")
    if os.path.exists(old):
        os.remove(old)
    order = ["message", "radar_front", "radar_rear", "mfd", "speed", "gauge2", "ship_status", "gauge4", "power", "systems"]

    with open(os.path.join(folder, "guard_cockpit.instruments.yaml"), "w", newline="\n") as fh:
        fh.write("# Instrument placement for guard_cockpit.obj, generated by tools/default_assets/models.py.\n")
        fh.write("instruments:          # 2D rectangles in the 1280x720 design space (as before)\n")
        for k in order:
            fh.write(f"  {k}: [{', '.join(str(v) for v in rects[k])}]\n")


# ---------------------------------------------------------------------------------------
# Building everything
# ---------------------------------------------------------------------------------------

# Model builder, number of debris pieces, debris seed.
# ---------------------------------------------------------------------------------------
# The visitors: no fins, no domes, no exhausts. The shapes are those of the reports: the dark
# triangle with a lamp at each corner, the wide wedge rimmed with lights, the seamless ball,
# the cube inside a sphere, and the smooth white capsule.
# ---------------------------------------------------------------------------------------

def slab(name, outline, half, mat, rim, bevel=0.88, uv=None):
    """A flat craft seen from above as `outline` ((x, z) points): a wide rim band between two
    smaller faces, so its edge catches the light. Three prisms, one on another."""
    small = [(x * bevel, z * bevel) for x, z in outline]
    parts = []
    for y, pts, t, m in ((0, outline, half * 0.7, rim), (half * 0.65, small, half * 0.7, mat),
                         (-half * 0.65, small, half * 0.7, mat)):
        parts.append(prism(name, pts, t, m, origin=(0, y, 0), s_axis=(1, 0, 0), t_axis=(0, 0, 1), uv=uv, side_mat="trim"))
    return parts


def lamp(m, at, r, mat="lamp", up=False):
    """A round lamp let into the hull, showing below (and above, with `up`)."""
    m.add(sphere("lamp", r, mat, 12, 6).transformed(scale_m(1, 0.55, 1), at))
    if up:
        m.add(sphere("lamp", r * 0.8, mat, 12, 6).transformed(scale_m(1, 0.55, 1), (at[0], -at[1], at[2])))


def visitor_triangle():
    """~22 m a side: a flat dark triangle with cut corners, a white lamp at each and a red one
    in the middle. Lighter panels and seams keep it in sight against empty space."""
    m = Model("visitor_triangle", VISITOR, FIGHTER)
    corner = [(0.0, -13.0), (11.3, 7.5), (-11.3, 7.5)]
    outline = []
    for k, c in enumerate(corner):  # each corner is cut back a little
        for other in (corner[k - 1], corner[(k + 1) % 3]):
            d = ((other[0] - c[0]) * 0.09, (other[1] - c[1]) * 0.09)
            outline.append((c[0] + d[0], c[1] + d[1]))
    for p in slab("body", outline, 1.5, "hull", "rim", uv=(0, 1, 0, 1)):
        m.add(p)
    for x, z in corner:
        lamp(m, (x * 0.74, -1.5, z * 0.74), 1.25, up=True)
        # A rib from the middle to each lamp, above and below.
        for s in (-1, 1):
            a, b = (x * 0.16, s * 1.48, z * 0.16), (x * 0.64, s * 1.48, z * 0.64)
            m.add(cylinder_between("rib", a, b, 0.22, "trim", 6))
    lamp(m, (0, -1.6, 0), 1.7, "heart", up=True)
    for s in (-1, 1):
        m.add(torus("eye", 2.1, 0.2, "trim", 24, 5).transformed(Z_TO_Y, (0, s * 1.5, 0)))
    return m


def visitor_wedge():
    """~46 m across: a broad boomerang, lights along its leading edge, a violet strip behind."""
    m = Model("visitor_wedge", VISITOR, CAPITAL)
    half = [(0.0, -11.0), (23.0, 8.0), (22.0, 11.5), (17.5, 11.0), (4.5, 3.2)]
    outline = half + [(0.0, 2.4)] + [(-x, z) for x, z in reversed(half[1:])]
    for p in slab("body", outline, 1.9, "hull", "rim", 0.9, uv=(0, 1, 0, 1)):
        m.add(p)
    for k in range(6):
        t = 0.09 + 0.165 * k
        x, z = 23.0 * t, -11.0 + 19.0 * t
        for s in (-1, 1):
            m.add(sphere("light", 0.85, "lamp" if k % 2 == 0 else "amber", 10, 6).transformed(IDENTITY, (s * x, 0, z)))
    for s in (-1, 1):
        m.add(cylinder_between("strip", (s * 5.0, 0, 3.6), (s * 16.5, 0, 10.4), 0.5, "violet", 8))
        m.add(cylinder_between("spine", (0, s * 1.85, -8.0), (0, s * 1.85, 1.2), 0.5, "trim", 8, radius_b=0.3))
    lamp(m, (0, -2.0, -4.0), 1.6, "heart")
    return m


def visitor_sphere():
    """~9 m: a seamless ball of pale metal, a hair-thin belt of light about it."""
    m = Model("visitor_sphere", VISITOR, FIGHTER)
    m.add(sphere("body", 4.5, "pearl", 28, 16, uv=(0, 1, 0, 1), u_repeat=2))
    m.add(torus("belt", 4.5, 0.13, "violet", 40, 5).transformed(Z_TO_Y))
    for z in (-1, 1):
        m.add(sphere("pole", 0.8, "lamp", 14, 8).transformed(IDENTITY, (0, 0, z * 4.1)))
    return m


def visitor_drone():
    """~3 m: a dark cube in a clear ball. There is no glass in these models, so the ball is
    the hoops where light catches it, and the cube's corners just touch them."""
    m = Model("visitor_drone", VISITOR, FIGHTER)
    turn = rot_x(35)
    m.add(box("cube", -0.85, 0.85, -0.85, 0.85, -0.85, 0.85, "rim").transformed(turn))
    for axis in (IDENTITY, Z_TO_Y, frame_from_z((1, 0, 0))):
        m.add(torus("hoop", 1.6, 0.09, "glass", 28, 5).transformed(axis))
    for d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)):
        m.add(sphere("spark", 0.24, "violet", 8, 5).transformed(IDENTITY, mul(mat_apply(turn, d), 0.88)))
    return m


def visitor_probe():
    """~12 m: a smooth white capsule, no wings, no windows, two short stubs beneath."""
    m = Model("visitor_probe", VISITOR, FIGHTER)
    r, z = 2.0, 4.0
    prof = [(-z - r * math.cos(a), r * math.sin(a), "pearl") for a in (math.pi / 2 * k / 6 for k in range(7))]
    prof += [(z + r * math.sin(a), r * math.cos(a), "pearl") for a in (math.pi / 2 * k / 6 for k in range(6))] + [(z + r, 0.0, "pearl")]
    m.add(lathe("body", prof, "pearl", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2))
    for s in (-1, 1):
        m.add(cylinder_between("stub", (0, -1.8, s * 2.2), (0, -2.7, s * 2.2 + 0.5), 0.3, "trim", 8, radius_b=0.18))
    m.add(torus("band", 2.02, 0.09, "violet", 28, 5))
    return m


def dominion_carrier():
    """Dominion carrier, ~280 m: a broad black keel under a great disc, a crown of domes on it, a
    lit hangar mouth under the bow and eight gun mounts that look every way."""
    m = Model("dominion_carrier", dict(DOMINION, **SLOT), CAPITAL + 2000)
    prof = [(-104.0, 0.0, "glow"), (-102.0, 6.0, "chrome"), (-98.0, 11.0, "black"), (-60.0, 20.0, "hull"),
            (50.0, 23.0, "hull"), (54.0, 25.0, "chrome"), (62.0, 25.0, "chrome"), (66.0, 21.0, "violet"), (118.0, 12.0, "violet")]
    m.add(lathe("keel", prof, "hull", 28, uv=(0, 1, 0, 1), u_repeat=8).transformed(scale_m(1.25, 0.95, 1)))
    # The great disc on its back.
    m.add(upright(lathe("disc", saucer_profile(78, 9.0, 11.0, 44), "hull", 44, uv=(0, 1, 0, 1), uv_mode="around",
                        u_repeat=8), y=27.0, z=4.0))
    m.add(upright(dome("crown", 37.0, 34.0, 17.0, "dome", 28), z=4.0))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        m.add(upright(dome("bubble", 36.0, 8.0, 5.0, "violet", 14), x=56 * math.sin(r), z=4.0 + 56 * math.cos(r)))
    m.add(box("neck", -12.0, 12.0, 14.0, 24.0, -34.0, 40.0, "black"))
    # The hangar: a long violet box under the keel, its mouth forward, dark behind the glow.
    m.add(box("hangar", -19.0, 19.0, -45.0, -14.0, -58.0, 46.0, "violet"))
    for y0, y1, x0, x1 in ((-46.5, -42.0, -21, 21), (-17.0, -12.5, -21, 21), (-42.0, -17.0, -21, -16.5), (-42.0, -17.0, 16.5, 21)):
        m.add(box("frame", x0, x1, y0, y1, -62.0, -58.0, "chrome"))
    m.add(box("mouth", -16.5, 16.5, -42.0, -17.0, -59.0, -58.2, "glow"))
    for s in (-1, 1):
        x = s * 52.0
        for z in (34.0, 72.0):
            m.add(cylinder_between("spar", (s * 20.0, -4, z), (x, -8.0, z), 2.6, "black", 8))
        drum = ogive(8.0, 24.0, 12.0, 5, "violet") + [(84.0, 12.5, "hull"), (88.0, 13.5, "chrome"), (96.0, 10.5, "black")]
        m.add(lathe("drum", drum, "hull", 20, uv=(0, 1, 0, 1), u_repeat=4).transformed(IDENTITY, (x, -8.0, 0)))
        m.add(bell("engine", 95.0, 16.0, 7.0, 11.0, 18, "chrome", "dark", "glow").transformed(IDENTITY, (x, -8.0, 0)))
    m.add(bell("engine", 117.0, 20.0, 8.0, 13.0, 20, "chrome", "dark", "glow"))
    guns = [((0, 53.5, 4), (0, 1, 0)), ((66, 35.4, -36), (0, 1, 0)), ((-66, 35.4, -36), (0, 1, 0)),
            ((0, -45, -6), (0, -1, 0)), ((78, 27, 6), (1, 0, 0)), ((-78, 27, 6), (-1, 0, 0)),
            ((0, 18.5, -74), (0, 1, 0)), ((0, -20.6, 76), (0, -1, 0))]
    for k, (at, normal) in enumerate(guns, start=1):
        m.add(slot(f"slot_gun{k}", at, normal, 3.0))
    m.add(slot("slot_shield1", (0, 21.0, 88), (0, 1, 0), 3.0))
    m.add(slot("slot_hangar", (0, -29.5, -60), (0, 0, -1), 2.0))
    return m


def science_station():
    """Station of the Interstellar Science Consortium, ~170 m: a white globe in a tilted hoop, a
    mast with a great dish on top and three glass gardens on arms. It docks visitors top and
    bottom, and at the end of each arm."""
    m = Model("science_station", dict(GUARD, **SLOT, garden=((0.35, 0.8, 0.5), None), blue=((0.2, 0.45, 0.75), None)), CAPITAL)
    m.add(sphere("globe", 34, "cream", 32, 18))
    m.add(upright(torus("belt", 34.6, 2.2, "blue", 40, 8)))
    m.add(torus("hoop", 58, 2.6, "chrome", 48, 8).transformed(frame_from_z(norm((0.35, 1.0, 0.2)))))
    m.add(cylinder_between("mast", (0, 32, 0), (0, 62, 0), 4.0, "chrome", 12))
    dish = [(0.0, 1.5, "chrome"), (3.0, 12.0, "cream"), (9.0, 22.0, "chrome"), (9.6, 22.0, "cream"), (4.0, 11.0, "cream"), (1.2, 0.0, "cream")]
    m.add(lathe("dish", dish, "cream", 28).transformed(frame_from_z(norm((0.3, 1.0, -0.5))), (0, 62, 0)))
    m.add(cylinder_between("stem", (0, -32, 0), (0, -66, 0), 5.5, "chrome", 12))
    m.add(upright(lathe("lock", [(-76, 5, "chrome"), (-74, 10, "blue"), (-64, 10, "cream"), (-62, 6, "chrome")], "cream", 20)))
    for a in (30, 150, 270):
        d = horizontal(a)
        end = mul(d, 70)
        m.add(cylinder_between("arm", mul(d, 32), end, 3.0, "chrome", 10))
        m.add(ellipsoid("garden", end, (13, 9, 13), "glass", 20, 10))
        m.add(upright(torus("rim", 13.2, 1.1, "blue", 24, 6), x=end[0], y=end[1], z=end[2]))
        m.add(ellipsoid("trees", add(end, (0, 1.5, 0)), (8.5, 9.6, 8.5), "garden", 12, 6))
    for k, a in enumerate((90, 210, 330), start=1):
        d = horizontal(a)
        m.add(slot(f"slot_turret{k}", mul(d, 36.6), d, 2.0))
    m.add(slot("slot_shield1", (0, 24.0, 24.0), norm((0, 1, 1)), 2.0))
    m.add(slot("slot_dock1", (0, -76, 0), (0, -1, 0), 2.0))
    for k, a in enumerate((30, 150, 270), start=2):
        m.add(slot(f"slot_dock{k}", add(mul(horizontal(a), 70), (0, -9.2, 0)), (0, -1, 0), 2.0))
    return m


def science_ship():
    """The Consortium's research ship, ~60 m: a white hull with a glass nose, a blue band, a dish
    on its back and two long instrument booms."""
    m = Model("science_ship", dict(GUARD, **SLOT, white=((0.95, 0.95, 0.97), None), blue=((0.2, 0.45, 0.75), None)), FIGHTER + 1800)
    prof = ogive(-26, -14, 6.2, 5, "glass") + [(-13.6, 6.6, "chrome"), (-12.6, 6.6, "white"), (4, 6.8, "white"),
           (4.2, 7.1, "blue"), (8.0, 7.1, "blue"), (8.2, 6.7, "white"), (20, 5.4, "white"), (23, 4.2, "chrome")]
    m.add(lathe("hull", prof, "white", 24, uv=(0, 1, 0, 1), u_repeat=3))
    m.add(cylinder_between("mast", (0, 6, 0), (0, 11, 0), 0.7, "chrome", 8))
    dish = [(0.0, 0.6, "chrome"), (1.0, 4.0, "cream"), (3.0, 7.0, "chrome"), (3.3, 7.0, "cream"), (1.4, 3.6, "cream"), (0.6, 0.0, "cream")]
    m.add(lathe("dish", dish, "cream", 20).transformed(frame_from_z(norm((0, 1.0, -0.6))), (0, 11, 0)))
    for s in (-1, 1):
        m.add(cylinder_between("boom", (s * 5, 0, 2), (s * 19, 0, -6), 0.5, "chrome", 8))
        m.add(ellipsoid("sonde", (s * 19, 0, -6), (1.6, 1.6, 4.2), "blue", 12, 6))
        m.add(cylinder_between("strut", (s * 5, -1, 14), (s * 11, -1, 16), 0.9, "chrome", 8))
        drum = ogive(8, 11, 2.4, 4, "red") + [(21, 2.5, "chrome"), (22.5, 2.0, "chrome")]
        m.add(lathe("drum", drum, "cream", 14).transformed(IDENTITY, (s * 11, -1, 0)))
        m.add(bell("engine", 22, 4.5, 1.6, 2.4, 14).transformed(IDENTITY, (s * 11, -1, 0)))
    m.add(bell("engine", 22.5, 6, 2.4, 3.8, 16))
    m.add(slot("slot_pd", (0, 7.0, 13.0), (0, 1, 0), 1.0))
    return m


# ---------------------------------------------------------------------------------------
# What the player's enemies come in once they try harder (`better:`)
# ---------------------------------------------------------------------------------------

LOOT = dict(RAIDER, cream=((0.96, 0.91, 0.76), None), violet=((0.42, 0.16, 0.62), None), glow=(GLOW_GREEN, None))
OFFICERS = dict(DOMINION, gold=((0.95, 0.74, 0.25), None), lens=((0.80, 1.0, 0.72), None))


def tuned_rod():
    """A hot-rod from the Works, ~12 m: longer and lower than the Screamer, with a blower on its
    back, twin bells, and three chromed pipes down each side that sweep out past the tail."""
    m = Model("tuned_rod", RAIDER, FIGHTER)
    prof = ogive(-6.0, -3.2, 0.8, 5, "chrome", power=0.8) + [(-3.2, 0.85, "hull"), (-0.6, 1.0, "hull"), (1.6, 1.12, "hull"),
                                                 (2.6, 1.1, "flame"), (3.0, 1.1, "flame"), (3.6, 0.95, "chrome")]
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1)))
    for x in (-0.55, 0.55):
        m.add(bell("bell", 3.3, 2.0, 0.42, 0.85, 12, "chrome", "dark", "exhaust").transformed(IDENTITY, (x, 0, 0)))
    m.add(ellipsoid("canopy", (0, radius_at(prof, -0.2) * 0.8, -0.2), (0.5, 0.45, 1.0), "glass"))
    # The blower: a box of a thing with an open mouth, in front of the pilot's nose.
    top = radius_at(prof, -2.0)
    m.add(box("blower", -0.42, 0.42, top * 0.7, top + 0.62, -2.7, -1.5, "chrome"))
    m.add(box("blower_mouth", -0.34, 0.34, top + 0.1, top + 0.5, -2.85, -2.66, "dark"))
    for a in (62, 298):
        m.add(curved_fin(f"fin{a}", a, (0.85, 0.6, 3.2), (3.0, 3.4, 5.2), "flame", 0.34, 0.12))
    for k in range(3):
        y, z = 0.1 - k * 0.42, -2.8 + k * 0.7
        knee, end = (1.55, y - 0.05, z + 1.2), (2.3 - k * 0.12, y - 0.1, 4.6)
        for p in (cylinder_between("pipe", (0.75, y, z), knee, 0.15, "chrome", 6),
                  sphere("pipe_knee", 0.18, "chrome", 6, 4).transformed(IDENTITY, knee),
                  cylinder_between("pipe", knee, end, 0.15, "chrome", 6),
                  bell("pipe_tip", 0, 0.6, 0.15, 0.27, 6, "chrome", "dark", "exhaust").transformed(IDENTITY, sub(end, (0, 0, 0.05)))):
            m.add_mirrored_x(p)
    for p in gun("gun", (0.55, -0.75, -2.4), (0.55, -0.75, -5.4), 0.12, "chrome", "flame"):
        m.add_mirrored_x(p)
    return m


def magpie():
    """The Black Comet's late heavy rod, ~16 m: a rod hung in the rim of a stolen saucer, with a
    Dominion ray ball on one side and half a Guard rocket on the other. Nothing on it matches."""
    m = Model("magpie", LOOT, FIGHTER)
    prof = ogive(-7.0, -3.6, 1.25, 5, "chrome", power=0.8) + [(-3.6, 1.3, "hull"), (0.0, 1.5, "hull"), (3.6, 1.45, "hull"),
                                                 (5.0, 1.2, "chrome"), (5.4, 1.1, "chrome")]
    m.add(lathe("hull", prof, "hull", 18, uv=(0, 1, 0, 1)))
    m.add(bell("bell", 5.2, 2.8, 1.0, 2.0, 18, "chrome", "dark", "exhaust"))
    m.add(ellipsoid("canopy", (0, 1.15, -2.6), (0.6, 0.55, 1.1), "glass"))
    # The saucer's rim, a hoop round the waist, on four struts; its lamps still burn.
    m.add(torus("rim", 5.0, 0.42, "violet", 28, 6).transformed(scale_m(1, 1, 2.0), (0, 0, 1.0)))
    for a in (45, 135, 225, 315):
        r = math.radians(a)
        d = (math.sin(r), math.cos(r), 0)
        m.add(cylinder_between("strut", add(mul(d, 1.2), (0, 0, 1.0)), add(mul(d, 4.9), (0, 0, 1.0)), 0.22, "black", 6))
        m.add(sphere("lamp", 0.34, "glow", 6, 4).transformed(IDENTITY, add(mul(d, 5.4), (0, 0, 1.0))))
    # On the right the ray ball, on the left the Guard's rocket pod, cream and red no more.
    m.add(sphere("ray_ball", 0.95, "black", 10, 6).transformed(IDENTITY, (2.6, 0, -1.6)))
    m.add(cylinder_between("ray_arm", (1.1, 0, -0.4), (2.6, 0, -1.4), 0.3, "chrome", 6))
    for p in gun("ray", (2.6, 0, -2.2), (2.6, 0, -6.2), 0.18, "chrome", "glow", 0.36):
        m.add(p)
    pod = ogive(-5.0, -3.4, 0.72, 4, "flame") + [(2.0, 0.78, "cream"), (2.4, 0.55, "chrome")]
    m.add(lathe("pod", pod, "cream", 12).transformed(IDENTITY, (-2.6, 0, 0)))
    m.add(cylinder_between("pod_arm", (-1.1, 0, -0.6), (-2.3, 0, -0.6), 0.3, "chrome", 6))
    for a in (0, 180):
        m.add(curved_fin(f"fin{a}", a, (1.1, 2.4, 5.2), (3.8, 5.2, 7.4), "black", 0.4, 0.14))
    for p in gun("gun", (0, -1.0, -3.4), (0, -1.0, -7.4), 0.14, "chrome", "flame"):
        m.add(p)
    return m


def bad_debt():
    """The Bad Debt, ~19 m: a long-pattern Guard rocket painted black, needle-nosed, with one line of
    orange, four guns in the nose and four fins that begin half way along the hull."""
    m = Model("bad_debt", RAIDER, FIGHTER)
    prof = ogive(-10.0, -4.6, 0.95, 7, "black", power=0.85) + [(-4.6, 1.0, "flame"), (-4.25, 1.02, "black"),
                                                 (0.0, 1.25, "black"), (3.4, 1.28, "chrome"), (3.7, 1.27, "black"),
                                                 (6.2, 0.95, "black"), (6.6, 0.85, "chrome")]
    m.add(lathe("hull", prof, "black", 20))
    m.add(bell("bell", 6.4, 2.4, 0.8, 1.5, 18, "chrome", "dark", "exhaust"))
    m.add(ellipsoid("canopy", (0, 0.95, -2.2), (0.5, 0.5, 1.4), "glass"))
    for a in (45, 135, 225, 315):
        m.add(curved_fin(f"fin{a}", a, (0.95, -0.4, 6.0), (4.3, 6.2, 8.6), "black", 0.36, 0.1))
        r = math.radians(a)
        at = (math.sin(r) * 1.15, math.cos(r) * 1.15, 0)
        for p in gun("gun", add(at, (0, 0, -3.0)), add(at, (0, 0, -7.6)), 0.12, "chrome", "flame"):
            m.add(p)
        m.add(sphere("fin_tip", 0.2, "flame", 6, 4).transformed(IDENTITY, (math.sin(r) * 4.35, math.cos(r) * 4.35, 7.6)))
    m.add(fin_ring(radius_at(prof, 5.0), 4.3, 5.4, width=0.14, segments=24))
    return m


def monocle_saucer():
    """The Dominion's duellist, ~15 m: a disc as thin as a plate that carries a great round lens in a
    gilt ring upright on its bow, as the Regent carries his monocle."""
    m = Model("monocle_saucer", OFFICERS, FIGHTER)
    m.add(upright(lathe("disc", saucer_profile(7.5, 0.55, 0.5, 1.6), "hull", 24, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=3)))
    m.add(upright(dome("dome", 0.45, 1.6, 0.8, "dome", 16)))
    rim_lights(m, 7.52, 0.0, 8, 0.18)
    c = (0, 1.5, -5.4)
    m.add(torus("monocle", 1.75, 0.24, "gold", 24, 6).transformed(IDENTITY, c))
    m.add(ellipsoid("lens", c, (1.62, 1.62, 0.36), "lens", 16, 6))
    m.add(cylinder_between("lens_foot", (0, -0.1, -4.6), (0, 0.4, -5.4), 0.4, "black", 8))
    # The ray's coils behind the lens, and the cord that every monocle has.
    m.add(cylinder_between("coil", (0, 1.0, -1.2), (0, 1.5, -5.0), 0.3, "chrome", 8, radius_b=0.75))
    m.add(cylinder_between("cord", (1.6, 1.9, -5.4), (3.4, 0.3, -1.0), 0.09, "gold", 6))
    for a in (150, 210):  # two long tail vanes: it is made to turn away and run
        m.add(fin(f"vane{a}", a, [(5.6, -0.12), (10.0, 1.1), (10.4, 1.5), (6.6, 0.3)], "violet", 0.24, 0.08, axis="y"))
    return m


def marshal_saucer():
    """The officers' saucer, ~27 m: two discs one on the other like a cake, a tall crown with a
    gilt band, medals round the upper rim, and four rocket tubes under the bow."""
    m = Model("marshal_saucer", OFFICERS, FIGHTER)
    m.add(upright(lathe("disc", saucer_profile(13.0, 2.6, 2.0, 8.0), "hull", 26, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=5)))
    m.add(upright(lathe("deck", [(0, 8.2, "black"), (0.7, 8.6, "gold"), (1.3, 8.2, "hull"), (2.8, 5.2, "hull"), (3.1, 4.6, "gold")],
                        "hull", 24, uv=(0, 1, 0.55, 1), uv_mode="around", u_repeat=3), y=1.9))
    m.add(upright(dome("crown", 4.9, 4.4, 4.6, "dome", 18)))
    m.add(cylinder_between("mast", (0, 9.2, 0), (0, 12.6, 0), 0.22, "gold", 6, radius_b=0.0))
    rim_lights(m, 13.05, 0.0, 12, 0.4)
    for k in range(8):
        a = 2 * math.pi * (k + 0.5) / 8
        d = (math.sin(a), 0, -math.cos(a))
        m.add(sphere("medal", 0.55, "gold", 6, 4).transformed(IDENTITY, add(mul(d, 8.7), (0, 2.6, 0))))
    for x in (-3.0, -1.0, 1.0, 3.0):
        m.add(cylinder_between("tube", (x, -1.9, -4.5), (x, -1.9, -11.6), 0.62, "black", 8))
        m.add(sphere("rocket", 0.5, "glow", 6, 4).transformed(IDENTITY, (x, -1.9, -11.6)))
    for x in (-6.4, 6.4):
        m.add(sphere("turret", 1.2, "black", 8, 5).transformed(IDENTITY, (x, 1.3, -6.6)))
        for p in gun("ray", (x, 1.5, -7.4), (x, 1.7, -12.6), 0.24, "chrome", "glow", 0.5):
            m.add(p)
    return m


def screened_sentinel():
    """A robot sentinel with the screen that the first ones went without, ~9 m: the same tin body
    inside three hoops, with the lamp of the machine on its back."""
    m = robot_sentinel()
    m.name = "screened_sentinel"
    m.add(torus("hoop", 3.9, 0.16, "chrome", 18, 4).transformed(Z_TO_Y, (0, 0.5, 0)))
    for a in (45, -45):
        m.add(torus("hoop", 3.9, 0.12, "glow", 18, 4).transformed(rot_y(a), (0, 0.5, 0)))
    m.add(cylinder_between("screen_drum", (0, 0.2, 1.5), (0, 0.2, 2.6), 0.85, "violet", 10))
    m.add(sphere("screen_lamp", 0.6, "glow", 8, 5).transformed(IDENTITY, (0, 0.2, 2.8)))
    return m


PATCHES = dict(RAIDER, grey_green=((0.36, 0.54, 0.53), None), buff=((0.73, 0.64, 0.42), None), slate=((0.44, 0.50, 0.53), None),
               rust=((0.60, 0.29, 0.17), None), red=((0.82, 0.16, 0.08), None), brass=((0.85, 0.63, 0.12), None),
               bell=((0.54, 0.44, 0.31), None), tin=((0.79, 0.76, 0.69), None), glass=((0.62, 0.84, 0.81), None))


def patched_rod():
    """The Patchwork, ~10 m: a hot-rod made out of other rockets. The same lines as the Screamer, in
    plates of six previous owners, with a Guard Comet's fin and a stripe that nobody finished."""
    m = hotrod()
    far = reach_of(m)
    m.name, m.materials = "patched_rod", dict(PATCHES)
    paint = {"canopy": "glass", "fin125": "brass", "fin235": "rust", "fin_ring": "tin", "pipe": "slate", "pipe_tip": "rust"}
    parts = []
    for part in m.parts:
        if part.name == "fin_top":
            part = curved_fin("fin_top", 0, (0.88, 0.2, 2.9), (2.7, 3.85, 4.7), "red", 0.34, 0.12)
        elif part.name == "hull":
            # The same hull in more and shorter plates.
            prof = ogive(-5.0, -2.8, 0.9, 5, "chrome", power=0.8) + [
                (-2.8, 0.95, "tin"), (-1.9, 1.015, "tin"), (-1.0, 1.08, "tin"), (-0.2, 1.13, "tin"), (0.6, 1.18, "tin"),
                (1.8, 1.2, "tin"), (2.8, 1.08, "chrome"), (3.2, 0.96, "chrome")]
            part = lathe("hull", prof, "tin", 18)
            for f in part.faces:
                x, y, z = (sum(p[i] for p in f.pts) / len(f.pts) for i in range(3))
                if f.mat == "chrome":
                    continue
                a = math.atan2(y, abs(x))
                k = (int((z + 3) * 1.1) * 7 + int((a + 1.6) * 1.9) * 5 + (x > 0) * 3) % 6
                f.mat = ("grey_green", "grey_green", "buff", "slate", "grey_green", "rust")[k]
                if abs(a) < 0.2 and z < 0.6:  # the stripe stops there because the paint did
                    f.mat = "red"
        elif part.name in paint:
            part = part.recolor(paint[part.name]) if part.name != "pipe_tip" else part
        elif part.name == "bell":
            part = Part("bell", [Face("bell" if f.mat == "chrome" else f.mat, f.pts, f.uvs, f.nrm) for f in part.faces])
        parts.append(part)
    m.parts = parts
    check_reach(m, far)
    return m


LANDLADY = dict(RAIDER, rust=((0.48, 0.16, 0.10), None), yellow=((1.0, 0.79, 0.12), None), grey=((0.35, 0.37, 0.38), None))


def landlady():
    """The Landlady, ~29 m: a mining hauler that the Black Comet took with the rocks still in it, in
    flames from the cab to the tail, with a chromed drill."""
    m = prospector_hauler()
    m.name, m.materials = "landlady", dict(LANDLADY)
    paint = {"hopper": "rust", "rail": "yellow", "drill": "chrome", "drill_mount": "grey", "pod": "grey", "lamp": "glass"}
    for i, part in enumerate(m.parts):
        if part.name in paint:
            m.parts[i] = part.recolor(paint[part.name])
        elif part.name in ("hull", "cab"):
            # The raiders' flames, once from nose to tail: u along the ship, v across each side.
            for f in part.faces:
                across = 1 if max(p[0] for p in f.pts) - min(p[0] for p in f.pts) < 0.01 else 0
                half = 3.5 if part.name == "hull" else 3.4
                mid = 4.75 if part.name == "cab" and across == 1 else 0.0
                f.uvs = [(0.15 + 0.72 * (p[2] + 7) / 18, 0.25 + 0.22 * (p[across] - mid) / (half if across else 5.0)) for p in f.pts]
        else:
            part.faces = [Face("chrome" if f.mat == "steel" else f.mat, f.pts, f.uvs, f.nrm) for f in part.faces]
    return m


# Gateway Station: the hoop of the hyperspace gate, in real metres. The chart of it in the Archive
# and in the technical manual (`chart_gateway`) has the same parts.
GATE_RINGS = [(1, 285.0, 40.0), (2, 207.0, 120.0), (3, 130.0, 200.0)]  # number, radius, how far behind the hoop


def gateway_station():
    """The hyperspace gate at the lane to Earth, 800 m across: a white hoop with a gold rail on
    either side, and twelve navy coil houses with a lamp on each. The three rings in its mouth and
    the station under it are modules of their own (gateway_coil1-3, gateway_base)."""
    m = Model("gateway_station", dict(SENATE, chrome=(CHROME, None), **SLOT), CAPITAL)
    m.add(torus("hoop", 400.0, 30.0, "hull", 72, 10, uv=(0, 24, 0, 1)))
    m.add(torus("lit_edge", 369.0, 3.5, "exhaust", 72, 4))
    for z in (-26.0, 26.0):
        m.add(torus("rail", 406.0, 5.0, "gold", 72, 4).transformed(IDENTITY, (0, 0, z)))
    for k in range(12):
        a = math.radians(30 * k)
        d = (math.sin(a), math.cos(a), 0)
        m.add(cylinder_between("coil_house", mul(d, 356.0), mul(d, 462.0), 38.0, "navy", 14, radius_b=29.0))
        m.add(cylinder_between("collar", mul(d, 434.0), mul(d, 441.0), 35.5, "gold", 14, radius_b=34.5))
        if k != 6:  # (there the station's neck begins)
            m.add(sphere("lamp", 17.0, "gold", 10, 6).transformed(IDENTITY, mul(d, 474.0)))
    for k, a in enumerate((45, 135, 225, 315)):
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        m.add(slot(f"slot_turret{k + 1}", mul(d, 430.0), d, 3.0))
    for k, a in enumerate((75, 285)):
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        m.add(slot(f"slot_shield{k + 1}", mul(d, 430.0), d, 3.0))
    for k, _, z in GATE_RINGS:
        m.add(slot(f"slot_coil{k}", (0, 0, z), (0, 0, -1), 3.0))
    m.add(slot("slot_base", (0, -560.0, 0), (0, 0, -1), 3.0))
    return m


def gateway_coil(k, radius, _):
    """One of the gate's three rings: the white ring of a Guard power plant, as large as a
    stadium, with a gold band, a lit inner edge and four navy blades. It touches nothing."""
    m = Model(f"gateway_coil{k}", dict(SENATE, chrome=(CHROME, None)), CAPITAL)
    m.add(torus("ring", radius, 13.0, "white", 56, 8).transformed(scale_m(1, 1, 2.0)))
    m.add(torus("band", radius + 11.0, 4.0, "gold", 56, 4).transformed(scale_m(1, 1, 2.0)))
    m.add(torus("lit_edge", radius - 12.0, 2.5, "exhaust", 56, 4).transformed(scale_m(1, 1, 3.0)))
    for a in (45, 135, 225, 315):
        blade = [(radius + 8, -24.0), (radius + 8, 24.0), (radius + 34, 14.0), (radius + 34, -4.0)]
        m.add(fin(f"blade{a}", a, blade, "navy", 9.0, 4.0, root_s=radius + 8))
    return m


def gateway_base():
    """The manned station under the gate: a round house on a wide gold-edged deck, a neck up to the
    hoop, and the tapering foot with fins and rings that every Guard station has, but in the
    Senate's white, navy and gold."""
    m = Model("gateway_base", dict(SENATE, chrome=(CHROME, None), lights=((1.0, 0.92, 0.55), None), **SLOT), CAPITAL)
    prof = [(-330, 0.0, "gold"), (-326, 3.0, "gold"), (-232, 9.0, "gold"), (-226, 17, "navy"), (-218, 17, "white"),
            (-90, 62, "hull"), (-62, 74, "gold"), (-52, 78, "gold"), (-44, 104, "white"), (-20, 124, "white"),
            (-12, 178, "navy"), (-8, 186, "gold"), (8, 186, "gold"), (12, 178, "navy"), (16, 128, "white"),
            (22, 127, "lights"), (32, 122, "lights"), (36, 120, "white"), (56, 98, "white"), (68, 70, "gold"),
            (74, 62, "glass"), (84, 52, "glass"), (90, 40, "gold"), (96, 36, "navy"), (122, 34, "navy"), (122, 0.0, "navy")]
    m.add(upright(lathe("house", prof, "hull", 32, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=4)))
    for a in (0, 90, 180, 270):
        outline = [(10, -228), (58, -62), (72, -62), (158, -139), (158, -153), (17, -228)]
        m.add(fin(f"focuser{a}", a, outline, "navy", 12.0, 5.0, root_s=72, axis="y"))
    for at, y in ((98, -103), (127, -146), (84, -189)):
        m.add(upright(torus("focuser_ring", at, 3.8, "white", 40, 6).transformed(scale_m(1, 1, 2.4)), y=y))
    for a in (45, 135, 225, 315):  # berths for the freighters from Earth
        d = horizontal(a)
        m.add(cylinder_between("arm", mul(d, 180), mul(d, 232), 6.0, "chrome", 8))
        m.add(cylinder_between("cradle", add(mul(d, 240), (0, -16, 0)), add(mul(d, 240), (0, 16, 0)), 17.0, "navy", 14))
        m.add(cylinder_between("cradle_light", add(mul(d, 240), (0, 16, 0)), add(mul(d, 240), (0, 20, 0)), 9.0, "lights", 12))
    for k, a in enumerate((0, 180)):
        d = horizontal(a)
        m.add(slot(f"slot_turret{k + 1}", mul(d, 186), d, 2.0))
    return m


def repainted_turret(name, texture, **paint):
    """The Guard's turret in another service's colours. Only the material table changes: the parts
    keep asking for "red" and "teal", and the table says what those look like aboard this ship."""
    m = guard_turret()
    m.name = name
    m.materials = dict(GUARD, hull=((1, 1, 1), texture), **{k: (rgb, None) for k, rgb in paint.items()})
    return m


def senate_turret():
    return repainted_turret("senate_turret", "senate_turret.png", red=(0.10, 0.14, 0.38), chrome=(0.95, 0.74, 0.25),
                            teal=(0.70, 0.85, 1.0))


def raider_turret():
    return repainted_turret("raider_turret", "raider_turret.png", red=(1.0, 0.42, 0.06), teal=(1.0, 0.75, 0.25))


def senate_carrier():
    """Solar Senate carrier, ~310 m: a parliament with engines. A white needle with a gold spear for
    a nose, a broad flight deck through its waist, a colonnaded hangar under that, and on top a
    temple with a gold dome, in which the captain sits."""
    m = Model("senate_carrier", dict(SENATE, chrome=(CHROME, None), lights=((1.0, 0.92, 0.55), None), **SLOT), CAPITAL)
    prof = [(-165, 0.0, "gold"), (-150, 1.3, "gold"), (-143, 2.2, "gold")] + ogive(-143, -90, 21, 7, "white")[1:] + [
        (-89, 23, "gold"), (-84, 23, "gold"), (-83, 21.6, "hull"), (-20, 25, "hull"), (56, 25, "hull"), (57, 27, "gold"),
        (63, 27, "gold"), (64, 24.6, "navy"), (100, 18.5, "navy"), (118, 13.5, "gold"), (122, 13, "gold")]
    m.add(lathe("body", prof, "hull", 24, uv=(0, 1, 0, 1)))

    # The flight deck: a slab right through the hull, wider toward the stern, with a gold edge. The
    # navy runways and their lamps lie a little proud of it, so that no two faces share a plane.
    edge = [(-36, -66), (36, -66), (62, -14), (62, 74), (-62, 74), (-62, -14)]
    m.add(prism("deck", edge, 4.0, "white", (0, -16, 0), (1, 0, 0), (0, 0, 1), side_mat="gold"))
    for s in (-1, 1):
        runway = [(s * 33, -50), (s * 50, -14), (s * 56, -14), (s * 56, 70), (s * 33, 70)]
        m.add(prism("runway", runway, 4.8, "navy", (0, -16, 0), (1, 0, 0), (0, 0, 1)))
        for z in range(-2, 70, 20):
            m.add(box("runway_light", s * 44.5 - 0.9, s * 44.5 + 0.9, -13.8, -13.2, z, z + 8, "lights"))

    # The hangar under the deck: a navy hall between two rows of columns on a gold plinth, and the
    # lit mouth in front, between two more of them.
    m.add(box("hall", -21, 21, -41, -17.5, -46, 62, "navy"))
    m.add(box("mouth", -18, 18, -39, -20, -46.8, -45.5, "exhaust"))
    m.add(box("plinth", -33, 33, -45, -41, -54, 68, "white"))
    m.add(box("plinth_edge", -34, 34, -46.5, -44.5, -55, 69, "gold"))
    for s in (-1, 1):
        for k in range(6):
            z = -48 + k * 21.6
            m.add(cylinder_between("column", (s * 29, -41.5, z), (s * 29, -17.5, z), 2.3, "white", 6, radius_b=1.9))

    # The temple: steps, two rows of columns round a navy hall with lit windows, and a gabled roof.
    m.add(box("steps", -16, 16, 18, 26, -40, 46, "white"))
    m.add(box("floor", -14, 14, 25.5, 28, -37, 43, "gold"))
    m.add(box("court", -6.5, 6.5, 27.5, 41, -28, 36, "navy"))
    m.add(box("windows", -6.9, 6.9, 32, 37, -24, 32, "lights"))
    for k in range(6):
        for s in (-1, 1):
            z = -33 + k * 14.4
            m.add(cylinder_between("column", (s * 11, 27.6, z), (s * 11, 41.5, z), 1.7, "white", 6, radius_b=1.4))
    for s in (-1, 1):
        m.add(cylinder_between("column", (s * 4, 27.6, -33), (s * 4, 41.5, -33), 1.7, "white", 6, radius_b=1.4))
    m.add(box("architrave", -14, 14, 41, 44, -37, 43, "gold"))
    m.add(prism("roof", [(-14.6, 43.8), (14.6, 43.8), (0, 51)], 82, "white", (0, 0, 3), (1, 0, 0), (0, 1, 0)))
    # The Senate's sun over the front door.
    m.add(prism("sun", [((3.0 if k % 2 == 0 else 1.5) * math.sin(k * math.pi / 8),
                         (3.0 if k % 2 == 0 else 1.5) * math.cos(k * math.pi / 8)) for k in range(16)],
                1.2, "gold", (0, 46.9, -38.3), (1, 0, 0), (0, 1, 0)))

    # The dome: a drum with the bridge's windows all round, and a lantern that is always lit.
    drum = [(44, 13.2, "white"), (51, 13.2, "gold"), (52.5, 13.2, "glass"), (57, 12.4, "gold"), (58.5, 13.0, "gold")]
    for i in range(7):
        a = i / 6 * math.pi / 2
        drum.append((59 + 13 * math.sin(a), 2.2 + 9.9 * math.cos(a), "gold"))
    drum += [(75, 2.2, "lights"), (78, 2.0, "navy"), (80, 1.0, "gold"), (92, 0.0, "gold")]
    m.add(upright(lathe("dome", drum, "gold", 20), z=3.0))

    for a in (0, 135, 225):
        m.add(fin(f"fin{a}", a, [(20, 72), (15, 116), (48, 144), (52, 140), (52, 128)], "navy", 3.4, 1.4))
    for s in (-1, 1):
        x = s * 49
        nacelle = ogive(44, 60, 8, 5, "gold") + [(61, 8.2, "white"), (100, 8.2, "gold"), (103, 8.6, "gold"), (108, 6.5, "gold")]
        m.add(lathe("nacelle", nacelle, "white", 14).transformed(IDENTITY, (x, -16, 0)))
        m.add(bell("engine", 107, 15, 4.6, 7.6, 12, "gold", "dark", "exhaust").transformed(IDENTITY, (x, -16, 0)))
        m.add(cylinder_between("spar", (s * 14, -8, 90), (s * 45, -15, 90), 2.2, "gold", 8))
    m.add(bell("engine", 120, 21, 8, 12.5, 16, "gold", "dark", "exhaust"))

    for k, (at, normal) in enumerate([((0, 23.0, -62), (0, 1, 0)), ((0, -46.5, 6), (0, -1, 0)), ((61.8, -16, 30), (1, 0, 0)),
                                      ((-61.8, -16, 30), (-1, 0, 0))], start=1):
        m.add(slot(f"slot_gun{k}", at, normal, 3.0))
    m.add(slot("slot_hangar", (0, -29.5, -47.5), (0, 0, -1), 2.0))
    return m


BAILIFF = dict(PATCHES, hull=((1, 1, 1), "bailiff_hull.png"), cream=((0.96, 0.91, 0.76), None), violet=((0.42, 0.16, 0.62), None),
               felt=((0.13, 0.12, 0.14), None), white=((0.95, 0.95, 0.93), None))


def pirate_frigate():
    """The Bailiff, the Black Comet's frigate, ~118 m: a fat hot-rod with a grinning face painted
    on its prow and a bowler hat for a bridge. One engine came off a Guard ship and the other off
    a scrap heap, and every plate on it was somebody's."""
    m = Model("pirate_frigate", dict(BAILIFF, **SLOT), CAPITAL)
    # The head, the neck and the body; the face is in the texture (bailiff_hull).
    prof = ogive(-60, -44, 13, 6, "hull", power=0.62) + [
        (-36, 13.4, "hull"), (-27, 11.4, "chrome"), (-25, 11.4, "chrome"), (-24, 10.0, "hull"), (12, 11.6, "hull"),
        (12.5, 12.6, "chrome"), (16, 12.6, "chrome"), (16.5, 11.4, "hull"), (38, 8.6, "chrome"), (42, 7.6, "chrome")]
    m.add(lathe("body", prof, "hull", 20, uv=(0, 1, 0, 1)))
    m.add(sphere("nose", 2.3, "red", 8, 4).transformed(IDENTITY, (0, 0, -61)))

    # The hat. Its band is the bridge's window; it sits askew, as it should.
    hat = [(-0.6, 0.0, "felt"), (-0.6, 8.0, "felt"), (0.5, 10.6, "felt"), (1.3, 10.6, "felt"), (0.7, 7.4, "glass"),
           (3.2, 7.2, "felt"), (6.2, 6.6, "felt"), (8.6, 5.0, "felt"), (9.9, 2.6, "felt"), (10.3, 0.0, "felt")]
    m.add(upright(lathe("hat", hat, "felt", 14)).transformed(rot_z(-11), (1.2, 12.2, -40)))

    # Plates that were bolted on where something had been let in: (angle, z, width, length, skew, colour).
    for a, z, w, l, skew, mat in ((62, -14, 7, 9, 12, "grey_green"), (300, -8, 8, 7, -9, "rust"), (28, 6, 6, 8, -14, "buff"),
                                  (128, -6, 8, 11, 8, "tin"), (238, 2, 7, 8, 15, "slate"), (318, 27, 6, 9, 6, "cream"),
                                  (205, -15, 7, 6, -7, "violet")):
        r = math.radians(a)
        out, side = (math.sin(r), math.cos(r), 0.0), (math.cos(r), -math.sin(r), 0.0)
        c, k = math.cos(math.radians(skew)), math.sin(math.radians(skew))
        u, v = add(mul(side, c), (0, 0, k)), add(mul(side, -k), (0, 0, c))
        m.add(oriented_box("patch", mul(out, radius_at(prof, z) - 0.15), (u, out, v), (w / 2, 0.9, l / 2), mat))

    # Two engines that never met before: a Guard ship's on the left, a boiler on the right.
    left = ogive(-8, 0, 4.6, 4, "chrome") + [(1, 4.8, "red"), (5, 4.8, "cream"), (30, 4.8, "red"), (33, 4.0, "chrome"), (35, 3.4, "chrome")]
    right = ogive(-4, 1, 5.4, 3, "rust") + [(12, 5.6, "brass"), (14, 5.6, "slate"), (28, 5.6, "brass"), (30, 5.6, "flame"), (37, 4.0, "flame")]
    for x, pod, end in ((-20, left, 34.5), (20, right, 36.5)):
        m.add(lathe("pod", pod, "tin", 12).transformed(IDENTITY, (x, -2, 0)))
        m.add(bell("engine", end, 8, 2.8, 4.9, 10, "chrome" if x < 0 else "bell", "dark", "exhaust").transformed(IDENTITY, (x, -2, 0)))
        for z in (6, 26):
            m.add(cylinder_between("girder", (x * 0.4, 0, z), (x * 0.82, -2, z), 1.2, "slate", 4))
    m.add(bell("engine", 40, 17, 6.4, 11.0, 16, "chrome", "dark", "exhaust"))

    # Chromed pipes out of the hull's shoulders, along its side and past the stern.
    for k in range(2):
        z, y = -19 + k * 8, 6.4 - k * 3.6
        knee, end = (13.2 + k * 0.9, y + 1.6, z + 9), (14.6 + k * 0.9, y + 3.4, 38)
        for p in (cylinder_between("pipe", (7.6 + k, y, z), knee, 1.25, "chrome", 6),
                  sphere("pipe_knee", 1.5, "chrome", 6, 3).transformed(IDENTITY, knee),
                  cylinder_between("pipe", knee, end, 1.25, "chrome", 6),
                  bell("pipe_tip", 0, 5, 1.25, 2.3, 6, "chrome", "dark", "exhaust").transformed(IDENTITY, sub(end, (0, 0, 0.5)))):
            m.add_mirrored_x(p)

    m.add(curved_fin("fin_top", 0, (8.0, 14, 36), (25, 42, 53), "flame", 2.6, 0.9, steps=3))
    m.add(curved_fin("fin125", 125, (8.0, 14, 36), (22, 42, 53), "red", 2.6, 0.9, steps=3))
    m.add(curved_fin("fin235", 235, (8.0, 14, 36), (22, 42, 53), "grey_green", 2.6, 0.9, steps=3))

    # The flag, for anybody who has still not understood.
    m.add(cylinder_between("mast", (0, 9, 5), (0, 30, 9), 0.45, "brass", 6))
    m.add(prism("flag", [(10, 20.5), (21, 21.5), (21.5, 29), (9, 29)], 0.5, "black", (0, 0, 0), (0, 0, 1), (0, 1, 0)))
    m.add(prism("skull", [(15 + 1.9 * math.sin(k * math.pi / 4), 26.1 + 1.9 * math.cos(k * math.pi / 4)) for k in range(8)], 0.9,
                "white", (0, 0, 0), (0, 0, 1), (0, 1, 0)))
    for d in (-1, 1):
        bone = [(11.6, 23 - d * 1.1 - 0.35), (18.4, 23 + d * 1.1 - 0.35), (18.4, 23 + d * 1.1 + 0.35), (11.6, 23 - d * 1.1 + 0.35)]
        m.add(prism("bone", bone, 0.8 if d > 0 else 1.0, "white", (0, 0, 0), (0, 0, 1), (0, 1, 0)))

    m.add(slot("slot_gun1", (0, 10.9, -7), (0, 1, 0), 2.0))
    m.add(slot("slot_gun2", (-24.8, -2, 16), (-1, 0, 0), 2.0))
    m.add(slot("slot_gun3", (25.6, -2, 20), (1, 0, 0), 2.0))
    return m


# The board of directors': the Senate's shuttle as a company would order it.
CORPORATE = {
    "hull": ((1, 1, 1), "corporate_hull.png"),
    "teal": ((0.05, 0.50, 0.50), None),
    "cream": ((0.96, 0.93, 0.84), None),
    "chrome": ((0.90, 0.92, 0.96), None),
    "gold": ((0.95, 0.74, 0.25), None),
    "glass": ((0.60, 0.90, 1.0), None),
    "dark": ((0.10, 0.10, 0.12), None),
    "red": ((1.0, 0.16, 0.10), None),
    "exhaust": ((0.70, 1.0, 0.95), None),
}


def corporate_shuttle():
    """The board of directors' shuttle, ~22 m: the same boat as the others under a great deal of
    chrome. It has a grille, a figure on the bonnet, speed lines along the sides and the tail fins
    of an expensive motor car, each with its two red lamps."""
    m = shuttle("corporate_shuttle", CORPORATE, "teal", "chrome", "chrome", "dark", "glass")
    for s in (-1, 1):
        for k in range(3):  # speed lines, each shorter than the one above it
            y = 0.55 - 0.55 * k
            m.add(box("speed_line", s * 3.36 - 0.14, s * 3.36 + 0.14, y - 0.1, y + 0.1, -3.9 + k * 0.5, 4.8 - k * 1.5, "chrome"))
        # The motor-car fins on the engine drums, and the lamps that are their whole point.
        x = s * 4.1
        m.add(prism("tail_fin", [(0.9, 1.5), (0.9, 7.2), (1.5, 9.2), (2.9, 9.9), (2.5, 7.4)], [0.5, 0.5, 0.5, 0.16, 0.16], "teal",
                    (x, 0, 0), (0, 1, 0), (0, 0, 1), side_mat="chrome"))
        for y in (1.15, 1.75):
            m.add(lathe("tail_lamp", [(8.3, 0.22, "chrome"), (9.3, 0.26, "red"), (9.9, 0.0, "red")], "chrome", 8)
                  .transformed(IDENTITY, (x, y, 0)))
        m.add(torus("drum_ring", 1.3, 0.13, "gold", 16, 5).transformed(IDENTITY, (x, -0.2, 2.2)))
    for k in range(5):  # the grille
        m.add(box("grille", -1.5, 1.5, -1.66 + k * 0.17, -1.58 + k * 0.17, -8.1, -6.2, "chrome"))
    # The figure on the bonnet: somebody with wings, leaning into a wind that is not there.
    m.add(cylinder_between("figure", (0, 1.0, -7.9), (0, 2.1, -8.7), 0.17, "gold", 6, radius_b=0.07))
    m.add(prism("wings", [(0.0, -8.3), (0.75, -7.4), (0.0, -7.8), (-0.75, -7.4)], 0.1, "gold", (0, 1.65, 0), (1, 0, 0), (0, 0, 1)))
    return m


def senate_frigate():
    """Solar Senate frigate, ~125 m: the carrier's small sister. The same white needle with a gold
    spear, a navy hall with lit windows under the keel, gun decks like short wings, and instead of
    a temple only the round summer-house out of its garden, with the bridge in it."""
    m = Model("senate_frigate", dict(SENATE, chrome=(CHROME, None), lights=((1.0, 0.92, 0.55), None), **SLOT), CAPITAL)
    prof = [(-66, 0.0, "gold"), (-58, 0.7, "gold"), (-54, 1.2, "gold")] + ogive(-54, -32, 8.6, 6, "white")[1:] + [
        (-31.6, 9.4, "gold"), (-29.2, 9.4, "gold"), (-28.8, 8.8, "hull"), (-6, 9.8, "hull"), (22, 9.8, "hull"), (22.4, 10.7, "gold"),
        (25, 10.7, "gold"), (25.4, 9.6, "navy"), (40, 7.0, "navy"), (47, 5.2, "gold"), (49, 5.0, "gold")]
    m.add(lathe("body", prof, "hull", 24, uv=(0, 1, 0, 1)))
    # The gun decks, with a gold edge and a navy carpet a little proud of them.
    for s in (-1, 1):
        edge = [(s * 6, -22), (s * 13, -18), (s * 23, -1), (s * 23, 17), (s * 6, 21)]
        m.add(prism("deck", edge, 2.0, "white", (0, -4.0, 0), (1, 0, 0), (0, 0, 1), side_mat="gold"))
        carpet = [(s * 9, -15), (s * 12.5, -14), (s * 20, 0), (s * 20, 14), (s * 9, 16)]
        m.add(prism("carpet", carpet, 2.5, "navy", (0, -4.0, 0), (1, 0, 0), (0, 0, 1)))
        for z in (1, 7, 13):
            m.add(box("deck_light", s * 18.2 - 0.35, s * 18.2 + 0.35, -2.8, -2.5, z - 1.5, z + 1.5, "lights"))
    # The hall under the keel, between two rows of pilasters on a gold plinth.
    m.add(box("hall", -4.6, 4.6, -15.4, -7.5, -24, 24, "navy"))
    m.add(box("windows", -4.85, 4.85, -12.2, -10.4, -22, 22, "lights"))
    m.add(box("plinth", -6.4, 6.4, -16.8, -15.2, -27, 27, "gold"))
    for s in (-1, 1):
        for k in range(7):
            z = -23 + k * 7.67
            m.add(cylinder_between("column", (s * 5.5, -15.4, z), (s * 5.5, -6.5, z), 0.62, "white", 6, radius_b=0.5))
    # The summer-house: three steps, twelve columns round a glass bridge, and the gold dome.
    steps = [(6.0, 11.6, "white"), (9.6, 11.6, "white"), (9.6, 10.6, "white"), (10.8, 10.6, "white"), (10.8, 9.6, "gold"), (12.0, 9.6, "gold")]
    m.add(upright(lathe("steps", steps, "white", 24), z=-3.0))
    m.add(upright(lathe("bridge", [(11.8, 5.6, "navy"), (14.0, 5.6, "glass"), (18.0, 5.6, "navy"), (20.4, 5.6, "navy")], "navy", 16), z=-3.0))
    for k in range(12):
        d = horizontal(30 * k)
        m.add(cylinder_between("column", (8.2 * d[0], 11.8, -3 + 8.2 * d[2]), (8.2 * d[0], 20.3, -3 + 8.2 * d[2]), 0.72, "white", 6, radius_b=0.58))
    roof = [(20.0, 9.4, "gold"), (21.0, 9.8, "gold"), (22.0, 9.8, "gold"), (22.2, 8.4, "white"), (23.6, 8.4, "white")]
    for i in range(7):
        a = i / 6 * math.pi / 2
        roof.append((23.6 + 7.6 * math.sin(a), 1.3 + 6.8 * math.cos(a), "gold"))
    roof += [(33.0, 1.3, "lights"), (34.6, 1.2, "navy"), (35.8, 0.6, "gold"), (42.0, 0.0, "gold")]
    m.add(upright(lathe("dome", roof, "gold", 20), z=-3.0))
    for a in (0, 130, 230):
        m.add(fin(f"fin{a}", a, [(8.5, 24), (5.0, 46), (23, 60), (25, 58), (25, 52)], "navy", 1.5, 0.6))
    for s in (-1, 1):
        x = s * 20
        drum = ogive(14, 21, 3.6, 5, "gold") + [(21.4, 3.7, "white"), (39, 3.7, "gold"), (41, 4.0, "gold"), (43.5, 3.0, "gold")]
        m.add(lathe("nacelle", drum, "white", 14).transformed(IDENTITY, (x, -4, 0)))
        m.add(bell("engine", 43, 7, 2.1, 3.5, 12, "gold", "dark", "exhaust").transformed(IDENTITY, (x, -4, 0)))
        m.add(cylinder_between("spar", (s * 5, -2, 35), (s * 18, -4, 35), 1.1, "gold", 8))
    m.add(bell("engine", 48, 11, 3.2, 5.6, 16, "gold", "dark", "exhaust"))
    for k, (at, normal) in enumerate([((0, 9.0, -24), (0, 1, 0)), ((0, -16.8, 4), (0, -1, 0)), ((23, -4, 8), (1, 0, 0)),
                                      ((-23, -4, 8), (-1, 0, 0))], start=1):
        m.add(slot(f"slot_gun{k}", at, normal, 2.0))
    return m


def summit_station():
    """Concordia, the Senate's conference station, ~530 m across: a flower of white marble. A
    council chamber under a gold dome stands in a ring of twenty-four columns; six petals rise
    from under it with a landing pad at the tip of each, and six navy sepals droop between them
    with the guns. Nothing in it is hollow and no two arms are joined at their ends, so there is
    nowhere for a craft to fly in and not find the way out.

    The pads are the dock points: whoever docks sits on its belly on one, 236 m out, with nothing
    above it or beyond it."""
    m = Model("summit_station", dict(SENATE, petal=((1, 1, 1), "summit_petal.png"), wall=((1, 1, 1), "summit_chamber.png"),
                                     chrome=(CHROME, None), lights=((1.0, 0.92, 0.55), None), **SLOT), CAPITAL + 2000)
    # The calyx: a gold point below, a white bowl, a lit promenade, and the steps of the chamber.
    bowl = [(-205, 0.0, "gold"), (-134, 7.0, "gold"), (-130, 13, "navy"), (-118, 16, "white"),
            (-92, 25, "white"), (-66, 42, "white"), (-46, 66, "white"), (-34, 88, "gold"), (-29, 92, "navy"), (-27, 92, "lights"),
            (-20, 95, "navy"), (-17, 98, "white"), (-8, 116, "gold"), (-3, 119, "gold"), (1, 119, "white"), (1, 112, "white"),
            (7, 112, "white"), (7, 103, "white"), (13, 103, "white")]
    m.add(upright(lathe("calyx", bowl, "white", 32)))
    for k in range(6):
        a = 60 * k + 30
        m.add(fin(f"rib{a}", a, [(14, -126), (26, -94), (44, -68), (68, -48), (74, -48), (60, -72), (36, -108), (18, -132)], "gold", 3.0, 3.0, axis="y"))

    # The chamber and its columns.
    m.add(upright(lathe("chamber", [(12.5, 84), (55, 84)], "wall", 32, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=6)))
    for k in range(24):
        d = mul(horizontal(15 * k + 7.5), 95)
        m.add(cylinder_between("column", add(d, (0, 12.5, 0)), add(d, (0, 54.5, 0)), 3.4, "white", 8, radius_b=2.7))
    top = [(54, 101, "gold"), (56, 102, "white"), (63, 102, "gold"), (65, 105, "gold"), (67.5, 105, "gold"), (68, 90, "white"),
           (72, 82, "navy"), (74, 81, "glass"), (82, 81, "navy"), (84, 81, "gold"), (86, 84, "gold"), (88, 84, "gold")]
    for i in range(8):  # the dome leaves an eye in the middle, for the lantern
        a = math.radians(i * 81 / 7)
        top.append((88 + 62 * math.sin(a), 80 * math.cos(a), "gold"))
    top += [(150.5, 13, "white"), (153, 13, "lights"), (164, 12, "white"), (166, 14, "gold"), (168, 14, "gold"), (174, 9, "gold"),
            (215, 0.0, "gold")]
    m.add(upright(lathe("dome", top, "gold", 32)))
    for k in range(12):  # white ribs up the dome
        arc = [(80 * math.cos(t) + e, 88 + 62 * math.sin(t) + e * 0.8) for e, ts in ((1.6, range(0, 7)), (-3.0, range(6, -1, -1)))
               for t in (math.radians(j * 40 / 3) for j in ts)]
        m.add(fin("dome_rib", 30 * k, arc, "white", 2.2, 2.2, axis="y"))
    # The front door, over the petal at the nose: a flight of steps, six columns and a gable.
    m.add(box("porch", -36, 36, 2, 12.9, -136, -92, "white"))
    m.add(box("porch_step", -39, 39, 1, 8.5, -141, -92, "white"))
    for x in (-30, -18, -6, 6, 18, 30):
        m.add(cylinder_between("column", (x, 12.7, -130), (x, 54.5, -130), 3.2, "white", 8, radius_b=2.5))
    m.add(box("porch_beam", -37, 37, 54, 62, -137, -88, "gold"))
    m.add(prism("gable", [(-40, 61.5), (40, 61.5), (0, 80)], 66, "white", (0, 0, -106), (1, 0, 0), (0, 1, 0)))
    m.add(prism("gable_edge", [(-41.5, 61.7), (-37, 61.7), (0, 78.4), (37, 61.7), (41.5, 61.7), (0, 81.6)], 3.0, "gold",
                (0, 0, -139.5), (1, 0, 0), (0, 1, 0)))
    m.add(prism("sun", [((7.0 if k % 2 == 0 else 3.6) * math.sin(k * math.pi / 8),
                         (7.0 if k % 2 == 0 else 3.6) * math.cos(k * math.pi / 8)) for k in range(16)],
                2.4, "gold", (0, 69, -139.4), (1, 0, 0), (0, 1, 0)))

    # The petals. Each is a flat leaf laid along a line that climbs 8 degrees; its pad is level.
    leaf = [(0, 24), (26, 37), (56, 42), (84, 36), (108, 24), (128, 17)]
    outline = leaf + [(r, -w) for r, w in reversed(leaf)]
    climb = math.radians(8)
    for k in range(6):
        d = horizontal(60 * k)
        side = (-d[2], 0.0, d[0])
        along = add(mul(d, math.cos(climb)), (0, math.sin(climb), 0))
        root = add(mul(d, 95), (0, -2, 0))
        m.add(prism("petal", outline, 5.0, "petal", root, along, side, uv=(1 / 128, 1 / 88, 0, 0.5), side_mat="gold"))
        x, _, z = mul(d, DOCK_AT)
        pad = [(4, 6, "white"), (14, 27, "gold"), (19, 28, "navy"), (19, 21, "white"), (19.3, 20.5, "white"), (19.3, 17.5, "navy")]
        m.add(upright(lathe("pad", pad, "navy", 18), x=x, z=z))
        for j in range(6):  # landing lamps round the edge
            e = mul(horizontal(60 * j), 24.0)
            m.add(upright(lathe("pad_lamp", [(18.5, 1.6, "lights"), (20.6, 0.0, "lights")], "lights", 4), x=x + e[0], z=z + e[2]))
        m.add(cylinder_between("stem", add(mul(d, 64), (0, -40, 0)), add(mul(d, 228), (0, 8, 0)), 4.5, "gold", 8, radius_b=3.0))
        m.add(slot(f"slot_dock{k + 1}", add(mul(d, DOCK_AT), (0, 19.5, 0)), (0, 1, 0), 3.0))

    # The sepals: navy, hanging a little, each with a round gun house at its tip.
    leaf = [(0, 15), (28, 19), (56, 14), (84, 6)]
    outline = leaf + [(r, -w) for r, w in reversed(leaf)]
    droop = math.radians(-14)
    for k in range(6):
        d = horizontal(60 * k + 30)
        along = add(mul(d, math.cos(droop)), (0, math.sin(droop), 0))
        m.add(prism("sepal", outline, 6.0, "navy", add(mul(d, 95), (0, -9, 0)), along, (-d[2], 0.0, d[0]), side_mat="gold"))
        x, _, z = mul(d, 178)
        house = [(-41, 9, "gold"), (-38, 11.5, "white"), (-34, 11.5, "lights"), (-31, 11.5, "white"), (-23, 11.5, "gold"), (-20, 9, "gold")]
        m.add(upright(lathe("gun_house", house, "white", 12), x=x, z=z))
        up = k % 2 == 0
        at = (x, -20 if up else -41, z)
        normal = (0, 1 if up else -1, 0)
        # Guns at 30, 90, 210 and 270 degrees, by turns above and below; shields at the other two.
        name = {0: "turret1", 1: "turret2", 3: "turret3", 4: "turret4", 2: "shield1", 5: "shield2"}[k]
        m.add(slot(f"slot_{name}", at, normal, 3.0))
    return m


DOCK_AT = 236.0  # how far out the middle of each of Concordia's landing pads lies


def visitor_great_wedge():
    """~620 m long: a dark arrowhead with a ridge along its back and nothing else on it. One thin
    seam runs round its edge, with faint lamps in it, and there are three dull ones and a red one
    underneath, which is all that anybody who was under it remembers."""
    m = Model("visitor_great_wedge", dict(VISITOR, hull=((1, 1, 1), "visitor_vast.png"), dim=((0.62, 0.66, 0.74), None), ember=((0.72, 0.17, 0.14), None)), CAPITAL)
    half = [(0.0, -330.0), (196.0, 236.0), (186.0, 262.0), (70.0, 222.0)]
    edge = half + [(0.0, 206.0)] + [(-x, z) for x, z in reversed(half[1:])]
    # The seam: a band a little way in from the hull's edge, so that it lies in a groove.
    m.add(prism("seam", [(x * 0.975, 8 + (z - 8) * 0.975) for x, z in edge], 9.0, "rim", (0, 0, 0), (1, 0, 0), (0, 0, 1)))

    def shell(up, rise, crown):
        """Half the hull: a roof over the outline at height 3, climbing to a flat-topped ridge
        (`crown`: (x, z, share of the full rise) points, as many as the outline has)."""
        low = [(x, up * 3.0, z) for x, z in edge]
        high = [(x, up * (3.0 + rise * h), z) for x, z, h in crown]
        uv = lambda p: (p[0] / 170.0, p[2] / 170.0)
        faces = []
        n = len(low)
        for i in range(n):
            j = (i + 1) % n
            # Triangles, because these quads are not flat.
            for tri in ((low[i], low[j], high[j]), (low[i], high[j], high[i])):
                faces.append(Face("hull", tri, [uv(p) for p in tri]))
        for poly, sign in ((low, 1), (high, -1)):
            for a, b, c in triangulate([(p[0], p[2]) for p in (low if sign == 1 else high)]):
                tri = (poly[a], poly[b], poly[c])
                # The caps are wound by hand: the lid looks out, the bottom looks in to the seam.
                faces.append(Face("hull" if sign == -1 else "rim", tri, [uv(p) for p in tri]))
        return orient(Part("shell", faces))

    crown = [(0.0, -250.0, 0.16), (34.0, 110.0, 1.0), (40.0, 168.0, 0.9), (20.0, 186.0, 0.8)]
    crown = crown + [(0.0, 180.0, 0.82)] + [(-x, z, h) for x, z, h in reversed(crown[1:])]
    m.add(shell(1, 56.0, crown))
    m.add(shell(-1, 30.0, crown))
    # Faint lamps in the seam, along both edges and across the stern.
    for s in (-1, 1):
        for k in range(9):
            t = 0.06 + 0.11 * k
            m.add(sphere("light", 2.4, "dim", 8, 5).transformed(IDENTITY, (s * 196 * t, 0, -330 + 566 * t)))
        for k in range(3):
            t = 0.2 + 0.3 * k
            m.add(sphere("light", 2.4, "violet", 8, 5).transformed(IDENTITY, (s * (186 - 116 * t), 0, 262 - 40 * t)))
    for at, r, mat in (((0, -12.5, -190), 9.0, "dim"), ((96, -12.5, 170), 9.0, "dim"), ((-96, -12.5, 170), 9.0, "dim"), ((0, -33.0, 120), 13.0, "ember")):
        m.add(sphere("lamp", r, mat, 20, 8).transformed(scale_m(1, 0.3, 1), at))
    return m


# The Regent's: black (a plum, or it would be a hole in the stars), violet satin, and gold.
REGENT = dict(DOMINION, hull=((1, 1, 1), "regent_hull.png"), cape=((1, 1, 1), "regent_cape.png"), glass=((1, 1, 1), "regent_lens.png"),
              black=((0.15, 0.12, 0.19), None), dark=((0.07, 0.055, 0.09), None), satin=((0.44, 0.14, 0.64), None),
              gold=((0.95, 0.74, 0.25), None), **SLOT)
CITADEL = dict(REGENT, hull=((1, 1, 1), "citadel_hull.png"), wall=((1, 1, 1), "citadel_wall.png"))


def sheet(name, at, rows, cols, out, lining, hem, thick, uv=False):
    """A curved sheet of cloth or plate as a closed solid: capes, collars, curved vanes. `at(i, k)`
    gives the point of the outer face at row `i` and column `k`; walking down the rows and then
    along the columns turns anticlockwise when it is seen from outside. The lining lies
    `thick` metres under it, and the edges are `hem`. Both faces are shaded smooth: a point's normal
    is taken from its neighbours'. With `uv` the picture lies over the outer face once."""
    P = [[at(i, k) for k in range(cols + 1)] for i in range(rows + 1)]

    def normal(i, k):
        down = sub(P[min(i + 1, rows)][k], P[max(i - 1, 0)][k])
        along = sub(P[i][min(k + 1, cols)], P[i][max(k - 1, 0)])
        return norm(cross(down, along))
    N = [[normal(i, k) for k in range(cols + 1)] for i in range(rows + 1)]
    Q = [[sub(P[i][k], mul(N[i][k], thick)) for k in range(cols + 1)] for i in range(rows + 1)]
    faces = []
    for i in range(rows):
        for k in range(cols):
            a, b, c, d = (i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)
            # Triangles, because these quads are not flat.
            for tri in ((a, b, c), (a, c, d)):
                front, back = Face(out, [P[x][y] for x, y in tri], [(y / cols, x / rows) for x, y in tri] if uv else None), \
                    Face(lining, [Q[x][y] for x, y in tri[::-1]])
                # At a tight corner a neighbour may look the other way: there the face stays flat.
                for f, nrm in ((front, [N[x][y] for x, y in tri]), (back, [mul(N[x][y], -1) for x, y in tri[::-1]])):
                    side = cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0]))
                    if min(dot(v, side) for v in nrm) > 0.05 * length(side):
                        f.nrm = nrm
                    faces.append(f)

    def edge(a, b):
        (p, q), (r, s) = a, b
        faces.append(Face(hem, [Q[p][q], Q[r][s], P[r][s]]))
        faces.append(Face(hem, [Q[p][q], P[r][s], P[p][q]]))
    for k in range(cols):
        edge((0, k + 1), (0, k))
        edge((rows, k), (rows, k + 1))
    for i in range(rows):
        edge((i, 0), (i + 1, 0))
        edge((i + 1, cols), (i, cols))
    return Part(name, faces)


def monocle(m, at, r, band, segments=32, sides=6, bulge=0.16):
    """A monocle that looks along Z: a glass of radius `r` in a gold ring `band` thick, with a
    thinner ring of satin inside it."""
    m.add(torus("monocle", r + band * 0.8, band, "gold", segments, sides).transformed(IDENTITY, at))
    m.add(torus("monocle_seat", r - band * 0.25, band * 0.45, "satin", segments, 3).transformed(IDENTITY, at))
    prof = [(-r * bulge, 0.0), (-r * bulge * 0.84, r * 0.4), (-r * bulge * 0.45, r * 0.74), (0.0, r),
            (r * bulge * 0.45, r * 0.74), (r * bulge * 0.84, r * 0.4), (r * bulge, 0.0)]
    m.add(lathe("lens", prof, "glass", segments, uv=(0, 1, 0, 1), uv_mode="around", crease=90).transformed(IDENTITY, at))


def chain(m, points, size, segments=7):
    """A gold chain through `points`: one link at each, every other one turned on its side."""
    for i, p in enumerate(points):
        q, o = points[min(i + 1, len(points) - 1)], points[max(i - 1, 0)]
        link = torus("link", size, size * 0.27, "gold", segments, 3).transformed(scale_m(0.72, 1.25, 1))
        link = link.transformed(rot_x(90))                       # the long way of the link along Z
        if i % 2:
            link = link.transformed(rot_z(90))
        m.add(link.transformed(frame_from_z(sub(q, o)), p))


def regent_ship():
    """The Regent's own ship, ~105 m: his portrait, as he would like to be remembered. A gigantic
    monocle in front with its chain down one side, a high collar behind it, a hat for a bridge, a
    black cape with a violet lining over the whole of the hull, coat tails, and, as with its
    owner, nothing where the face should be.

    The carriage entrance hangs under it, lower than anything else, so that a shuttle that comes
    from below its level has no part of the ship in its way."""
    m = Model("regent_ship", REGENT, CAPITAL + 2000)
    # The body, which one only sees from below and behind.
    prof = [(-36, 21.0, "gold"), (-34.6, 20.4, "black"), (-29, 14.5, "satin"), (-26, 14.2, "hull"), (-10, 15.6, "hull"), (10, 14.2, "hull"),
            (30, 10.4, "hull"), (43, 7.0, "gold"), (45.5, 7.2, "gold"), (46, 6.2, "satin"), (51, 4.8, "satin")]
    m.add(lathe("body", prof, "hull", 24, uv=(0, 1, 0, 1), cap_mat="dark").transformed(scale_m(1.1, 0.92, 1), (0, 2, 0)))
    eye = (0, 4, -38.5)
    monocle(m, eye, 21.0, 2.7)
    for a in (45, 135, 225, 315):  # the claws that hold it
        d = (math.sin(math.radians(a)), math.cos(math.radians(a)), 0)
        m.add(cylinder_between("claw", add(add(eye, mul(d, 25.5)), (0, 0, -1.6)), add(mul(d, 15), (0, 2, -27)), 1.1, "gold", 6, radius_b=0.7))

    # The collar: two tall points, and low in the middle, where the hat is.
    def collar(i, k):
        a = math.radians(-128 + 256 * k / 32)
        top = 26.5 + 13.0 * math.exp(-((abs(math.degrees(a)) - 48) / 14) ** 2) + 2.5 * math.exp(-((abs(math.degrees(a)) - 128) / 20) ** 2)
        f = i / 3
        r = 16.0 + (top - 16.0) * f
        return (1.05 * r * math.sin(a), 2.5 + r * math.cos(a), -24.0 - 9.0 * f ** 1.5)
    m.add(sheet("collar", collar, 3, 32, "satin", "black", "gold", 0.9))

    # The cape, open below: in folds that deepen towards the hem, and the hem in points.
    lines = [(-25.5, 16.5, 15.5), (-16, 21.0, 17.6), (-2, 26.0, 19.0), (14, 30.5, 19.8), (30, 34.5, 20.2), (42, 38.0, 20.4)]

    def cape(i, k):
        z, rx, ry = lines[i]
        a = math.radians(-112 + 224 * k / 48)
        low = i / (len(lines) - 1)
        fold = math.cos(8 * math.pi * k / 24)                    # eight folds
        r = 1 + 0.06 * low * fold
        return (rx * r * math.sin(a), 2.0 + ry * r * math.cos(a), z + 2.4 * low ** 3 * fold)
    m.add(sheet("cape", cape, 5, 48, "cape", "satin", "gold", 0.8, uv=True))

    # The bridge: a hat, on a neck that comes up through the collar.
    hat = [(16, 8.0, "black"), (27, 7.4, "black"), (28.6, 13.4, "gold"), (29.8, 13.6, "black"), (30.6, 9.4, "gold"), (33.6, 9.3, "satin"),
           (34.2, 9.2, "dome"), (35.4, 9.3, "black"), (46.6, 10.9, "gold"), (48.0, 11.0, "black"), (48.4, 9.6, "black")]
    m.add(upright(lathe("hat", hat, "black", 20), z=-14.0))
    monocle(m, (0, 41.0, -24.9), 3.0, 0.5, 14, 4)

    # Shoulder plates with a turret each, and under the coat a mount on either side of the entrance.
    for s in (-1, 1):
        lean = rot_z(-s * 32)
        at = (s * 21.0, 14.6, -13.0)
        plate = [(-1.6, 7.0, "gold"), (-0.4, 8.2, "gold"), (0.6, 8.2, "satin"), (2.0, 5.2, "gold"), (2.6, 4.0, "gold")]
        m.add(upright(lathe("plate", plate, "gold", 14)).transformed(lean, at))
        b, d = add(at, mat_apply(lean, (0, 4.6, 0))), norm((s * 0.30, 0.28, -1))
        m.add(sphere("turret", 3.2, "black", 12, 6).transformed(Z_TO_Y, b))
        m.add(upright(torus("turret_band", 3.2, 0.35, "gold", 12, 4)).transformed(IDENTITY, b))
        for x in (-1.1, 1.1):  # two barrels: with four rays to fire she needs them
            root, end = add(b, add((x, 0, 0), mul(d, 2.2))), add(b, add((x, 0, 0), mul(d, 11.0)))
            m.add(cylinder_between("barrel", root, end, 0.8, "gold", 8, radius_b=0.5))
            m.add(torus("muzzle", 0.85, 0.28, "gold", 8, 3).transformed(frame_from_z(d), end))
            m.add(sphere("muzzle_lens", 0.75, "glow", 8, 4).transformed(IDENTITY, end))
        out = norm((s * 0.8, -0.6, 0))
        foot = (s * 12.0, -8.0, -12.0)
        m.add(cylinder_between("mount", foot, add(foot, mul(out, 4.0)), 3.6, "black", 12, radius_b=3.0))
        m.add(cylinder_between("mount_ring", add(foot, mul(out, 3.4)), add(foot, mul(out, 4.6)), 3.3, "gold", 12))
        m.add(slot(f"slot_gun{1 if s < 0 else 2}", add(foot, mul(out, 4.6)), out, 2.0))

    # The chain, from a loop on the rim down the right side to a button on the hem.
    a, b = (27.2, 4.0, -38.5), (33.0, 9.0, 24.0)
    m.add(torus("loop", 2.0, 0.6, "gold", 12, 5).transformed(IDENTITY, add(a, (-0.3, 0, 0))))
    hang = [(a[0] + (b[0] - a[0]) * t + 7.0 * math.sin(math.pi * t), a[1] + (b[1] - a[1]) * t - 21.0 * math.sin(math.pi * t) ** 0.9,
             a[2] + 2.0 + (b[2] - a[2] - 2.0) * t) for t in (j / 200 for j in range(201))]
    links, way = [hang[0]], 0.0
    for p, q in zip(hang, hang[1:]):
        way += length(sub(q, p))
        if way >= 4.1:
            links.append(q)
            way = 0.0
    chain(m, links, 2.0)
    m.add(sphere("button", 2.2, "gold", 10, 6).transformed(IDENTITY, b))

    # Coat tails and engines.
    for s in (1, -1):
        m.add(curved_fin("tail", 180 - s * 38, (7.0, 22.0, 42.0), (21.0, 54.0, 63.0), "satin", 2.2, 0.7, steps=4))
        drum = ogive(4, 12, 3.6, 4, "gold") + [(12.6, 3.7, "black"), (36, 3.7, "gold"), (38.5, 3.2, "gold")]
        m.add(lathe("drum", drum, "black", 12).transformed(IDENTITY, (s * 17.5, 2.0, 0)))
        m.add(cylinder_between("spar", (s * 8, 1.5, 24), (s * 15.5, 2.0, 24), 1.3, "gold", 6))
        m.add(bell("engine", 38, 7.5, 2.3, 3.9, 12, "gold", "dark", "glow").transformed(IDENTITY, (s * 17.5, 2.0, 0)))
    m.add(bell("engine", 50, 10.5, 3.8, 6.6, 16, "gold", "dark", "glow").transformed(IDENTITY, (0, 2, 0)))

    # The carriage entrance, a little ahead of the ship's middle: an awning on a gold post, and the collar that a shuttle hangs from.
    porch = [(-31.0, 0.0, "dark"), (-31.0, 3.0, "gold"), (-29.6, 4.0, "gold"), (-28.4, 4.0, "glow"), (-27.2, 3.6, "gold"), (-26.4, 9.0, "gold"),
             (-25.4, 9.2, "satin"), (-22.0, 3.2, "black"), (-10.0, 3.0, "black")]
    m.add(upright(lathe("porch", porch, "black", 18), z=-12.0))
    m.add(slot("slot_dock1", (0, -31.0, -12.0), (0, -1, 0), 3.0))
    return m


def regent_shuttle():
    """The Regent's shuttle, ~40 m: the lines of every shuttle at twice the size, done as a state coach.
    Black lacquer and gold, one round window in front, and a gun mount on a bracket at each
    corner, two to a side, so that nobody can admire it from too near.

    It hangs from a ship by the gold collar on its roof, or sits on a landing stage on its
    belly. Both are clear of its fin and its skids."""
    m = Model("regent_shuttle", dict(REGENT, exhaust=(GLOW_GREEN, None)), CAPITAL)
    plain = shuttle("plain", dict(REGENT, exhaust=(GLOW_GREEN, None)), "black", "gold", "gold", "dark", "glass")
    for part in plain.parts:
        # Without the big window, the bow's airlock, the gun on its back and the usual fin.
        if part.name in ("window", "collar", "slot_tail", "tail"):
            continue
        for f in part.faces:  # black where other shuttles have their colour, gold where they have chrome
            f.mat = {"gold": "black", "chrome": "gold"}.get(f.mat, f.mat)
        m.add(part, scale_m(2, 2, 2))
    monocle(m, (0, 0.6, -17.9), 4.1, 0.75, 24, 5)
    for s in (-1, 1):  # two small round windows on each side of the coachman
        m.add(torus("side_rim", 1.15, 0.25, "gold", 10, 3).transformed(frame_from_z((s, 0.35, -0.45)), (s * 5.15, 1.7, -12.4)))
        m.add(ellipsoid("side_window", (s * 5.0, 1.65, -12.3), (1.0, 1.0, 1.0), "dome", 8, 4))
        m.add(curved_fin("vane", s * 26, (4.0, 8.0, 15.5), (11.2, 16.5, 20.0), "satin", 0.9, 0.3, steps=3))
        m.add(torus("hoop", 2.62, 0.3, "gold", 14, 3).transformed(IDENTITY, (s * 8.2, -0.4, 3.0)))
        # The gun brackets: one on the hull in front of the engine, one on the engine's flank.
        for k, (x0, x1, y, z) in enumerate(((5.6, 9.0, 0.2, -6.2), (10.2, 11.8, -0.4, 8.0))):
            m.add(cylinder_between("bracket", (s * x0, y, z), (s * (x1 - 0.5), y, z), 1.9, "black", 8, radius_b=2.7))
            m.add(cylinder_between("bracket_rim", (s * (x1 - 0.5), y, z), (s * x1, y, z), 2.9, "gold", 12))
            m.add(slot(f"slot_gun{2 * k + (1 if s < 0 else 2)}", (s * x1, y, z), (s, 0, 0), 2.0))
    # The roof: a gold rail, and the collar it is hung up by.
    roof = [(4.2, 3.6, "gold"), (5.4, 3.4, "black"), (8.6, 2.2, "gold"), (9.4, 3.2, "gold"), (10.6, 3.2, "gold"), (10.6, 2.3, "glow"), (10.2, 0.0, "glow")]
    m.add(upright(lathe("roof_collar", roof, "black", 12)))
    m.add(slot("slot_dock1", (0, 10.6, 0), (0, 1, 0), 2.0))
    m.add(slot("slot_dock2", (0, -5.2, 0), (0, -1, 0), 2.0))
    return m


STAGE_AT = 262.0  # how far out the middle of the Citadel's landing stage lies


def dominion_citadel():
    """The Dominion's capital, ~550 m high: a palace on a saucer. Three tiers on a great black and violet
    disc, inside a crown of eight violet blades that stand round it like a high collar, and on the
    top of it all a monocle as wide as a hangar. Below hangs the chandelier. A landing stage
    with a carpet runs out to one side, past everything, for one shuttle only."""
    m = Model("dominion_citadel", CITADEL, CAPITAL + 2000)
    m.add(upright(lathe("disc", [(p[0], p[1], "gold" if p[2] == "chrome" else p[2]) for p in saucer_profile(160, 34, 26, 104)], "hull", 36,
                        uv=(0, 1, 0, 1), uv_mode="around", u_repeat=2)))
    rim_lights(m, 161.0, 0.0, 16, 3.2, 5)
    # The tiers, each with a cornice, like a cake for somebody who does not mean to share it.
    for y0, y1, r0, r1, panes in ((24, 62, 98, 92, 4), (67, 104, 74, 69, 3), (109, 142, 51, 47, 2)):
        m.add(upright(lathe("tier", [(y0, r0), (y1, r1)], "wall", 32, uv=(0, 1, 0, 1), uv_mode="around", u_repeat=panes * 2)))
        cornice = [(y1 - 1, r1 - 3, "gold"), (y1, r1 + 4, "gold"), (y1 + 2.4, r1 + 5, "satin"), (y1 + 9, r1 - 16, "black")]
        m.add(upright(lathe("cornice", cornice, "gold", 28)))
    # The neck that carries the lens, in a cup of gold.
    neck = [(146, 32, "satin"), (152, 22, "gold"), (154, 22, "black"), (170, 11, "black"), (184, 9, "gold"), (187, 15, "gold"), (192, 17, "gold"), (194, 12, "dark")]
    m.add(upright(lathe("neck", neck, "black", 16)))
    eye = (0, 239, 0)
    monocle(m, eye, 44, 5.5, 40, 6, 0.2)
    for s in (-1, 1):  # two horns of a dark crescent that hold it from behind, as on the Dominion's seal
        arc = [(math.sin(t), -math.cos(t)) for t in (math.radians(j * 21.0) for j in range(7))]
        outer = [(s * 66 * x * (1 - 0.06 * j / 6), 239 + 62 * y) for j, (x, y) in enumerate(arc)]
        inner = [(s * 53 * x, 239 + 52 * y) for x, y in arc[:-1]]
        m.add(prism("horn", outer + inner[::-1], 9.0, "black", (0, 0, 0), (1, 0, 0), (0, 1, 0), side_mat="gold"))
    m.add(cylinder_between("finial", (0, 288, 0), (0, 318, 0), 3.2, "gold", 8, radius_b=0.0))

    # The crown of blades: the high collar again, in eight pieces, each with a gold edge.
    for b in range(8):
        mid = 45 * b + 22.5

        def blade(i, k, mid=mid):
            f, w = i / 5, k / 4 - 0.5
            a = math.radians(mid + w * 2 * 17.5 * (1 - 0.86 * f ** 2.2))
            r = 112 + 46 * f ** 1.5 - 9 * (1 - (2 * w) ** 2) * (1 - f) * 0.4
            return (r * math.sin(a), 18 + 116 * f - 10 * abs(w) * f, -r * math.cos(a))
        m.add(sheet("blade", blade, 5, 4, "satin", "black", "gold", 3.0))
        tip = mul(horizontal(mid), 157.5)
        m.add(sphere("tip", 4.2, "glow", 6, 4).transformed(IDENTITY, add(tip, (0, 135, 0))))

    # Eight gun towers on the rim, between the blades, by turns above and below; the shield
    # generators stand on the terrace of the first tier, behind the blades.
    for k in range(8):
        d = mul(horizontal(45 * k), 138)
        up = 1 if k % 2 == 0 else -1
        foot, top = (4, 26) if up > 0 else (-6, -36)
        m.add(cylinder_between("gun_tower", (d[0], foot, d[2]), (d[0], top, d[2]), 9.5, "black", 10, radius_b=7.5))
        m.add(cylinder_between("gun_ring", (d[0], top - up * 3, d[2]), (d[0], top + up * 1.5, d[2]), 9.0, "gold", 10))
        m.add(slot(f"slot_pod{k + 1}", (d[0], top + up * 1.5, d[2]), (0, up, 0), 4.0))
    for k, a in enumerate((90, 210, 330)):
        d = mul(horizontal(a), 86)
        m.add(slot(f"slot_shield{k + 1}", (d[0], 67.6, d[2]), (0, 1, 0), 4.0))

    # The chandelier: a gold stem, three hoops that grow smaller, and lenses for drops.
    stem = [(-236, 0.0, "gold"), (-206, 5.0, "glow"), (-196, 9.0, "glow"), (-186, 5.0, "gold"), (-178, 7.5, "gold"), (-170, 4.5, "black"), (-120, 6.0, "gold"),
            (-114, 11.0, "gold"), (-108, 6.5, "black"), (-70, 12, "gold"), (-62, 24, "satin"), (-40, 50, "satin"), (-26, 74, "satin")]
    m.add(upright(lathe("stem", stem, "gold", 16)))
    for y, r, n in ((-78, 84, 12), (-122, 58, 8), (-160, 33, 6)):
        m.add(upright(torus("hoop", r, 3.0, "gold", 28, 4), y=y))
        for j in range(n):
            d = horizontal(360 * (j + 0.5) / n)
            p = add(mul(d, r), (0, y, 0))
            m.add(upright(lathe("drop", [(-17, 0.0, "glow"), (-10, 3.6, "glow"), (0, 0.9, "gold")], "glow", 5), y=y, x=p[0], z=p[2]))
        for j in range(4):
            d = horizontal(90 * j + 45)
            m.add(cylinder_between("arm", add(mul(d, r), (0, y, 0)), (d[0] * 5, y + 26, d[2] * 5), 1.5, "gold", 4))

    # The landing stage, at the nose: a long arm with a carpet, and a pad beyond the reach of the
    # disc, the blades and the towers.
    m.add(prism("causeway", [(-11, 140), (-8, STAGE_AT - 14), (8, STAGE_AT - 14), (11, 140)], 6.0, "black", (0, 0, 0), (1, 0, 0), (0, 0, -1), side_mat="gold"))
    m.add(box("carpet", -5, 5, 2.0, 3.6, -(STAGE_AT - 12), -150, "satin"))
    for s in (-1, 1):
        for j in range(4):
            z = -(172 + 22 * j)
            m.add(cylinder_between("lamp_post", (s * 7.4, 2.5, z), (s * 7.4, 8.5, z), 0.5, "gold", 4))
            m.add(sphere("lamp", 1.5, "glow", 5, 4).transformed(IDENTITY, (s * 7.4, 9.0, z)))
    m.add(cylinder_between("brace", (0, -16, -118), (0, -3, -(STAGE_AT - 16)), 5.0, "gold", 8, radius_b=2.5))
    pad = [(-9, 6, "black"), (-3, 21, "gold"), (1.5, 24, "gold"), (2.6, 22.5, "satin"), (2.6, 17, "gold"), (3.0, 16.4, "dark"), (3.0, 7, "gold"), (3.3, 6, "glow")]
    m.add(upright(lathe("stage", pad, "dark", 20), z=-STAGE_AT))
    m.add(slot("slot_dock1", (0, 3.5, -STAGE_AT), (0, 1, 0), 3.0))
    return m


def orient(part):
    """Turns every face of a closed solid of triangles the right way: outward. Two triangles that
    share an edge must run along it in opposite directions, so one face settles its neighbours',
    and the sign of the volume settles the first one's."""
    near = lambda p: tuple(round(v, 4) for v in p)
    faces, todo, done = list(part.faces), [0], {0}
    while todo:
        i = todo.pop()
        mine = [near(p) for p in faces[i].pts]
        edges = {(mine[k], mine[(k + 1) % 3]) for k in range(3)}
        for j, f in enumerate(faces):
            if j in done:
                continue
            pts = [near(p) for p in f.pts]
            theirs = {(pts[k], pts[(k + 1) % 3]) for k in range(3)}
            if edges & theirs:
                faces[j] = f.reversed()
            elif not any((b, a) in theirs for a, b in edges):
                continue
            done.add(j)
            todo.append(j)
    out = Part(part.name, faces)
    return out if signed_volume(out) > 0 else Part(part.name, [f.reversed() for f in faces])


SHIPS = [
    (comet, 4), (meteor, 4), (thunderbolt, 4), (victory, 5),
    (scout_saucer, 4), (raider_saucer, 4), (dreadnought, 5), (robot_sentinel, 3), (grappler, 4), (cargo_orb, 4),
    (senate_patrol, 4), (cartel_freighter, 5), (prospector_hauler, 4), (hotrod, 3),
    (guard_station, 5), (dominion_outpost, 5), (cosmium_asteroid, 5),
    # Station modules (appended last so the debris seeds of the models above stay put).
    (guard_turret, 3), (guard_shield_generator, 3), (dominion_turret_pod, 3), (dominion_shield_pod, 3),
    (sky_eye_probe, 3), (jammer_buoy, 3),
    (mining_facility, 3), (research_station, 3), (manufacturing_center, 3), (supply_ship, 3), (supply_pod, 2),
] + [
    # Construction stages (functools.partial-like closures; the default arguments bind
    # the loop values at definition time).
    (lambda b=b, s=s: build_stage(b, s), 2)
    for b in (mining_facility, research_station, manufacturing_center, guard_station) for s in (1, 2, 3)
] + [
    # Added after the construction stages, so every earlier model keeps its debris seed.
    (survey_ship, 3),
    # Capital ships and what the colony missions need (appended, for the same reason).
    (carrier, 5), (destroyer, 5), (frigate, 4), (guard_radar, 3), (guard_depot, 3), (colony_ship, 5), (habitat_module, 3),
    (rescue_transport, 3), (dominion_prison, 4), (dominion_prison_ship, 5),
    # The visitors.
    (visitor_triangle, 4), (visitor_wedge, 5), (visitor_sphere, 4), (visitor_drone, 2), (visitor_probe, 3),
    # The courier's boat.
    (dominion_launch, 4),
    # Shuttles, and what the Dominion's own errands are flown with.
    (guard_shuttle, 4), (raider_shuttle, 4), (dominion_harvester, 5), (dominion_science, 4), (dominion_resonator, 6),
    # The mining station of chapter 10.
    (dominion_minehead, 5),
    # The runaway's shuttle and the ship it runs from.
    (dominion_shuttle, 4), (dominion_frigate, 6),
    # The carrier of chapter 2, and the Interstellar Science Consortium.
    (dominion_carrier, 7), (science_station, 5), (science_ship, 4),
    # The Senate's envoys.
    (senate_courier, 5), (senate_shuttle, 4),
    # The mines round the humming ring.
    (laser_mine, 3),
    # In the hills: the batteries, and what they guard.
    (flak_battery, 3), (crashed_saucer, 4), (power_house, 3),
    # What pirates and saucers turn up in later (appended, like all of these, for the seeds' sake).
    (tuned_rod, 3), (magpie, 4), (bad_debt, 4), (monocle_saucer, 4), (marshal_saucer, 5), (screened_sentinel, 3),
    # The pirates' old and big ones, as their own catalogue shows them.
    (patched_rod, 3), (landlady, 4),
    # Gateway Station: the hoop, what hangs under it, and the rings in its mouth.
    (gateway_station, 6), (gateway_base, 5),
] + [(lambda r=r: gateway_coil(*r), 4) for r in GATE_RINGS] + [
    # The Senate's other two rockets.
    (senate_scout, 3), (senate_heavy, 4),
    # The Guard's tug for disabled enemies.
    (guard_grappler, 3),
    # What the crew of a lost capital ship leaves in, in each side's colours.
    (guard_escape_pod, 2), (dominion_escape_pod, 2), (raider_escape_pod, 2),
    # The Senate's carrier and the pirates' frigate, and the turrets in their colours.
    (senate_carrier, 6), (pirate_frigate, 6), (senate_turret, 3), (raider_turret, 3),
    # The Summit: the conference station, its guests, and somebody who only came to watch.
    (summit_station, 7), (senate_frigate, 6), (corporate_shuttle, 4), (visitor_great_wedge, 6),
    # The Dominion's capital, and what the Regent leaves it in.
    (regent_ship, 6), (regent_shuttle, 4), (dominion_citadel, 8),
]


def reach_of(model):
    """How far a model's outermost point is from its origin: the size of its hit sphere."""
    return max(math.sqrt(x * x + y * y + z * z) for part in model.parts for f in part.faces for x, y, z in f.pts)


def check_reach(model, reach):
    """Stops the build if a fighter's outermost point moved: that would change how easily it is hit."""
    far = reach_of(model)
    if abs(far - reach) > 0.005:
        raise ValueError(f"{model.name}: reaches {far:.3f} m, not {reach} m; this changes its hit sphere")


def build_all(write=True):
    """Builds, validates and writes every model and its debris. Returns a list of
    summary rows (name, triangles, size, materials, debris count)."""
    report = []
    folder = os.path.join(PACK, "models")
    for i, (builder, pieces) in enumerate(SHIPS):
        model = builder()
        validate_model(model)
        if model.name in FIGHTER_REACH:
            check_reach(model, FIGHTER_REACH[model.name])
        debris = make_debris(model, pieces, seed=1000 + i)
        for d in debris:
            validate_model(d)
        if write:
            write_model(model, folder)
            for d in debris:
                write_model(d, folder)
        report.append((model, len(debris)))
    for model in chunks():
        validate_model(model)
        if write:
            write_model(model, folder)
        report.append((model, 0))
    cockpit, rects = guard_cockpit()
    validate_model(cockpit)
    if write:
        write_model(cockpit, folder)
        write_instruments(rects)
    report.append((cockpit, 0))
    console, over = guard_console()
    validate_model(console)
    if write:
        write_model(console, folder)
    report.append((console, 0))
    for k, r in over.items():
        rects[f"(console) {k}"] = r
    return report, rects


if __name__ == "__main__":
    rows, rects = build_all()
    for model, n in rows:
        lo, hi = model.bounds()
        print(f"{model.name:20s} {model.triangles():5d} tris  {hi[0]-lo[0]:6.1f} x {hi[1]-lo[1]:6.1f} x {hi[2]-lo[2]:6.1f} m"
              f"  debris {n}")
