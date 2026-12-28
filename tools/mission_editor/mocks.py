"""Draws the mock screens of the mission editor's design page (specification/design/mission-editor.md).

Each screen is a 1280 x 720 page of HTML, photographed by a headless Chrome. Usage:
    python3 tools/mission_editor/mocks.py [name ...]
The colours are those of the default campaign's skin; all symbols are drawn here."""
import math, html, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "../../docs/specification/design/mission-editor")
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
GOLD, RED, DIM, TEXT, GREEN, PURPLE, BLUE = "#dbb357", "#e0523f", "#9e947a", "#f5e8c7", "#6fd08c", "#b07cf0", "#6db3ff"
CSS = f"""*{{box-sizing:border-box}}body{{margin:0;width:1280px;height:720px;background:#07080f;color:{TEXT};
font:13px Menlo,Consolas,monospace;position:relative;overflow:hidden}}div,svg{{position:absolute;white-space:nowrap}}
.p{{background:#12152b;border:2px solid {GOLD};box-shadow:inset 0 0 0 3px #12152b,inset 0 0 0 4px #6f5c33}}
.f{{background:#0a0c1a;border:1px solid #6f5c33;padding:0 8px;overflow:hidden;text-overflow:ellipsis}}
.b{{background:#12152b;border:1px solid {GOLD};text-align:center}}.on{{background:#52381a}}.h{{color:{GOLD};font-weight:bold}}
.d{{color:{DIM}}}.r{{color:{RED}}}.g{{color:{GREEN}}}"""
TABS = ["Map", "Groups", "Orders", "Waves", "Triggers", "Goals", "Campaign", "Story", "Special", "Check"]
esc = lambda s: html.escape(str(s))

def at(x, y, w, h, cls="", s="", style=""):
    return f'<div class="{cls}" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;line-height:{h}px;{style}">{s}</div>'
def t(x, y, s, cls="", size=13, w=900): return at(x, y, w, size + 6, cls, esc(s), f"font-size:{size}px;white-space:pre")
def panel(x, y, w, h, title=""): return at(x, y, w, h, "p") + (t(x + 16, y + 11, title, "h", 14, w - 30) if title else "")
def btn(x, y, w, s, on=False, h=28): return at(x, y, w, h, "b on" if on else "b", esc(s))
def field(x, y, label, value, w=170, lw=110, pick=False):
    v = esc(value) + (f'<span style="position:absolute;right:7px;color:{GOLD}">v</span>' if pick else "")
    return t(x, y + 3, label, "d", 12, lw) + at(x + lw, y, w, 24, "f", v, "font-size:12px")
def tick(x, y, s, on=True, w=300): return at(x, y, 15, 15, "f", "x" if on else "", "padding:0 3px;font-size:12px") + t(x + 23, y - 2, s, "", 12, w)
def table(x, y, cols, rows, sel=-1, rh=25, size=12):
    """cols: (title, width)."""
    o, cx, wide = "", x, sum(c[1] for c in cols)
    for name, w in cols: o += t(cx + 6, y, name, "d", 11, w); cx += w
    for i, r in enumerate(rows):
        yy = y + 20 + i * rh
        if i == sel: o += at(x, yy, wide, rh, "on")
        cx = x
        for (_, w), c in zip(cols, r):
            cls = ""
            if isinstance(c, tuple): c, cls = c
            o += at(cx + 6, yy, w - 8, rh, cls, esc(c), f"font-size:{size}px;overflow:hidden;text-overflow:ellipsis"); cx += w
    return o
def frame(tab, body, note="", name="The Lamplighter"):
    o = t(20, 11, "MISSION", "h", 15) + t(98, 11, name, "", 15) + t(290, 13, "quiet-frontier / missions / lamplighter.yaml", "d", 11)
    o += btn(1010, 8, 78, "Undo") + btn(1092, 8, 78, "Redo") + btn(1174, 8, 86, "Save", True)
    for i, n in enumerate(TABS): o += btn(20 + i * 124, 46, 120, n, n == tab)
    o += body
    o += btn(20, 682, 120, "Back") + btn(1010, 682, 120, "Show YAML") + btn(1140, 682, 120, "Test flight", True)
    return o + t(160, 687, note, "d", 12)

# ---- the map views -------------------------------------------------------------------------
def sym(kind, x, y, c, rot=0, size=9):
    s = size; g = f'<g transform="translate({x} {y}) rotate({rot})" fill="{c}" stroke="{c}">'
    if kind == "ship": g += f'<path d="M0 {-s} L{s*.7} {s} L0 {s*.4} L{-s*.7} {s}Z"/>'
    if kind == "fighter": g += f'<path d="M0 {-s*.7} L{s*.5} {s*.6} L{-s*.5} {s*.6}Z"/>'
    if kind == "station": g += f'<rect x="{-s}" y="{-s}" width="{2*s}" height="{2*s}" fill="none" stroke-width="2"/><circle r="{s*.4}"/>'
    if kind == "jump": g += f'<path d="M0 0 C6 -6 12 2 6 9 C-2 17 -16 8 -13 -5 C-10 -18 10 -20 17 -6" fill="none" stroke-width="2"/>'
    if kind == "rock": g += f'<path d="M-5 -2 L0 -5 L5 -1 L3 5 L-4 4Z" fill="none"/>'
    if kind == "mine": g += '<circle r="3"/><path d="M-6 0H6M0 -6V6"/>'
    if kind == "box": g += '<rect x="-4" y="-4" width="8" height="8" fill="none"/>'
    return g + "</g>"
