#!/usr/bin/env python3
"""Writes packs/interceptor/strategy/databank.yaml: the UFOpedia's index.

Usage: python3 tools/interceptor_databank.py <the player's Interceptor.exe> <LangFile1.txt>

The executable fills its databank tables in one routine (0x52eb7b in the CD release): a
long run of `mov dword [address], value`. Read as data (nothing is executed), they give
each of the nine categories' entries: the research topic that opens it (0x71a4d8, -1 =
always open) and its picture's resource number in WrappersDLL.dll (0x71abc0). The tables
have 42 entries a category. The titles and texts are the player's own text file's keys,
DATABANK_ITEM<category><nn> and DATABANK_TEXT<category><nn>.

Only references are written: text keys, resource numbers and topic ids.
"""
import re
import struct
import sys

COUNTS, OPENS, PICTURES = 0x71BE00, 0x71A4D8, 0x71ABC0
PER_CATEGORY = 42
NONE = 0xFFFFFFFF

# What each entry describes in our rules, so that a right click on it opens the entry. DERIVED
# by comparing the entries' titles with the items'; the entries of the alien station pods and
# of places have none.
ABOUT = {
    100: "hulls.lightning", 101: "hulls.firestar", 102: "hulls.avenger",
    200: "items.laser_cannon", 201: "items.heavy_laser", 202: "items.gatling_laser", 203: "items.tracer_cannon",
    204: "items.tracking_tracer_cannon", 205: "items.phase_cannon", 206: "items.plasma_cannon",
    207: "items.psi_blaster", 208: "items.tachyon_pulser",
    209: "items.xwinder", 210: "items.xwinder_missile_launcher",
    211: "items.fusion", 212: "items.fusion_missile_launcher",
    213: "items.permeator", 214: "items.permeator_missile_launcher",
    215: "items.doppelganger", 216: "items.doppelganger_missile_launcher",
    217: "items.nova_bomb", 218: "items.nova_bomb_launcher",
    219: "items.elerium_torpedo", 220: "items.elerium_torpedo_launcher",
    221: "items.enveloping_torpedo", 222: "items.enveloping_fusion_torpedo_launcher",
    223: "items.sidestep", 224: "items.sidestep_missile_launcher",
    225: "items.cloaking_torpedo", 226: "items.passive_cloaking_torpedo_launcher",
    227: "items.parallax_torpedo", 228: "items.parallax_torpedo_launcher",
    400: "items.armor_type1", 401: "items.armor_type2", 402: "items.armor_type3",
    403: "items.shield_type1", 404: "items.shield_type2", 405: "items.shield_type3", 406: "items.shield_type4",
    407: "items.ship_damage_control_computer",
    408: "items.engine_type1", 409: "items.engine_type2", 410: "items.engine_type3",
    411: "items.vector_control_thrusters", 412: "items.dimension_jump_drive",
    413: "items.sensor_targeting_system1", 414: "items.sensor_targeting_system2",
    415: "items.sensor_targeting_system3", 416: "items.cloaking_device",
    417: "items.ecmpod_type1", 418: "items.ecmpod_type2", 419: "items.tractor_beam",
    501: "modules.hangar", 502: "modules.personnel", 503: "modules.cargo", 504: "modules.probe_launch",
    505: "modules.downlink_type1", 506: "modules.downlink_type2", 507: "modules.downlink_type3",
    508: "modules.shield_generator_type1", 509: "modules.shield_generator_type2",
    510: "modules.shield_generator_type3",
    512: "modules.sensor_type1", 513: "modules.sensor_type2", 514: "modules.sensor_type3",
    515: "modules.ecmtype1", 516: "modules.ecmtype2", 517: "modules.training",
    518: "modules.advanced_damage_control", 519: "modules.missile_defense_*", 520: "modules.beam_defense_*",
    521: "modules.communications", 522: "modules.medical", 523: "modules.tractor",
    900: "items.sensor_probe", 901: "items.hunter_probe", 902: "items.intel_jammer_probe",
    904: "items.explosive_mine", 905: "items.beam_mine", 906: "items.missile_mine",
}


# What the exe opens by a number past the topics': by meeting the thing in a real battle
# (0x4d4b8b, 250 points each, VERIFIED). Our alien bases have beam and shield pods only, so the
# other modules open with the base (DERIVED).
MET = {704: "spirit", 706: "alien_opp", 707: "alien_outpost", 708: "harbinger",
       808: "alien_shield_pod", 809: "alien_shield_pod", 818: "alien_beam_pod"}
