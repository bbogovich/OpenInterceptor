"""Writes the option tables of the mission editor's design page from the engine's own sources, so
that nothing is left out. It stops if the engine has a mission key that no page of the editor shows.
    python3 tools/mission_editor/tables.py <folder of the engine's sources>"""
import json, os, re, sys
W = os.path.join(sys.argv[1], "")
PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../docs/specification/design/mission-editor.md")
R = json.load(open(W + "schemas/rules.schema.json"))
def follow(s):
    while "$ref" in s:
        node = R
        for p in s["$ref"][2:].split("/"): node = node[p]
        s = {**node, **{k: v for k, v in s.items() if k != "$ref"}}
    return s
def kind(s):
    s = follow(s)
    if "enum" in s: return ", ".join(map(str, s["enum"]))
    if "anyOf" in s: return " or ".join(dict.fromkeys(kind(x) for x in s["anyOf"] if "per_level" not in x.get("properties", {})))
    p = s.get("pattern", "")
    if p: return "time" if "s|min" in p else "distance" if "km" in p else "angle" if "deg" in p else "fraction" if "%" in p else "text"
    if s.get("type") == "array":
        n, item = s.get("minItems"), kind(s.get("items", {}))
        return f"{n} numbers" if n and n == s.get("maxItems") and item == "number" and n > 2 else f"[{item}, {item}]" if n == 2 == s.get("maxItems") else f"list of {item}"
    return {"object": "group", "boolean": "yes or no", "number": "number"}.get(s.get("type"), "text").replace("number or time", "time")
def props(s):
    s = follow(s)
    if "properties" in s: return s["properties"]
    for x in s.get("anyOf", []):
        p = props(x)
        if p and "per_level" not in p: return p
    for k in ("additionalProperties", "items"):
        if isinstance(s.get(k), dict): return props(s[k])
    return {}
HIDE = {"inherit", "delete", "variants"}
SHOWN = {  # page of the editor: the mission's keys on it
 "Map": "environment hazards sun starfield_seed player jump_points", "Waves": "waves", "Goals": "objectives optional orders secondary tertiary timer outcomes",
 "Story": "name briefing briefing_names order chatter debrief debrief_names", "Special": "passenger boarding jump hostile needs flagship random cargo guards prisoners"}
ROLES = {"Map": "class faction count at heading speed", "Orders": "goal behaviour change home escort", "Groups": "ai personalities inspect yields stays_disabled scuttle spare turns flight protect priority state modules hull destroyed_systems formation surprise aim arrive delay"}
def clean(s): return s.replace("|", "\\|").replace("<", "&lt;").replace("{", "&#123;")
def rows(p, prefix="", depth=3):
    out = []
    for k, v in p.items():
        if k in HIDE: continue
        v = follow(v); out.append(f"| `{prefix}{k}` | {kind(v)} | {clean(v.get('description', ''))} |")
        if depth and k not in ("random", "goal" if prefix.endswith("change.") else "", "at" if prefix == "waves." else "") and not (k == "minefield"): out += rows(props(v), prefix + k + ".", depth - 1)
    return out
HEAD = "| Key | Value | What it does |\n|---|---|---|\n"
def table(p, keys, prefix=""): return HEAD + "\n".join(rows({k: p[k] for k in keys.split()}, prefix)) + "\n"
def covered(p, shown, what):
    named = " ".join(shown.values()).split(); have = {k for k in p if k not in HIDE}
    if set(named) != have: sys.exit(f"{what}: not on any page: {sorted(have - set(named))}; unknown: {sorted(set(named) - have)}")
def names(file, a=None, b=None):
    t = open(W + "src/script/" + file).read()
    if a: i = t.index(a); t = t[i:t.index(b, i) if b else None]
    return re.findall(r'(?:Query|Action)Def\s*\{\s*name:\s*"([a-z_]+)",\s*args:\s*&\[(.*?)\],.*?doc:\s*"((?:[^"\\]|\\.)*)"', t, re.S)
ARG = {"Num": "number", "Name": "name", "Text": "text", "Role": "group", "Distance": "distance", "Time": "time"}
def group(n, args):
    """In a battle the first number of a query is a group, but for a few."""
    if n in ("random", "nova_bombs"): return args
    second = "number" if n.startswith("member_") else "distance"
    return [("group" if i == 0 or n == "distance" else second) if a == "number" else a for i, a in enumerate(args)]
def ids(n, args): return args if n == "random" else ["name" if a == "number" else a for a in args]
def calls(l, words=lambda n, args: args): return "| Name | What it says or does |\n|---|---|\n" + "\n".join("| `%s%s` | %s |" % (n, "(" + ", ".join(words(n, [ARG.get(x, x.lower()) for x in re.findall(r"::([A-Za-z]+)", a)])) + ")" if a.strip() else "", clean(re.sub(r"\s+", " ", d.replace("\\\n", "").replace('\\"', '"')))) for n, a, d in l) + "\n"
M = props(R["properties"]["missions"]); G = props(M["roles"])
covered({k: v for k, v in M.items() if k != "roles"}, SHOWN, "missions"); covered(G, ROLES, "roles")
raid = props(R["properties"]["raids"]); event = props(R["properties"]["events"])
P = {"mission": "\n".join(f"**On the page {t}**\n\n" + table(M, k) for t, k in SHOWN.items()), "roles": "\n".join(f"**On the page {t}**\n\n" + table(G, k, "roles.*.") for t, k in ROLES.items()),
     "raids": HEAD + "\n".join(rows(raid, depth=1)) + "\n", "events": HEAD + "\n".join(rows(event, depth=1)) + "\n",
     "queries": calls(names("battle.rs"), group), "campaign": calls(names("campaign.rs"), ids), "outcomes": calls(names("action.rs", "static MISSION_ACTIONS", "static EVENT_ACTIONS")) , "actions": calls(names("action.rs", "static EVENT_ACTIONS", "static OBJECT_ACTIONS"))}
# The outcomes shared with the battle are named constants before the list.
t = open(W + "src/script/action.rs").read(); extra = names("action.rs", None) ; seen = {n for n, _, _ in names("action.rs", "static MISSION_ACTIONS")}
before = [x for x in extra if t.index(f'"{x[0]}"') < t.index("static MISSION_ACTIONS")]
P["outcomes"] = calls(before + names("action.rs", "static MISSION_ACTIONS", "static EVENT_ACTIONS"))
s = open(PAGE).read()
for k, v in P.items():
    s, n = re.subn(rf"(<!-- table: {k} -->\n).*?(<!-- end -->)", lambda m: m[1] + "\n" + v + "\n" + m[2], s, flags=re.S)
    if n != 1: sys.exit(f"the page has no place for the table '{k}'")
open(PAGE, "w").write(s)
print({k: v.count("\n| `") for k, v in P.items()})