def view(x, y, w, h, title, items, axis, extra=""):
    o = f'<svg style="left:{x}px;top:{y}px" width="{w}" height="{h}" font-family="Menlo" font-size="11">'
    o += f'<rect width="{w}" height="{h}" fill="#090b16" stroke="{GOLD}"/>'
    for i in range(1, w // 50 + 1): o += f'<path d="M{i*50} 0V{h}" stroke="#1a1f3a"/>'
    for i in range(1, h // 50 + 1): o += f'<path d="M0 {i*50}H{w}" stroke="#1a1f3a"/>'
    o += extra
    for kind, px, py, c, label, rot in items:
        o += sym(kind, px, py, c, rot) + f'<text x="{px+14}" y="{py+4}" fill="{c}">{esc(label)}</text>'
    o += f'<text x="10" y="18" fill="{GOLD}">{esc(title)}</text>'
    o += f'<text x="{w-10}" y="18" fill="{DIM}" text-anchor="end">{esc(axis)}</text>'
    o += f'<path d="M10 {h-12}h50" stroke="{TEXT}" stroke-width="2"/><text x="66" y="{h-8}" fill="{TEXT}">1 km</text>'
    return o + "</svg>"
TOP = [("jump", 90, 380, PURPLE, "jump 1", 0), ("fighter", 128, 350, GREEN, "start", 50), ("fighter", 112, 366, GREEN, "wing", 50),
       ("station", 300, 190, BLUE, "station", 0), ("ship", 190, 300, BLUE, "lamplighter", 48), ("jump", 380, 70, PURPLE, "jump 2", 0),
       ("ship", 366, 290, RED, "carrier", -60), ("fighter", 318, 330, RED, "raiders x3", -50), ("fighter", 346, 250, "#ff9d5c", "grapplers", -70)]
SIDE = [("jump", 60, 220, PURPLE, "jump 1", 0), ("fighter", 98, 225, GREEN, "start", 90), ("station", 270, 200, BLUE, "station", 0),
        ("ship", 160, 250, BLUE, "lamplighter", 80), ("jump", 350, 130, PURPLE, "jump 2", 0), ("ship", 365, 320, RED, "carrier", -80),
        ("fighter", 305, 290, RED, "raiders x3", -80), ("fighter", 330, 345, "#ff9d5c", "grapplers", -80)]
PATH = f'<path d="M196 292 L292 198 L376 78" stroke="{BLUE}" stroke-dasharray="5 4" fill="none"/>'
RING = f'<circle cx="190" cy="300" r="22" fill="none" stroke="{GOLD}" stroke-width="2"/><path d="M190 300 L230 256" stroke="{GOLD}"/><circle cx="230" cy="256" r="4" fill="{GOLD}"/>'
ROCKS = "".join(sym("rock", 60 + (i * 47) % 150, 90 + (i * 31) % 110, DIM) for i in range(13)) + f'<circle cx="135" cy="145" r="92" fill="none" stroke="{DIM}" stroke-dasharray="4 4"/><text x="72" y="248" fill="{DIM}">asteroids x40</text>'
def views(extra_top="", extra_side="", top=TOP, side=SIDE, h=580):
    return view(78, 88, 440, h, "FROM ABOVE", top, "left - right / ahead - back", PATH + extra_top) + \
           view(524, 88, 440, h, "FROM THE SIDE", side, "ahead - back / up - down", extra_side)
def small(x, title, items, axis, extra=""):
    """A flat view at 72 % for the page with three views."""
    k = .72; shift = lambda i: (i[0], round(i[1] * k + 40), round(i[2] * k - 16), *i[3:])
    return view(x, 88, 440, 284, title, [shift(i) for i in items], axis, f'<g transform="translate(40 -16) scale({k})">{extra}</g>').replace(
        'h50" stroke', 'h36" stroke').replace('<text x="66" y="276"', '<text x="52" y="276"')
UP = {"start": 0, "wing": 4, "jump 1": 5, "station": 25, "lamplighter": -25, "jump 2": 95, "carrier": -95, "raiders x3": -65, "grapplers": -120}
def space(x, y, w, h, yaw=28, pitch=26, dist=620, zoom=1.0, extra=()):
    """The view in depth: the same places as the flat views, seen from a camera that circles them."""
    cy, sy, cp, sp = (f(math.radians(a)) for a in (yaw, pitch) for f in (math.cos, math.sin)); f = h * 1.15 * zoom
    def p(px, py, up):
        a, b, c = px - 235, 215 - py, up
        a, b = a * cy - b * sy, a * sy + b * cy
        d = dist + b * cp - c * sp
        return w / 2 + a * f / d, h / 2 - (b * sp + c * cp) * f / d, d
    def line(a, b, c, extra=""): (x1, y1, _), (x2, y2, _) = p(*a), p(*b); return f'<path d="M{x1:.0f} {y1:.0f}L{x2:.0f} {y2:.0f}" stroke="{c}" fill="none" {extra}/>'
    o = f'<svg style="left:{x}px;top:{y}px" width="{w}" height="{h}" font-family="Menlo" font-size="11"><rect width="{w}" height="{h}" fill="#060812" stroke="{GOLD}"/>'
    o += "".join(f'<circle cx="{(i*197)%w}" cy="{(i*89)%h}" r="{.5+(i%3)*.3}" fill="#8890b0"/>' for i in range(90))
    o += "".join(line((g, -35, 0), (g, 465, 0), "#222a4e") for g in range(-15, 486, 50)) + "".join(line((-15, g, 0), (485, g, 0), "#222a4e") for g in range(-35, 466, 50))
    top = {i[4]: i for i in TOP}
    way = [(190, 300, UP["lamplighter"]), (300, 190, UP["station"]), (380, 70, UP["jump 2"])]
    o += "".join(line(a, b, BLUE, 'stroke-dasharray="5 4"') for a, b in zip(way, way[1:]))
    for kind, px, py, c, label, rot in sorted([*TOP, *extra], key=lambda i: -p(i[1], i[2], UP.get(i[4], 0))[2]):
        up = UP.get(label, 0); (X, Y, d), (fx, fy, _) = p(px, py, up), p(px, py, 0); k = dist / d * zoom
        o += f'<path d="M{X:.0f} {Y:.0f}L{fx:.0f} {fy:.0f}" stroke="{c}" opacity=".55"/><ellipse cx="{fx:.0f}" cy="{fy:.0f}" rx="5" ry="2.4" fill="{c}" opacity=".6"/>'
        a = math.radians(rot); tx, ty, _ = p(px + 9 * math.sin(a), py - 9 * math.cos(a), up)
        o += sym(kind, round(X), round(Y), c, math.degrees(math.atan2(tx - X, Y - ty)) if rot else 0, 10 * k)
        if kind == "jump": o += f'<circle cx="{X:.0f}" cy="{Y:.0f}" r="{24*k:.0f}" fill="{PURPLE}" fill-opacity=".12" stroke="{PURPLE}" stroke-opacity=".5"/>'
        if label == "lamplighter": o += f'<ellipse cx="{X:.0f}" cy="{Y:.0f}" rx="{26*k:.0f}" ry="{12*k:.0f}" fill="none" stroke="{GOLD}" stroke-width="2"/><path d="M{X:.0f} {Y-14*k:.0f}v{-26*k:.0f}m-4 7l4 -7l4 7" stroke="{GOLD}" stroke-width="2" fill="none"/>'
        dy, end = {"start": -10, "wing": 18, "raiders x3": 18, "carrier": -8, "grapplers": -16, "lamplighter": 20}.get(label, 4), label in ("grapplers", "wing")
        o += f'<text x="{X+(-12 if end else (30 if kind=="jump" or label=="lamplighter" else 15)*max(k,.8)):.0f}" y="{Y+dy:.0f}" fill="{c}"{" text-anchor=" + chr(34) + "end" + chr(34) if end else ""}>{esc(label)}</text>'
    o += f'<text x="10" y="18" fill="{GOLD}">IN DEPTH</text><text x="{w-10}" y="18" fill="{DIM}" text-anchor="end">turned {yaw} deg, from {pitch} deg above</text>'
    # which way the axes point, as the camera stands
    for v, n in (((40, 0, 0), "right"), ((0, -40, 0), "ahead"), ((0, 0, 40), "up")):
        a, b, c = v[0], -v[1], v[2]; a, b = a * cy - b * sy, a * sy + b * cy
        ex, ey = 60 + a * .8, h - 44 - (b * sp + c * cp) * .8
        o += f'<path d="M60 {h-44}L{ex:.0f} {ey:.0f}" stroke="{TEXT}"/><text x="{ex+3:.0f}" y="{ey:.0f}" fill="{DIM}">{n}</text>'
    return o + "</svg>"
def tools(sel):
    names = ["Pick", "Start", "Group", "Jump", "Rock", "Mine", "Hole", "Storm", "Box", "Path"]
    return "".join(btn(20, 88 + i * 42, 52, n, n == sel, 36) for i, n in enumerate(names))
S = {}
S["03-missions"] = lambda: (t(20, 11, "QUIET FRONTIER", "h", 15) + t(180, 11, "changes Perils of the Void", "d", 13)
    + "".join(btn(20 + i * 154, 46, 150, n, i == 0) for i, n in enumerate(["Missions", "Taken things", "Settings"]))
    + panel(20, 88, 780, 580, "Missions") + table(36, 124, [("Mission", 250), ("From", 190), ("Offered by", 190), ("State", 110)], [
        ("The Lamplighter", "this mod", "radar contact", ("ready", "g")), ("Two for the ferry", "this mod", "nothing yet", ("not offered", "r")),
        ("Asteroid hunt", "changed here", "launcher only", ("ready", "g")), ("They came for the people", ("Perils of the Void", "d"), ("chapter 2", "d"), ("", "d")),
        ("Convoy ambush", ("Perils of the Void", "d"), ("convoys", "d"), ("", "d")), ("Courier hunt", ("Perils of the Void", "d"), ("radar contact", "d"), ("", "d")),
        ("Diplomatic envoy", ("Perils of the Void", "d"), ("side mission", "d"), ("", "d")), ("Nobody answers", ("Perils of the Void", "d"), ("turned station", "d"), ("", "d")),
        ("The question ship", ("Perils of the Void", "d"), ("science convoy", "d"), ("", "d"))], 0, 30)
    + panel(816, 88, 444, 580, "The Lamplighter") + view(836, 130, 404, 250, "", [(k, int(a*.85), int(b*.6), c, "", r) for k, a, b, c, _, r in TOP], "")
    + "".join(t(836, 396 + i * 22, s, c, 12) for i, (s, c) in enumerate([("A survey ship brings a lamp to a dark station.", ""), ("8 groups, 3 waves, 6 triggers, 2 side objectives", "d"),
        ("Offered from month 2, about once in 26 days", "d"), ("Seen 3 jumps away", "d")]))
    + btn(836, 500, 196, "Open", True) + btn(1044, 500, 196, "Test flight") + btn(836, 536, 196, "Copy as new") + btn(1044, 536, 196, "Remove")
    + btn(20, 682, 120, "Back") + btn(820, 682, 210, "New from this one") + btn(1040, 682, 220, "New, empty", True)
    + t(160, 687, "Missions of the base open too: saving puts the changed one into this mod.", "d", 12))
INSP = lambda: (panel(970, 88, 290, 580, "lamplighter") + field(986, 122, "Class", "science_ship", 162, 96, True) + field(986, 150, "Faction", "consortium", 162, 96, True)
    + field(986, 178, "Side", "protect", 162, 96, True) + field(986, 206, "How many", "1", 162, 96) + t(986, 242, "PLACE", "h", 12)
    + field(986, 262, "From", "player's start", 162, 96, True) + field(986, 290, "Distance", "1.4 km", 162, 96) + field(986, 318, "Bearing", "38 deg, -4 deg", 162, 96)
    + field(986, 346, "Heading", "to jump 2", 162, 96) + field(986, 374, "Speed", "60 m/s", 162, 96) + field(986, 402, "Spread", "120 m", 162, 96)
    + field(986, 430, "Comes by", "here at start", 162, 96, True) + t(986, 466, "ORDER", "h", 12) + field(986, 486, "At first", "travel to jump 2", 162, 96, True)
    + t(986, 520, "1 change, 2 triggers", "d", 12) + btn(986, 548, 126, "All settings") + btn(1118, 548, 126, "Orders") + btn(986, 584, 126, "Copy") + btn(1118, 584, 126, "Remove"))
S["04-map"] = lambda: frame("Map", tools("Pick") + small(78, "FROM ABOVE", TOP, "left - right / ahead - back", PATH + RING) + small(524, "FROM THE SIDE", SIDE, "ahead - back / up - down")
    + space(78, 378, 886, 290, 28, 30, 620, 1.35) + INSP(), "Drag: move.  Wheel or pinch: zoom.  Shift: 100 m steps.  V: three views, two, or one alone.")
S["04b-depth"] = lambda: frame("Map", tools("Pick") + space(78, 88, 886, 580, 24, 30, 600, 1.0) + btn(730, 632, 70, "Above") + btn(806, 632, 70, "Side") + btn(882, 632, 70, "All") + INSP(),
    "Drag empty space: turn.  Right drag or two fingers: pan.  Wheel or pinch: zoom.  F: the picked one.")
S["05-place"] = lambda: frame("Map", tools("Rock") + views(ROCKS + "".join(sym("mine", 260 + i * 22, 420 + (i % 3) * 18, RED) for i in range(6)) + f'<text x="262" y="486" fill="{RED}">mines x12, dominion</text>'
      + "".join(sym("box", 420, 420 + i * 16, GOLD) for i in range(3)) + f'<text x="356" y="404" fill="{GOLD}">cargo pods</text>',
      "".join(sym("rock", 40 + (i * 53) % 170, 420 + (i * 29) % 90, DIM) for i in range(12)))
    + panel(970, 88, 290, 580, "Asteroid field") + field(986, 122, "Kind", "cosmium_asteroid", 162, 96, True) + field(986, 150, "How many", "40", 162, 96) + field(986, 178, "Radius", "1.8 km", 162, 96)
    + field(986, 206, "Centre", "-900, 200, -2600", 162, 96) + field(986, 234, "Spin", "4 deg/s", 162, 96) + field(986, 262, "Faction", "none", 162, 96, True)
    + t(986, 304, "PLACE", "h", 12) + "".join(btn(986 + (i % 2) * 132, 326 + (i // 2) * 34, 126, n) for i, n in enumerate(["Asteroids", "One asteroid", "Minefield", "One mine", "Black hole", "Ion storm", "Cargo pod", "Station", "Colony hub", "Wreck", "Probe, buoy", "Other object"]))
    + t(986, 544, "THE PLACE", "h", 12) + field(986, 564, "Around", "moon orbit", 162, 96, True) + field(986, 592, "Star field", "148", 162, 96) + field(986, 620, "Sun", "-0.4, 0.45, -0.8", 162, 96),
    "Objects belong to a group or stand for themselves. The list of kinds comes from the pack.")
S["06-groups"] = lambda: frame("Groups", panel(20, 88, 250, 580, "Groups") + table(32, 118, [("Name", 150), ("Ships", 70)], [(a, b) for a, b in [("(player)", "1"), ("wing", "2"), ("lamplighter", "1"), ("station", "1"), ("carrier", "1"), ("raiders", "3-4"), ("grapplers", "1"), ("boat", "1")]], 5, 28)
      + btn(36, 624, 104, "New", True) + btn(148, 624, 104, "Copy")
    + panel(280, 88, 480, 580, "raiders") + "".join(field(296, 122 + i * 29, a, b, 330, 118, p) for i, (a, b, p) in enumerate([
        ("Class", "saucer, scout_saucer  (each one drawn)", True), ("Faction", "dominion", True), ("Flown as", "enemy", True), ("How many", "3 to 4    Cadet 2, Ranger 3, Captain 4, Ace 4", False),
        ("Behaviour", "that of the class", True), ("Characters", "bold x3, cautious x1", True), ("Formation", "wedge", True), ("Aim", "that of the behaviour", False), ("Hull", "100 %", False),
        ("Broken parts", "none", True), ("Modules", "those of the class", True), ("Model state", "whole", True)]))
      + "".join(tick(296 + (i % 2) * 230, 486 + (i // 2) * 24, s, on) for i, (s, on) in enumerate([("Must survive", 0), ("Ring on the radar", 0), ("Fly in formation until near", 1), ("Kept out of the briefing", 0), ("Never recovers", 0), ("Wingmen leave it alone", 0)]))
      + field(296, 572, "Gives up at", "never", 100, 118) + field(530, 572, "Changes sides", "never", 100, 118) + field(296, 602, "Scuttles", "never", 100, 118) + field(530, 602, "Item aboard", "none", 100, 118, True)
    + panel(770, 88, 490, 278, "How it comes in") + "".join(field(786, 122 + i * 29, a, b, 330, 122, p) for i, (a, b, p) in enumerate([
        ("When", "trigger: lamp_lit", True), ("Then waits", "20 s to 40 s", False), ("Out of", "hangar of carrier", True), ("or: distance", "-", False), ("or: bearing", "-", False), ("Spread", "80 m", False), ("Clear of others", "the bigger hull's radius", False), ("Goes home to", "carrier", True)]))
    + panel(770, 376, 490, 292, "Can be scanned") + tick(786, 412, "The player can scan it", True) + field(786, 440, "Within", "400 m", 330, 122) + field(786, 469, "For", "2 s", 330, 122) + tick(786, 502, "Only once it is disabled", False)
      + field(786, 528, "Message", "Nothing aboard {name} but spare tyres.", 330, 122) + t(786, 566, "What a scan finds is set under Special, Items:", "d", 12) + t(786, 584, "each item is aboard one ship and can be moved by a trigger.", "d", 12),
    "Numbers can be given for each difficulty level: press L in a field.")
S["07-orders"] = lambda: frame("Orders", panel(20, 88, 250, 580, "Groups") + table(32, 118, [("Name", 116), ("Order", 116)], [("wing", "escort"), ("lamplighter", "travel"), ("station", "hold"), ("carrier", "hold"), ("raiders", "attack"), ("grapplers", "steal cargo"), ("boat", "dock")], 5, 28)
    + panel(280, 88, 980, 300, "grapplers") + table(296, 122, [("When", 330), ("Order", 170), ("Target", 200), ("How", 240)], [
        ("at first", ("steal cargo", "h"), "lamplighter's pods", "bring them to carrier"), ("cargo_seized(grapplers)", ("return to mothership", "h"), "carrier", "through the hangar"),
        ("destroyed(carrier)", ("escape", "h"), "nearest jump point", "full speed"), ("var(lamp_lit) == 1", ("destroy", "h"), "lamplighter", "at least 2 on it")], 0, 32)
      + btn(296, 344, 150, "Add a change", True) + btn(454, 344, 110, "Up") + btn(572, 344, 110, "Down") + btn(690, 344, 110, "Remove") + t(820, 349, "The last line whose condition has come true counts.", "d", 12)
    + panel(280, 398, 480, 270, "Order") + "".join(btn(296 + (i % 4) * 113, 432 + (i // 4) * 34, 108, n, n == "Steal cargo") for i, n in enumerate(["Attack", "Destroy", "Disable", "Defend", "Follow", "Escort", "Dock", "Steal cargo", "Capture", "Scan", "Travel", "Patrol", "Escape", "Go home", "Hold", "Stand off", "Mine", "Board", "Circle", "Behaviour"]))
      + t(296, 614, "Which behaviour flies each order is set in the pack's rules.", "d", 12)
    + panel(770, 398, 490, 270, "Steal cargo: how") + "".join(field(786, 432 + i * 29, a, b, 320, 132, p) for i, (a, b, p) in enumerate([("Take", "lamplighter's pods", True), ("Bring them to", "carrier", True), ("Give up when", "never", True), ("Then", "destroy what is left", True), ("Fights within", "3 km of the target", False), ("Answers within", "600 m", False), ("At most", "1 at a time", False)])),
    "Orders are given to a group. A wave can be given an order of its own.")
def timeline():
    o = f'<svg style="left:36px;top:124px" width="1208" height="250" font-family="Menlo" font-size="11">'
    for i in range(13): o += f'<path d="M{130+i*88} 18V244" stroke="#232947"/><text x="{130+i*88}" y="12" fill="{DIM}" text-anchor="middle">{i}:00</text>'
    rows = [("lamplighter", BLUE, [(0, 9.4, "crosses, about 9 min")]), ("station", BLUE, [(0, 12, "")]), ("raiders", RED, [(2.4, 2.2, "1"), (5.3, 2.2, "2"), (8.2, 2.4, "3")]),
            ("grapplers", "#ff9d5c", [(1.2, 1.6, "1"), (3.6, 1.6, "2"), (6, 1.6, "3")]), ("boat", GREEN, [(3.8, 3.2, "docked 3-5 min")]), ("carrier", RED, [(0, 10, "leaves after the last wave")])]
    for r, (n, c, bars) in enumerate(rows):
        y = 28 + r * 36; o += f'<text x="4" y="{y+16}" fill="{c}">{n}</text>'
        for a, w, s in bars: o += f'<rect x="{130+a*88}" y="{y}" width="{w*88}" height="22" fill="{c}" fill-opacity=".25" stroke="{c}"/><text x="{136+a*88}" y="{y+15}" fill="{TEXT}">{s}</text>'
    for a, s in ((2.0, "lamp_lit"), (7.0, "boat home")): o += f'<path d="M{130+a*88} 18V244" stroke="{GOLD}" stroke-dasharray="4 3"/><text x="{134+a*88}" y="240" fill="{GOLD}">{s}</text>'
    return o + "</svg>"
S["08-waves"] = lambda: frame("Waves", panel(20, 88, 1240, 300, "One likely course of the battle (from a trial run)") + timeline()
    + panel(20, 398, 720, 270, "Waves") + table(36, 430, [("Group", 100), ("Ships", 60), ("Comes when", 250), ("After", 90), ("Times", 60), ("Out of", 120)], [
        ("raiders", "3-4", "trigger lamp_lit", "20-40 s", "1", "carrier"), ("raiders", "3-4", "the wave before is beaten", "60-90 s", "2", "carrier"), ("grapplers", "1", "time > 70 s", "-", "1", "carrier"),
        ("grapplers", "1", "the wave before is beaten", "10 s", "2", "carrier"), ("boat", "1", "distance(lamplighter, station) < 1 km", "5 s", "1", "lamplighter")], 1, 28) + btn(36, 624, 130, "Add a wave", True) + btn(174, 624, 110, "Remove")
    + panel(750, 398, 510, 270, "Wave 2 of raiders") + "".join(field(766, 430 + i * 28, a, b, 340, 130, p) for i, (a, b, p) in enumerate([("Comes when", "the wave before is beaten", True), ("then waits", "60 s to 90 s", False), ("Repeats", "2 times", False), ("How many", "that of the group", False), ("Out of", "hangar of carrier", True), ("Order", "that of the group", True)]))
      + t(766, 604, "Beaten: destroyed, disabled, broken down, given up or gone.", "d", 12) + t(766, 624, "The next wave can also wait for the last one's task.", "d", 12),
    "Bars show when a group was in the battle in the trial run, not a promise.")
S["09-triggers"] = lambda: frame("Triggers", panel(20, 88, 300, 580, "State of the mission") + table(32, 120, [("Variable", 130), ("Starts", 60), ("Set by", 80)], [("lamp_lit", "0", "1 trigger"), ("pods_lost", "0", "1 trigger"), ("boats_home", "0", "1 trigger"), ("alarm", "0", "2 triggers")], 0, 28) + btn(36, 262, 130, "New", True) + btn(174, 262, 130, "Remove")
      + t(36, 306, "ALWAYS THERE", "h", 12) + "".join(t(36, 328 + i * 20, s, "d", 12) for i, s in enumerate(["time, difficulty", "for each group: arrived, count,", "  destroyed, disabled, docked,", "  hull, cargo, gone ...", "for each pair: distance", "for each item: who has it"]))
      + t(36, 470, "A variable is a number.", "d", 12) + t(36, 488, "yes and no are 1 and 0.", "d", 12)
    + panel(330, 88, 930, 330, "Triggers") + table(346, 120, [("Of", 100), ("Event", 270), ("Only if", 160), ("Does", 370)], [
        (("mission", "h"), "docking_complete(boat, station)", "", "set lamp_lit = 1; radio: The light is on!"), (("lamplighter", "h"), "attacked", "var(alarm) == 0", "set alarm = 1; radio: We are under fire!"),
        (("lamplighter", "h"), "cargo_seized", "", "add 1 to pods_lost"), (("boat", "h"), "arrived(lamplighter)", "", "add 1 to boats_home"),
        (("carrier", "h"), "component_destroyed(hangar)", "", "order raiders: destroy lamplighter"), (("mission", "h"), "when boats_home >= 1 and time > 5 min", "", "order carrier: escape")], 0, 30)
      + btn(346, 374, 150, "Add for mission", True) + btn(504, 374, 150, "Add for a group") + btn(662, 374, 110, "Copy") + btn(780, 374, 110, "Remove") + btn(898, 374, 150, "Where used")
    + panel(330, 428, 930, 240, "docking_complete(boat, station)") + field(346, 460, "Happens to", "boat", 240, 110, True) + field(346, 488, "Event", "docking_complete", 240, 110, True) + field(346, 516, "With", "station", 240, 110, True) + field(346, 544, "Which", "the first one", 240, 110, True) + field(346, 572, "Only if", "always", 240, 110, True) + field(346, 600, "Then waits", "0 s", 240, 110)
      + t(720, 458, "DOES, IN THIS ORDER", "h", 12) + table(720, 474, [("", 150), ("", 360)], [("set a variable", "lamp_lit = 1"), ("radio", "@chat.lamp_lit, spoken by lamplighter"), ("move an item", "lamp: from boat to station"), ("give an order", "lamplighter: travel to jump 2")], -1, 26) + btn(726, 606, 130, "Add", True) + btn(864, 606, 110, "Remove"),
    "Events happen once; conditions hold. Both can start a trigger.")
S["10-event"] = lambda: S["09-triggers"]() + at(0, 0, 1280, 720, "", "", "background:rgba(4,5,12,.72)") + panel(140, 70, 1000, 580, "What starts the trigger?") + "".join(
      t(164 + (c % 4) * 240, 112 + (c // 4) * 262, h, "h", 12) + "".join(btn(164 + (c % 4) * 240, 134 + (c // 4) * 262 + i * 30, 226, n, n == "target_distance", 26) for i, n in enumerate(l)) for c, (h, l) in enumerate([
        ("COMING AND GOING", ["arrived", "departed", "jumped", "returned", "wave_beaten"]), ("STATE", ["attacked", "damaged", "component_destroyed", "disabled", "recovered", "destroyed"]),
        ("DOCKING AND CARGO", ["docked", "docking_complete", "docking_failed", "cargo_seized", "cargo_delivered", "boarded"]), ("WHAT IT IS AFTER", ["target_destroyed", "target_disabled", "target_seized", "target_scanned", "target_distance"]),
        ("SCANNING AND ITEMS", ["scanned", "item_found", "item_moved"]), ("THE MISSION", ["started", "timer", "variable_changed", "condition holds"])]))\
      + t(644, 374, "TARGET_DISTANCE", "h", 12) + field(644, 396, "From", "raiders", 300, 130, True) + field(644, 424, "To", "lamplighter", 300, 130, True) + field(644, 452, "Is", "inside a range", 300, 130, True) + field(644, 480, "Between", "0 and 2 km", 300, 130)\
      + t(644, 516, "less, at most, equal (within 5 %), at least, more,", "d", 12) + t(644, 534, "inside a range, outside a range", "d", 12) + btn(844, 604, 130, "Choose", True) + btn(984, 604, 130, "Cancel")
S["11-goals"] = lambda: frame("Goals", panel(20, 88, 615, 280, "How it ends") + table(36, 120, [("Result", 90), ("When", 480)], [(("won", "g"), "var(lamp_lit) == 1 and gone(lamplighter) and not destroyed(lamplighter)"), (("lost", "r"), "destroyed(lamplighter) or destroyed(station)"), ("draw", "never"), ("secured", "never  (won, but the battle goes on)"), ("time limit", "20 min, then lost"), ("order given", "Bring the lamp to the station and see the ship out.")], 0, 30)
      + btn(36, 328, 200, "Set by a trigger", True) + btn(244, 328, 200, "Write a condition")
    + panel(645, 88, 615, 280, "Side objectives") + table(661, 120, [("Kind", 90), ("What", 270), ("Reward", 220)], [("secondary", "Lose no cargo pod", "$25,000"), ("secondary", "Both wingmen come home", "score"), ("tertiary", "Disable the grappler", "report: tugs"), (("hidden", "d"), "Destroy the carrier", "research: naval_ray")], 0, 30)
      + field(661, 268, "Met", "if it still holds when the battle is won", 330, 100, True) + field(661, 296, "Condition", "var(pods_lost) == 0", 330, 100, True) + btn(661, 328, 130, "Add", True) + btn(799, 328, 130, "Remove")
    + panel(20, 378, 1240, 290, "What it brings") + table(36, 410, [("", 90), ("Money", 100), ("Score", 180), ("Standing", 230), ("Goods and salvage", 210), ("Knowledge", 240), ("Story", 150)], [
        (("won", "g"), "$80,000", "convoy_saved", "consortium +8, senate +2", "salvage, captured craft", "page: The Lamps", "flag lamps_1"), (("lost", "r"), "-", "convoy_lost", "consortium -6", "-", "-", "-"),
        ("draw", "-", "-", "-", "salvage", "-", "-"), ("left early", "-", "mission_abandoned", "consortium -3", "-", "-", "-"), ("shot down", "-", "convoy_lost", "consortium -6", "-", "-", "-"), (("objective 1", "h"), "$25,000", "-", "-", "2 x cosmium", "-", "-")], 0, 30)
      + btn(36, 624, 130, "Add", True) + t(180, 629, "Nothing has to be given: what is shot down or taken whole is salvaged all the same.", "d", 12), "Rewards of side objectives come on top of those of the result.")
S["12-campaign"] = lambda: frame("Campaign", panel(20, 88, 410, 580, "How it is offered") + "".join(tick(36, 124 + i * 46, a, i == 1) + t(59, 141 + i * 46, b, "d", 11, 360) for i, (a, b) in enumerate([
        ("Only on the Launcher and in the simulator", "for a battle without a campaign"), ("As a craft on the map", "a contact that can be seen coming and met"), ("As a message", "a side mission or an event: take it now or not"), ("As a chapter", "a step of a story, in its order"),
        ("As an attack on something", "a base, facility, convoy, survey or science ship"), ("As a place to go to", "stays at a star until it is dealt with"), ("When intelligence finds it", "a report of the agents gives it away")]))
      + t(36, 460, "PLACE IN THE STORY", "h", 12) + field(36, 482, "Chapter list", "none", 236, 130, True) + field(36, 510, "Comes after", "-", 236, 130, True) + field(36, 538, "Repeats", "every time", 236, 130, True) + field(36, 566, "If lost", "comes round again", 236, 130, True) + field(36, 594, "Starts event", "none", 236, 130, True)
    + panel(440, 88, 400, 290, "How often") + "".join(field(456, 122 + i * 29, a, b, 238, 130, p) for i, (a, b, p) in enumerate([("Tried every", "9 days", False), ("Chance", "35 %", False), ("From month", "2", False), ("To month", "no end", False), ("Rest after it", "3 days", False), ("Latest", "never forced", False)]))
      + t(456, 304, "About once in 26 days, from month 2.", "g", 12) + t(456, 324, "Fits into the campaign's 4 to 8 attacks a month.", "d", 12)
    + panel(440, 388, 400, 280, "Only if") + table(452, 420, [("Condition", 368)], [("fired(ch01) >= 1",), ("relation(consortium) > -10",), ("research_site(vesta_reach)",)], 0, 28) + btn(456, 534, 120, "Add", True) + btn(584, 534, 120, "Remove")
      + field(456, 578, "Flown by", "dominion", 238, 130, True) + field(456, 607, "Must carry", "nothing special", 238, 130, True)
    + panel(850, 88, 410, 580, "Is the player ready for it?") + table(862, 120, [("Needs", 180), ("At least", 200)], [("research", "heat_ray"), ("research", "deflector_screen"), ("rockets", "2"), ("pilots", "2"), ("item", "-"), ("enemy's technology", "any")], 0, 28)
      + btn(866, 318, 120, "Add", True) + btn(994, 318, 120, "Remove") + btn(1122, 318, 122, "Suggest") + t(866, 366, "WHAT THE EDITOR FOUND", "h", 12)
      + "".join(t(866, 388 + i * 20, s, c, 12, 385) for i, (s, c) in enumerate([("Toughest enemy: carrier, not needed to win", "d"), ("Toughest needed: grappler, 900 points", "d"), ("Blaster: 45 hits.  Heat ray: 24 hits.", "d"), ("heat_ray is researched on day 22 at the", ""), ("earliest, so month 2 is late enough.", ""), ("", ""), ("Grapplers must be disabled for objective 3:", "r"), ("magnet_ray is not among the needs.", "r")]))
      + btn(866, 560, 180, "Add magnet_ray"), "Saved as offer: in the mission's own file. The campaign's files need no change.")
def star(x, y, n, c=TEXT, r=4): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}"/><text x="{x+9}" y="{y+4}" fill="{DIM}">{n}</text>'
def chart():
    P = {"Umbra": (650, 90), "Kestrel": (560, 170), "Dunmore": (450, 130), "Vesta Reach": (350, 230), "Anvil": (230, 180), "Haven": (120, 300), "Gateway": (60, 140), "Corrie": (470, 330), "Low Light": (610, 350)}
    L = [("Umbra", "Kestrel"), ("Kestrel", "Dunmore"), ("Dunmore", "Vesta Reach"), ("Vesta Reach", "Anvil"), ("Anvil", "Haven"), ("Haven", "Gateway"), ("Vesta Reach", "Corrie"), ("Corrie", "Low Light"), ("Kestrel", "Low Light")]
    o = f'<svg style="left:36px;top:124px" width="768" height="420" font-family="Menlo" font-size="11"><rect width="768" height="420" fill="#090b16"/>'
    for a, b in L: o += f'<path d="M{P[a][0]} {P[a][1]}L{P[b][0]} {P[b][1]}" stroke="#39406a"/>'
    o += f'<path d="M650 90L560 170L450 130L350 230" stroke="{RED}" stroke-width="2" stroke-dasharray="6 4" fill="none"/><circle cx="120" cy="300" r="150" fill="none" stroke="{GREEN}" stroke-dasharray="3 5"/>'
    for n, (x, y) in P.items(): o += star(x, y, n)
    o += sym("ship", 508, 152, RED, -110) + f'<text x="486" y="186" fill="{RED}">strike force</text>' + sym("station", 350, 230, BLUE) + sym("station", 120, 300, GREEN) + f'<text x="100" y="330" fill="{GREEN}">your base</text>'
    for k, (x, y) in enumerate([(650, 90), (560, 170), (450, 130)]): o += f'<text x="{x-16}" y="{y-12}" fill="{RED}">{3-k}</text>'
    return o + "</svg>"
S["13-approach"] = lambda: frame("Campaign", panel(20, 88, 800, 580, "On the campaign's map") + chart()
      + t(36, 556, "Example on the campaign's own map. In a real campaign the start is drawn from the stars that fit.", "d", 12) + btn(36, 584, 150, "Another example", True) + t(200, 589, "Red numbers: jumps still to go.  Green ring: the first base's radar.", "d", 12)
    + panel(830, 88, 430, 580, "Seen coming") + tick(846, 124, "The enemy crosses the map before the battle", True) + "".join(field(846, 152 + i * 29, a, b, 250, 146, p) for i, (a, b, p) in enumerate([
        ("Sets out from", "3 jumps away", False), ("or from", "a star of the dominion", True), ("Goes to", "a science station", True), ("Speed", "180  (rockets fly 220)", False), ("Seen", "when radar has it", True), ("Warning", "none before that", True), ("Met on the way", "yes", True), ("Battle then", "intercept_raiders", True), ("If nobody comes", "it does what it came for", True), ("Stays after", "4 hours", False), ("Shown as", "strike force", True), ("Hidden lanes", "may use them", True)]))
      + t(846, 512, "Travels about 14 hours.", "g", 12) + t(846, 532, "Rockets from the first base need 9 hours:", "d", 12) + t(846, 550, "there is time if it is seen 2 jumps away.", "d", 12)
      + t(846, 586, "A battle offered as a message shows nothing", "d", 12) + t(846, 604, "on the map beforehand.", "d", 12), "The same settings as a raid's in the campaign's rules.")
S["14-story"] = lambda: frame("Story", panel(20, 88, 500, 280, "Briefing") + field(36, 122, "Name", "The Lamplighter", 350, 104) + field(36, 150, "Order", "Bring the lamp to the station.", 350, 104) + at(36, 184, 468, 130, "f", "The dark station at {system} has asked for a light.<br>A Consortium ship is bringing one. Raiders have been<br>seen near the lane, {pilot}. See it in, and see it out.", "line-height:20px;padding:6px 8px;font-size:12px")
      + t(36, 324, "Names: {system} {base} {pilot} {enemy} {raid} {corporation}", "d", 12, 480) + t(36, 342, "Forces are listed by themselves, but for groups kept secret.", "d", 12, 480)
    + panel(20, 378, 500, 290, "Debriefing") + table(32, 410, [("Result", 100), ("Text", 370)], [(("won", "g"), "A light burns at {system} tonight."), (("lost", "r"), "It is dark again out there."), ("draw", "Nobody can say who had the best of it."), ("left early", "They waited for you."), ("shot down", "(the campaign's own)")], 0, 30) + btn(36, 624, 180, "English  v")
    + panel(530, 88, 730, 580, "Radio") + table(546, 120, [("When", 260), ("Who", 110), ("Says", 330)], [("started", "lamplighter", "Good to see you, rockets."), ("arrived(raiders)", "wing", "Saucers, out of the big one!"), ("trigger lamp_lit", "station", "We can see our hands again!"), ("hull(lamplighter) < 50 %", "lamplighter", "We cannot take much more!"), ("cargo_seized(grapplers)", "wing", "They have one of the pods!"), ("target_disabled", "(player)", "That one is asleep.")], 2, 30)
      + field(546, 356, "Line", "We can see our hands again!", 560, 110) + field(546, 384, "Speaker", "station_keeper  (name and portrait)", 560, 110, True) + field(546, 412, "Clip", "none: text only", 560, 110, True) + field(546, 440, "Text key", "@chat.lamplighter.lit", 560, 110) + btn(546, 478, 130, "Add", True) + btn(684, 478, 130, "Remove") + btn(822, 478, 130, "Hear it")
      + t(546, 530, "Texts are kept in text/en/lamplighter.yaml, one file for each language.", "d", 12) + t(546, 550, "A line on the comms panel stays until its time is over.", "d", 12), "Every text can be translated: choose the language at the bottom left.")
S["15-special"] = lambda: frame("Special", panel(20, 88, 410, 290, "Items to be found or fetched") + table(32, 120, [("Item", 90), ("Aboard", 130), ("Scan says", 160)], [("lamp", "boat", "The lamp"), ("stowaway", "one of 3 pods", "Somebody is in there!")], 1, 28)
      + field(36, 204, "Known to", "nobody", 250, 116, True) + field(36, 232, "Sought by", "seekers: 400 m, 8 s", 250, 116) + field(36, 260, "Fetched by", "boat, enemy_boat", 250, 116, True) + field(36, 288, "Taken off", "only a stopped ship", 250, 116, True) + btn(36, 330, 110, "Add", True) + btn(154, 330, 110, "Remove")
    + panel(440, 88, 410, 290, "Ships that can be boarded") + "".join(field(456, 122 + i * 29, a, b, 250, 116, p) for i, (a, b, p) in enumerate([("Ships", "lamplighter", True), ("Boarders", "none", True), ("Won back by", "boat", True), ("Then shot at by", "raiders", True), ("Runs with", "stolen_ship", True), ("Runs at least", "6 km", False), ("Gives up after", "400 damage", False)]))
    + panel(860, 88, 400, 290, "A second place") + tick(876, 124, "The battle goes on somewhere else", False) + "".join(field(876, 152 + i * 29, a, b, 240, 116, p) for i, (a, b, p) in enumerate([("When", "-", True), ("Where", "-", True), ("Come out at", "-", False), ("Repaired", "no", True), ("Rearmed", "no", True), ("Way home", "from anywhere", True)]))
    + panel(20, 388, 620, 280, "Drawn anew for every battle") + table(32, 420, [("Group", 90), ("Choice", 170), ("Weight", 60), ("Changes", 280)], [("place", "moon orbit", "2", "place"), ("place", "asteroid field", "1", "place, asteroids"), ("enemy", "Dominion", "1", "raiders, carrier, radio"), ("enemy", "Black Comet", "1", "raiders, carrier, radio, briefing")], 1, 28)
      + btn(36, 572, 150, "Add a choice", True) + btn(194, 572, 150, "Edit as map") + t(36, 614, "2 x 2 = 4 forms of this mission. The map shows one: asteroids, Dominion.", "d", 12)
    + panel(650, 388, 610, 280, "The rest") + "".join(field(666, 422 + i * 29, a, b, 380, 190, p) for i, (a, b, p) in enumerate([("Enemies here in any case", "dominion - consortium", True), ("Someone must carry", "nothing special", True), ("Player's capital ship", "none", True), ("Cargo that counts", "pods of lamplighter", True), ("Attacked ship's guards", "none", True), ("Player starts", "leaving jump 1", True), ("Captives in the cargo", "no", True)])),
    "Everything here is optional.")
S["16-check"] = lambda: frame("Check", panel(20, 88, 760, 290, "What does not fit") + table(32, 120, [("", 90), ("Where", 170), ("What", 470)], [(("fault", "r"), "Triggers, 5", "carrier has no part 'hangar'; it has: bay, turret_1 ... turret_6"), (("warning", "h"), "Goals, won", "can hold while boat is still outside: nobody waits for it"), (("warning", "h"), "Campaign", "objective 3 needs a magnet ray, the needs do not ask for one"), (("warning", "h"), "Groups, wing", "starts 40 m from the player: they touch when both coast"), (("note", "d"), "Waves, 3", "never came in 20 trial runs")], 0, 32) + btn(36, 334, 150, "Go there", True) + btn(194, 334, 150, "Check again")
    + panel(790, 88, 470, 290, "Trial runs") + table(802, 120, [("Level", 110), ("Won", 70), ("Lost", 70), ("Draw", 70), ("Minutes", 100)], [("Cadet", ("5", "g"), "0", "0", "8.1"), ("Ranger", ("4", "g"), "1", "0", "9.0"), ("Captain", ("2", "g"), "3", "0", "9.6"), ("Space Ace", ("1", "g"), ("4", "r"), "0", "7.2")], -1, 28) + t(806, 262, "Flown by the computer, 5 battles each.", "d", 12) + t(806, 280, "A guide to faults, not to how hard it feels.", "d", 12) + btn(806, 334, 150, "Fly 20 battles", True) + btn(964, 334, 150, "Show one")
    + panel(20, 388, 760, 280, "Test flight") + "".join(field(36, 422 + i * 29, a, b, 380, 150, p) for i, (a, b, p) in enumerate([("Difficulty", "Ranger", True), ("Rocket", "comet with heat_ray, deflector_screen", True), ("Wingmen", "2", False), ("Start at", "trigger lamp_lit  (what came before is skipped)", True), ("Drawn choices", "asteroid field, Dominion", True)])) + tick(36, 578, "Cannot be destroyed", False, 200) + tick(256, 578, "Show variables and orders while flying", True, 300) + btn(36, 624, 200, "Fly it now", True) + btn(244, 624, 200, "Offer it in my campaign")
    + panel(790, 388, 470, 280, "Seen in flight") + "".join(t(806, 420 + i * 22, s, c, 12, 440) for i, (s, c) in enumerate([("3:52   lamp_lit = 1   pods_lost = 0   alarm = 1", "h"), ("0:41   attacked(lamplighter)", ""), ("       set alarm = 1; radio", "d"), ("2:07   docked(boat, station)", ""), ("3:50   docking_complete(boat, station)", ""), ("       set lamp_lit = 1; lamp to station", "d"), ("3:52   order lamplighter: travel to jump 2", ""), ("raiders: attack lamplighter, 1.8 km", "r"), ("grapplers: steal cargo, 640 m", "r")])),
    "Saving is always possible; a mission with faults is left out of the campaign.")

def shoot(name):
    with tempfile.TemporaryDirectory() as d:
        page = os.path.join(d, "p.html")
        with open(page, "w") as f: f.write(f'<!doctype html><meta charset="utf-8"><style>{CSS}</style><body>{S[name]()}</body>')
        out = os.path.abspath(os.path.join(OUT, name + ".png"))
        subprocess.run([CHROME, "--headless", "--disable-gpu", f"--user-data-dir={d}/u", "--window-size=1280,720", "--force-device-scale-factor=1.5", "--hide-scrollbars", f"--screenshot={out}", "file://" + page], check=True, capture_output=True, timeout=60)
if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    with ThreadPoolExecutor(4) as ex: list(ex.map(shoot, sys.argv[1:] or S))