MET.update({n: "alien_base" for n in range(800, 821) if n not in MET})


def about(n, refs):
    """The `about:` list of entry `n`; a name ending in * stands for all that begin so."""
    name = ABOUT.get(int(n))
    if not name or not name.endswith("*"):
        return [name] if name else []
    section, start = name[:-1].split(".")
    return [f"{section}.{x}" for x in re.findall(rf"^  ({start}\w*):", refs, re.M)]


def file_offset(exe, va):
    """Where a virtual address is in the file, from the PE section table."""
    pe = struct.unpack_from("<I", exe, 0x3C)[0]
    sections = struct.unpack_from("<H", exe, pe + 6)[0]
    first = pe + 24 + struct.unpack_from("<H", exe, pe + 20)[0]
    rva = va - struct.unpack_from("<I", exe, pe + 24 + 28)[0]
    for i in range(sections):
        size, at, raw_size, raw = struct.unpack_from("<IIII", exe, first + 40 * i + 8)
        if at <= rva < at + max(size, raw_size):
            return raw + rva - at
    sys.exit(f"0x{va:x} is not in the executable")


def tables(exe, routine=0x52EB7B):
    """Every `mov dword [address], value` (C7 05) of the routine, up to its `ret`."""
    at, out = file_offset(exe, routine), {}
    while exe[at] != 0xC3:
        if exe[at] == 0xC7 and exe[at + 1] == 5:
            address, value = struct.unpack_from("<II", exe, at + 2)
            out[address] = value
            at += 10
        else:
            at += 1
    return out


def main():
    exe = open(sys.argv[1], "rb").read()
    text = open(sys.argv[2], encoding="latin-1").read()
    keys = set(re.findall(r"^DATABANK_ITEM(\d+)", text, re.M))
    refs = open("packs/interceptor/strategy/references.yaml", encoding="utf-8").read()
    topics = {int(n): t for n, t in re.findall(r"^  (\d+): (\w+)$", refs, re.M)}
    topics[78] = "alien_drone"  # listed twice (notes/re/strategy/README.md)
    t = tables(exe)
    if t.get(COUNTS) is None:
        sys.exit("the databank tables are not where the CD release has them")
    lines, skipped = [], []
    for c in range(9):
        for i in range(t[COUNTS + 4 * c]):
            n = f"{c + 1}{i:02}"
            at = 4 * (c * PER_CATEGORY + i)
            opens, picture = t.get(OPENS + at, NONE), t.get(PICTURES + at, 0)
            if n not in keys:
                continue
            if opens != NONE and opens not in topics and int(n) not in MET:
                skipped.append(f"{n} ({opens})")
                continue
            fields = [f'title: "@orig.DATABANK_ITEM{n}"', f'text: "@orig.DATABANK_TEXT{n}"',
                      f'category: "@orig.DATABANK_CATEGORY{c + 1}"']
            if 5000 < picture < 6000:
                fields.append(f'picture: "original:WrappersDLL.dll#{picture}"')
            if about(n, refs):
                fields.append(f"about: [{', '.join(about(n, refs))}]")
            if int(n) in MET:
                fields.append(f"met: [{MET[int(n)]}], score: 250")
            elif opens != NONE:
                fields.append(f"topic: {topics[opens]}")
            lines.append(f"  databank_{n}: {{{', '.join(fields)}}}")
    with open("packs/interceptor/strategy/databank.yaml", "w", encoding="utf-8") as f:
        f.write("# yaml-language-server: $schema=../../../schemas/rules.schema.json\n"
                "# GENERATED by tools/interceptor_databank.py from the player's own Interceptor.exe: the\n"
                "# UFOpedia's nine categories (VERIFIED: tables filled by 0x52eb7b; an entry is listed\n"
                "# when its topic is known, 0x53373d). References only: texts and pictures are read from\n"
                "# the player's files. `met:` entries open when the player meets the thing (0x4d4b8b).\n\n"
                "encyclopaedia:\n" + "\n".join(lines) + "\n")
    print(f"{len(lines)} entries, {len(skipped)} left out")


if __name__ == "__main__":
    main()
