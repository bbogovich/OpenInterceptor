#!/usr/bin/env python3
"""Synthesises the default campaign's interactive music (Stage 6.4).

Most states have two segments, each a seamless loop of four bars; the star map has more and
longer ones. With the stingers and cues they are - all written to resources/default/music/ as 16 kHz mono WAVs:

* cruise   - a calm saw-pad progression with a soft vibraphone arpeggio
* threat   - the same chords darkened, a pulsing bass and a theremin glide (the pulp
             serial's warning sound)
* battle   - faster, a driving bass ostinato, snare and brassy square stabs
* strategy - slow pads and a glockenspiel figure for the star map: the theme. Tracks 3 to 7
             play the same theme as slowly or slower on other instruments, two of them led by a
             theremin (THEME, below)
* strategy_contacts - the theme in its darkened chords, over a bass that never moves: the
             star map with an enemy on the radar
* strange_* - the same first three for battles with the visitors: unresolved chords, a
             heartbeat, and theremins that lead instead of warning
* pirate_* - the same three for battles with the raiders: one shanty of our own (PIRATE_CALL
             and PIRATE_ANSWER, below) on concertina and fiddle, with boots, claps, a theremin
             and the odd ray gun
* victory  - a rising major fanfare; death - a falling minor figure into noise
* cue_*    - one to four seconds each, played over whatever music is running when something
             happens: somebody arrives, is shot down, or a station falls

A segment may be followed by any other, so the newer ones also begin and end in silence
(`edges`), and none sounds louder than the first two of the star map (`loudness`).

Everything is generated from a short score in this file: no samples, no dependencies
(standard library only), deterministic output.
"""

import math
import os
import random
import struct
import wave

RATE = 16000
OUT = os.path.join(os.path.dirname(__file__), "..", "..", "resources", "default", "music")
TAU = 2 * math.pi


def midi(n):
    return 440.0 * 2 ** ((n - 69) / 12)


def saw(p):
    return 2 * (p % 1.0) - 1


def square(p, duty=0.5):
    return 1.0 if (p % 1.0) < duty else -1.0


def tri(p):
    q = p % 1.0
    return 4 * q - 1 if q < 0.5 else 3 - 4 * q


def wave_table(strengths, size=2048):
    """One turn of a wave made of overtones, the first as strong as `strengths[0]` and so on,
    worked out once and then only looked up: much quicker than a handful of sines per sample.
    The list also says where to stop: an overtone above half of RATE would come back as a
    wrong, lower note."""
    return [sum(a * math.sin(TAU * (k + 1) * i / size) for k, a in enumerate(strengths)) for i in range(size)]


def look(table, p):
    return table[int((p % 1.0) * len(table)) % len(table)]


REED = wave_table([0.6, 0.36, 0.3, 0.18, 0.14, 0.08])
BOWED = wave_table([0.6 / k for k in range(1, 10)])

# The further instruments, of the star map and the pirates: what each sounds like at phase `p` (in turns), `t` seconds
# after it is struck or blown, its dying away included.
EXTRA = {
    # An electric organ: four drawbars and a slow tremulant.
    "organ": lambda p, t: (math.sin(TAU * p) + 0.5 * math.sin(TAU * 2 * p) + 0.3 * math.sin(TAU * 3 * p)
                           + 0.15 * math.sin(TAU * 4 * p)) * 0.5 * (1 + 0.15 * math.sin(TAU * 5.5 * t))
    * min(1.0, t / 0.08),
    # Steel plates over wooden boxes: rounder than the glockenspiel.
    "celesta": lambda p, t: (math.sin(TAU * p) + 0.2 * math.sin(TAU * 4 * p) * math.exp(-t / 0.1))
    * math.exp(-t / 0.6) * min(1.0, t / 0.003),
    "harp": lambda p, t: tri(p) * math.exp(-t / 0.45) * min(1.0, t / 0.003),
    "pizz": lambda p, t: tri(p) * math.exp(-t / 0.16) * min(1.0, t / 0.003),
    # A clarinet has the odd overtones only.
    "clarinet": lambda p, t: (math.sin(TAU * p) + 0.3 * math.sin(TAU * 3 * p) + 0.1 * math.sin(TAU * 5 * p))
    * min(1.0, t / 0.06) * (1 + 0.08 * math.sin(TAU * 5 * t)),
    # A kettledrum: its pitch falls a little after the stroke.
    "drum": lambda p, t: math.sin(TAU * (p + 1.2 * (1 - math.exp(-t / 0.04)))) * math.exp(-t / 0.3)
    * min(1.0, t / 0.004),
    # Brushes on a snare drum, and a clock.
    "brush": lambda p, t: random.uniform(-1, 1) * min(1.0, t / 0.03) * math.exp(-t / 0.07),
    "tick": lambda p, t: math.sin(TAU * p) * math.exp(-t / 0.012),
    # A concertina: every key blows two reeds a little out of tune, which makes it shimmer. (One
    # is the weaker: two equal ones would silence each other a few times a second.)
    "reed": lambda p, t: (0.75 * look(REED, p) + 0.25 * look(REED, p * 1.006)) * min(1.0, t / 0.025),
    # A fiddle: as sharp as a saw, and the finger trembles once the note is held.
    "fiddle": lambda p, t: look(BOWED, p + 0.12 * min(1.0, t / 0.3) * math.sin(TAU * 5.8 * t)) * min(1.0, t / 0.03),
    # An analogue synthesiser's bass: it starts bright and its filter closes at once.
    "moog": lambda p, t: (look(BOWED, p) * math.exp(-t / 0.07) + 0.9 * math.sin(TAU * p)
                          + 0.35 * math.sin(TAU * 2 * p)) * math.exp(-t / 0.35) * min(1.0, t / 0.004),
    # A boot on the deck, and the crew's hands: three claps so close that they sound as one.
    "stomp": lambda p, t: (math.sin(TAU * (p + 1.5 * (1 - math.exp(-t / 0.025)))) * math.exp(-t / 0.11)
                           + 0.35 * random.uniform(-1, 1) * math.exp(-t / 0.018)) * min(1.0, t / 0.002),
    "clap": lambda p, t: random.uniform(-1, 1) * (math.exp(-(t % 0.011) / 0.004) if t < 0.033
                                                  else math.exp(-(t - 0.033) / 0.045)),
    # A ray gun: the pitch drops from far above to the note within a tenth of a second.
    "ray": lambda p, t: math.sin(TAU * (p + 90 * (1 - math.exp(-t / 0.05)))) * math.exp(-t / 0.13)
    * min(1.0, t / 0.003),
}
# Bowed and blown ones, made of two saws: (attack s, release s, brightness 0 to 1). The brass
# is trombones and horns; `shiver` is strings trembling on one note.
# `swell` is the same brass, growing all the while, and `blare` is it at full blast.
SUNG = {"brass": (0.09, 0.18, 0.16), "shiver": (0.5, 0.5, 0.1), "swell": (0.9, 0.35, 0.3),
        "blare": (0.03, 0.5, 0.4)}


def render(length, notes):
    """Mixes `notes` - (start s, duration s, frequency, voice, level) - into a buffer of
    `length` seconds. A note running past the end wraps round to the start, so the
    buffer loops seamlessly."""
    n = int(length * RATE)
    buf = [0.0] * n
    for start, dur, freq, voice, level in notes:
        s0 = int(start * RATE)
        count = int(dur * RATE)
        lp = 0.0
        for i in range(count):
            t = i / RATE
            p = freq * t
            if voice == "pad":
                x = (saw(p) + saw(p * 1.004) + 0.5 * saw(p * 0.5)) / 2.5
                env = min(1.0, t / 0.3) * min(1.0, (dur - t) / 0.4)
                lp += (x - lp) * 0.08  # soften the saws
                x = lp
            elif voice == "vibe":
                x = math.sin(TAU * p) * (1 + 0.3 * math.sin(TAU * 5 * t))
                env = math.exp(-t / 0.5) * min(1.0, t / 0.005)
            elif voice == "glock":
                x = math.sin(TAU * p) + 0.3 * math.sin(TAU * p * 2.76)
                env = math.exp(-t / 0.35) * min(1.0, t / 0.002)
            elif voice == "bass":
                x = tri(p) * 0.8 + 0.2 * square(p)
                env = math.exp(-t / 0.25) * min(1.0, t / 0.004)
            elif voice == "theremin":
                # A slow glide up to the note with a wide vibrato.
                f = freq * (0.94 + 0.06 * min(1.0, t / 0.4)) * (1 + 0.012 * math.sin(TAU * 6 * t))
                lp += f / RATE
                x = math.sin(TAU * lp)
                env = min(1.0, t / 0.15) * min(1.0, (dur - t) / 0.2)
            elif voice == "stab":
                x = (square(p, 0.3) + square(p * 1.5, 0.3)) / 2
                env = math.exp(-t / 0.12) * min(1.0, t / 0.003)
            elif voice == "snare":
                x = random.uniform(-1, 1)
                env = math.exp(-t / 0.08)
            elif voice == "noise":
                x = random.uniform(-1, 1)
                env = min(1.0, t / 0.2) * math.exp(-t / 0.8)
            elif voice in EXTRA:
                x = EXTRA[voice](p, t)
                env = min(1.0, (dur - t) / 0.03)  # (whatever still sounds at the end is let go)
            elif voice in SUNG:
                attack, release, soft = SUNG[voice]
                x = saw(p) + saw(p * 1.004)
                lp += (x - lp) * soft * min(1.0, 0.3 + t / 0.2)  # brighter as it swells
                x = lp * (1 - 0.35 * (0.5 + 0.5 * math.sin(TAU * 8 * t))) if voice == "shiver" else lp
                env = min(1.0, t / attack) * min(1.0, (dur - t) / release)
            else:
                raise ValueError(f"no voice called {voice}")
            buf[(s0 + i) % n] += x * env * level
    return buf


# The progression: D minor, B flat, F, C (i - VI - III - VII), one chord a bar.
CHORDS = [[50, 53, 57], [46, 50, 53], [53, 57, 60], [48, 52, 55]]
DARK = [[50, 53, 56], [46, 49, 53], [49, 53, 56], [48, 51, 55]]   # diminished colours


def bars(bpm):
    return 4 * 60.0 / bpm


def cruise(variant):
    bar = bars(96)
    notes = []
    for b, ch in enumerate(CHORDS):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k), "pad", 0.22))
        pattern = [0, 1, 2, 1] if variant == 0 else [2, 1, 0, 1, 2, 0, 1, 2]
        step = bar / len(pattern)
        for i, c in enumerate(pattern):
            notes.append((b * bar + i * step, step * 2, midi(ch[c] + 24), "vibe", 0.16))
    return render(4 * bar, notes)


def threat(variant):
    bar = bars(100)
    notes = []
    for b, ch in enumerate(DARK):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k), "pad", 0.18))
        for i in range(8):
            notes.append((b * bar + i * bar / 8, bar / 8, midi(ch[0] - 12), "bass", 0.35))
    melody = [74, 73, 70, 69] if variant == 0 else [77, 74, 73, 70]
    for b, m in enumerate(melody):
        notes.append((b * bar + bar * 0.1, bar * 0.85, midi(m), "theremin", 0.22))
    return render(4 * bar, notes)


def battle(variant):
    bar = bars(132)
    notes = []
    for b, ch in enumerate(CHORDS if variant == 0 else DARK):
        root = ch[0] - 12
        for i, off in enumerate([0, 0, 12, 0, 7, 0, 10, 12]):
            notes.append((b * bar + i * bar / 8, bar / 8, midi(root + off), "bass", 0.4))
        for beat in (1, 3):
            notes.append((b * bar + beat * bar / 4, 0.2, 0, "snare", 0.25))
        for hit in (0, 2.5) if variant == 0 else (0, 1.5, 3):
            notes.append((b * bar + hit * bar / 4, 0.3, midi(ch[1] + 12), "stab", 0.2))
    return render(4 * bar, notes)


# The theme of the star map: in every bar the chord's fifth, its root and its third, three even
# notes. Every track of the star map has it.
THEME = [2, 0, 1]


def theme(chords, up, first=0):
    """The theme over `chords`, `up` semitones above them, as (bar, beat of three, note), the
    bars counted from `first`."""
    return [(first + b, i, ch[c] + up) for b, ch in enumerate(chords) for i, c in enumerate(THEME)]


def sing(buf, line, level):
    """Adds a theremin that plays `line` - (start s, duration s, note) - in one breath. Unlike
    the `theremin` voice, which starts every note anew, the hand here moves from note to note:
    the pitch slides over (portamento) and only then starts to tremble (vibrato)."""
    n = len(buf)
    phase, loud = 0.0, 0.0
    at = line[0][2] - 4.0  # it comes up from below
    for k, (start, dur, note) in enumerate(line):
        # A note followed at once by the next is held until that one starts.
        after = line[k + 1][0] if k + 1 < len(line) else None
        tied = after is not None and after - start - dur < 0.05
        end = after if tied else start + dur + 0.5  # (else half a second to die away)
        s0, s1 = int(start * RATE), int(end * RATE)
        for i in range(s0, s1):
            t = (i - s0) / RATE
            at += (note - at) / (0.075 * RATE)
            wobble = 0.45 * min(1.0, max(0.0, t - 0.2) / 0.5) * math.sin(TAU * 5.6 * i / RATE)
            phase += midi(at + wobble) / RATE
            want = 1.0 if tied or t < dur else 0.0
            loud += (want - loud) / (0.09 * RATE)
            buf[i % n] += (math.sin(TAU * phase) + 0.18 * math.sin(TAU * 2 * phase)) * loud * level
    return buf


def echo(buf, delay, gain):
    """A large, empty room: three echoes `delay` seconds apart, each `gain` as loud as the one
    before. What is still to be heard at the end goes on at the start, as in `render`."""
    d = int(delay * RATE)
    a, b, c = gain, gain ** 2, gain ** 3
    # (A negative index counts from the end of a list, which is just what is wanted here.)
    return [x + a * buf[i - d] + b * buf[i - 2 * d] + c * buf[i - 3 * d] for i, x in enumerate(buf)]


def edges(buf, seconds=0.012):
    """Fades the very ends to silence: too short to be heard as a gap, and no click whatever
    segment is played before or after."""
    k = int(seconds * RATE)
    for i in range(k):
        buf[i] *= i / k
        buf[-1 - i] *= i / k
    return buf


def strategy(variant):
    bar = bars(72)
    notes = []
    for b, ch in enumerate(CHORDS if variant == 0 else [CHORDS[2], CHORDS[3], CHORDS[0], CHORDS[1]]):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k - 12), "pad", 0.2))
        for i, c in enumerate([2, 0, 1]):
            notes.append((b * bar + i * bar / 3, bar / 2, midi(ch[c] + 24), "glock", 0.12))
    return render(4 * bar, notes)


# The other tracks of the star map. `bar` is the length of one bar (three beats) in seconds.
# None is quicker than the theme's own 3.33 s: the player thinks here, and quick music hurries.
# None is much longer than half a minute either, as the music changes only when a track ends.
TURNED = [CHORDS[2], CHORDS[3], CHORDS[0], CHORDS[1]]  # as strategy2 has them


def strategy_organ():
    """Track 3, very slow: a theremin sings the theme over an organ; the second time a celesta
    answers it from far off."""
    bar = 3.9
    notes = []
    for b, ch in enumerate(CHORDS + CHORDS):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k), "organ", 0.13))
        notes.append((b * bar, bar * 1.02, midi(ch[0] - 12), "organ", 0.16))
    for b, i, m in theme(CHORDS, 24, 4):
        notes.append(((b + (i + 0.5) / 3) * bar, 1.6, midi(m), "celesta", 0.1))
    buf = render(8 * bar, notes)
    line = [((b + i / 3) * bar, bar / 3, m) for b, i, m in theme(CHORDS + CHORDS, 12)]
    # (The last note of every fourth bar is short: the player breathes.)
    line = [(s, d * (0.7 if k % 12 == 11 else 1), m) for k, (s, d, m) in enumerate(line)]
    return echo(sing(buf, line, 0.3), 0.41, 0.35)


def strategy_brass():
    """Track 5, a slow march of low brass: the theme deep in the trombones, drums under it,
    and horns an octave above the second time."""
    bar = 3.6
    notes = []
    for b, ch in enumerate(CHORDS + TURNED):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k), "shiver", 0.09))
        notes.append((b * bar, bar * 0.95, midi(ch[0] - 12), "brass", 0.17))
        for beat, level in ((0, 0.4), (2, 0.25), (2.5, 0.2)):
            notes.append((b * bar + beat * bar / 3, 0.9, midi(ch[0] - 12), "drum", level))
    for b, i, m in theme(CHORDS + TURNED, 0):
        notes.append(((b + i / 3) * bar, bar / 3 * 0.96, midi(m), "brass", 0.3))
        if b >= 4:
            notes.append(((b + i / 3) * bar, bar / 3 * 0.96, midi(m + 12), "brass", 0.17))
    return echo(render(8 * bar, notes), 0.27, 0.25)


def strategy_celesta():
    """Track 6, a music box: celesta over a running harp."""
    bar = 3.6
    notes = []
    for b, ch in enumerate(TURNED + CHORDS):
        for k in ch[1:]:
            notes.append((b * bar, bar * 1.05, midi(k + 12), "shiver", 0.05))
        notes.append((b * bar, bar, midi(ch[0] - 12), "harp", 0.2))
        for i, m in enumerate([ch[0], ch[1], ch[2], ch[0] + 12, ch[2], ch[1]]):
            notes.append((b * bar + i * bar / 6, 1.2, midi(m), "harp", 0.14))
    for b, i, m in theme(TURNED + CHORDS, 24):
        notes.append(((b + i / 3) * bar, 2.0, midi(m), "celesta", 0.24))
        if b >= 4 and i == 2:  # a grace: the same note again, an octave up
            notes.append(((b + 2.5 / 3) * bar, 1.4, midi(m + 12), "celesta", 0.09))
    return echo(render(8 * bar, notes), 0.32, 0.3)


def strategy_lounge():
    """Track 7, easy going: vibraphone, walking bass and brushes. The vibraphone has the theme
    first, then a theremin takes it over, high up."""
    bar = 3.5
    beat = bar / 3
    chords = CHORDS + TURNED
    notes = []
    for b, ch in enumerate(chords):
        after = chords[(b + 1) % len(chords)][0]
        # Two notes of the chord, and one that leads to the next bar's.
        for i, m in enumerate((ch[0], ch[2], after + (2 if after < ch[2] else -2))):
            notes.append((b * bar + i * beat, beat, midi(m - 12), "pizz", 0.4))
        for at in (1, 2, 2.67):
            notes.append((b * bar + at * beat, 0.3, 0, "brush", 0.07))
        for k in ch:
            notes.append((b * bar + 0.5 * beat, 1.4, midi(k + 12), "vibe", 0.06))
    for b, i, m in theme(chords, 24):
        if b < 4:
            notes.append(((b + i / 3) * bar, 1.5, midi(m), "vibe", 0.22))
    buf = render(len(chords) * bar, notes)
    line = [((b + i / 3) * bar, beat, m) for b, i, m in theme(chords, 24) if b >= 4]
    line = [(s, d * (0.6 if k % 12 == 11 else 1), m) for k, (s, d, m) in enumerate(line)]
    return echo(sing(buf, line, 0.2), 0.35, 0.3)


def strategy_clarinet():
    """Track 4, at a walk: a low clarinet has the theme over plucked strings, and the
    glockenspiel of the first tracks joins in the second time."""
    bar = 3.7
    notes = []
    for b, ch in enumerate(CHORDS + TURNED):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k), "pad", 0.09))
        for i, m in enumerate((ch[0] - 12, ch[1], ch[2], ch[0], ch[2], ch[1])):
            notes.append((b * bar + i * bar / 6, 0.7, midi(m), "pizz", 0.24 if i == 0 else 0.15))
    for b, i, m in theme(CHORDS + TURNED, 12):
        notes.append(((b + i / 3) * bar, bar / 3 * 0.94, midi(m), "clarinet", 0.17))
        if b >= 4:
            notes.append(((b + i / 3) * bar, 1.4, midi(m + 12), "glock", 0.08))
    return echo(render(8 * bar, notes), 0.3, 0.25)


# The star map with an enemy on the radar. The theme is still there, but in pieces, and in the
# chords of `DARK`; under them the bass stays on one note, whatever the chord.
PEDAL = 38


def contacts_clock():
    """A clock, a low D that throbs, and bits of the theme on the celesta, never the whole."""
    bar = 3.6
    notes = []
    for b, ch in enumerate(DARK + DARK):
        for i in range(6):
            notes.append((b * bar + i * bar / 6, 0.12, 1900 if i % 2 == 0 else 1450, "tick", 0.2))
            notes.append((b * bar + i * bar / 6, 0.5, midi(PEDAL), "drum", 0.38 if i % 3 == 0 else 0.2))
        for k in ch:
            notes.append((b * bar, bar * 1.05, midi(k), "shiver", 0.08 + 0.012 * b))
    for b, i, m in theme(DARK + DARK, 24):
        # Two notes of every other bar; the last two bars at last say all three.
        if (b % 2 == 0 and i < 2) or b >= 6:
            notes.append(((b + i / 3) * bar, 1.6, midi(m), "celesta", 0.17))
    notes.append((7 * bar, bar * 0.95, midi(DARK[3][2] + 13), "shiver", 0.06))  # a sour note on top
    return echo(render(8 * bar, notes), 0.4, 0.35)


def contacts_theremin():
    """A heartbeat, and the theme on a theremin that cannot find its key: it slides to each
    note from the one before, and falls away from the last."""
    bar = 3.8
    notes = []
    for b, ch in enumerate(DARK + DARK[2:]):
        for at in (0, 0.3, 1.5, 1.8):
            notes.append((b * bar + at * bar / 3, 0.6, midi(PEDAL - 2), "drum", 0.42 if at in (0, 1.5) else 0.26))
        notes.append((b * bar, bar * 1.05, midi(PEDAL), "shiver", 0.15))
        for k in ch:
            notes.append((b * bar, bar * 1.05, midi(k), "pad", 0.1))
        notes.append((b * bar + bar * 0.83, 0.5, midi(ch[1] + 24), "pizz", 0.08))
    buf = render(6 * bar, notes)
    line = []
    for b, i, m in theme(DARK, 12):
        line.append(((b + i / 3) * bar, bar / 3 * (0.7 if i == 2 and b % 2 else 1), m))
    # Then only the first two notes, a semitone apart from where they should be, and the fall.
    line += [(4 * bar, bar * 0.66, DARK[2][2] + 13), (4.66 * bar, bar * 0.6, DARK[2][0] + 13)]
    line += [(5.5 * bar, bar * 0.1, 62), (5.6 * bar, bar * 0.2, 56)]
    return echo(sing(buf, line, 0.24), 0.45, 0.35)


def contacts_stalker():
    """Something creeps: plucked basses on tiptoe round one note, muted brass with the first
    notes of the theme, brushes, and a swell towards the end."""
    bar = 3.4
    notes = []
    for b, ch in enumerate(DARK + DARK):
        for i, off in enumerate([0, 0, 1, 0, 6, 1]):  # a semitone and a tritone from home
            notes.append((b * bar + i * bar / 6, 0.4, midi(PEDAL + off), "pizz", 0.42 if i % 3 == 0 else 0.3))
            if i % 2:
                notes.append((b * bar + i * bar / 6, 0.25, 0, "brush", 0.05))
        for k in ch[1:]:
            notes.append((b * bar, bar * 1.05, midi(k), "shiver", 0.05 + 0.015 * b))
    for b, i, m in theme(DARK + DARK, 0):
        if b % 2 == 1 or b >= 6:
            notes.append(((b + i / 3) * bar, bar / 3 * (1.4 if i == 2 else 0.8), midi(m), "brass", 0.22))
    for i in range(6):  # the drum swells through the last bar
        notes.append((7 * bar + i * bar / 6, 0.5, midi(PEDAL), "drum", 0.12 + 0.05 * i))
    return echo(render(8 * bar, notes), 0.25, 0.3)


# The visitors' music. No key to be at home in: chords of stacked fourths and tritones that do
# not resolve, and the theremin, which elsewhere only warns, carries the tune.
STRANGE = [[38, 44, 49], [37, 43, 50], [40, 46, 51], [36, 42, 47]]


def strange_cruise(variant):
    """Nobody about: a slow, hollow chord, a far-off glass note, one theremin breath."""
    bar = bars(60)
    notes = []
    for b, ch in enumerate(STRANGE if variant == 0 else STRANGE[::-1]):
        for k in ch:
            notes.append((b * bar, bar * 1.05, midi(k), "pad", 0.2))
        notes.append((b * bar + bar * (0.3 if b % 2 else 0.55), 1.6, midi(ch[1] + 36), "glock", 0.1))
        notes.append((b * bar + bar * 0.8, 1.2, midi(ch[2] + 35), "glock", 0.06))
    sigh = [(1, 73, 0.9), (3, 66, 0.9)] if variant == 0 else [(0, 68, 0.8), (2, 74, 1.1)]
    for b, m, d in sigh:
        notes.append((b * bar, bar * d, midi(m), "theremin", 0.15))
    return render(4 * bar, notes)


def strange_threat(variant):
    """Something is there: a heartbeat under the chord, and two theremins that lean on one
    another a semitone apart."""
    bar = bars(72)
    notes = []
    for b, ch in enumerate(STRANGE):
        for k in ch:
            notes.append((b * bar, bar * 1.05, midi(k), "pad", 0.17))
        for beat in (0, 0.35, 2, 2.35):
            notes.append((b * bar + beat * bar / 4, 0.5, midi(ch[0] - 7), "bass", 0.45))
    line = [68, 74, 73, 67] if variant == 0 else [75, 69, 74, 66]
    for b, m in enumerate(line):
        notes.append((b * bar + bar * 0.05, bar * 0.95, midi(m), "theremin", 0.2))
        notes.append((b * bar + bar * 0.35, bar * 0.6, midi(m - 1), "theremin", 0.11))
    return render(4 * bar, notes)


def strange_battle(variant):
    """The fight: a limping bass in seven-and-one, snare, and the theremins in full cry: a
    wide leaping tune, its answer a tritone below, and a wail over the last bar."""
    bar = bars(138)
    notes = []
    for b in range(8):
        ch = STRANGE[(b // 2 + (2 if variant else 0)) % 4]
        for i, off in enumerate([0, None, 0, 6, None, 0, 11, 6]):
            if off is not None:
                notes.append((b * bar + i * bar / 8, bar / 7, midi(ch[0] - 2 + off), "bass", 0.38))
        for beat in (1, 2.5, 3.5) if b % 4 == 3 else (1, 3):
            notes.append((b * bar + beat * bar / 4, 0.2, 0, "snare", 0.2))
        for k in ch:
            notes.append((b * bar, bar * 1.05, midi(k), "pad", 0.09))
    tune = [(0, 1.5, 74), (1.5, 0.5, 80), (2, 2, 73), (4, 1, 79), (5, 1, 70), (6, 2, 76)]
    if variant:
        tune = [(0, 1, 81), (1, 1, 75), (2, 1.5, 82), (3.5, 0.5, 74), (4, 2, 78), (6, 1, 72), (7, 1, 84)]
    for at, dur, m in tune:
        notes.append((at * bar, dur * bar, midi(m), "theremin", 0.3))
        notes.append((at * bar + bar * 0.25, dur * bar * 0.9, midi(m - 6), "theremin", 0.15))
    return render(8 * bar, notes)


# The pirates' music: a shanty in six-eight time, in D dorian (D minor with a bright B, the
# scale of many sailors' songs). It was written for this game and quotes none. A shanty is sung
# in turns: one man calls, the crew answers. A bar is a list of (eighths, note); the notes of a
# bar add up to six eighths, so a beat is three of them and "long, short" is 2 and 1.
PIRATE_CALL = [
    [(2, 74), (1, 72), (2, 69), (1, 65)], [(2, 67), (1, 71), (3, 74)],
    [(1, 77), (1, 76), (1, 74), (2, 69), (1, 65)], [(2, 67), (1, 72), (3, 64)],
    [(2, 74), (1, 72), (2, 69), (1, 65)], [(2, 67), (1, 71), (2, 74), (1, 76)],
    [(1, 77), (1, 76), (1, 72), (2, 69), (1, 72)], [(2, 74), (1, 69), (3, 74)]]
PIRATE_ANSWER = [
    [(2, 77), (1, 76), (2, 77), (1, 79)], [(2, 76), (1, 72), (3, 67)],
    [(2, 77), (1, 76), (2, 74), (1, 69)], [(2, 72), (1, 71), (3, 69)],
    [(2, 71), (1, 74), (3, 79)], [(1, 77), (1, 76), (1, 74), (3, 69)],
    [(2, 67), (1, 72), (2, 76), (1, 72)], [(3, 74), (2, 74), (1, None)]]
# The chords of both, one a bar, by the name of their root.
TRIADS = {"D": (50, 53, 57), "G": (43, 47, 50), "C": (48, 52, 55), "A": (45, 48, 52), "F": (41, 45, 48)}
CALL_CHORDS, ANSWER_CHORDS = "DGDCDGAD", "FCDAGDCD"


def shanty(tune, bar, first=0, even=False):
    """`tune` as (start s, duration s, note), a bar lasting `bar` seconds, from bar `first` on.

    `even` makes a jig into a reel: the beat keeps its length but is cut in four, not three, so
    "long, short" gets the snap of a dotted note. The tune is the same, the feet are not."""
    at = [0, 1 / 2, 3 / 4, 1] if even else [0, 1 / 3, 2 / 3, 1]
    out = []
    for b, notes in enumerate(tune):
        e = 0
        for length, m in notes:
            start, end = e // 3 + at[e % 3], (e + length) // 3 + at[(e + length) % 3]
            if m is not None:
                out.append(((first + b + start / 2) * bar, (end - start) * bar / 2, m))
            e += length
    return out


def crew(chords, bar, level, even=False):
    """What goes on under the tune: a bass on both beats of the bar (the root, then the fifth)
    and the concertina's left hand between them."""
    off = 1 / 4 if even else 1 / 3  # the last quarter or the last third of a beat
    notes = []
    for b, name in enumerate(chords):
        ch = TRIADS[name]
        low = ch[0] - 12 if ch[0] > 45 else ch[0]
        for beat, m in ((0, low), (0.5, low + 7 if low < 38 else low - 5)):
            notes.append(((b + beat) * bar, bar * 0.4, midi(m), "moog", 0.34 * level))
            for k in ch:
                notes.append(((b + beat + (1 - off) / 2) * bar, bar * off * 0.45, midi(k), "reed", 0.07 * level))
    return notes


def pirate_cruise(variant):
    """Nobody about, and up to no good: the shanty at a sway, over a drone. First the call on
    the concertina, with a theremin far above it; then the answer, theremin and a deep
    concertina in turns. Played one after the other they are the whole tune."""
    bar = 1.9
    chords = ANSWER_CHORDS if variant else CALL_CHORDS
    notes = crew(chords, bar, 0.75)
    for b in range(8):
        for k in (38, 45):  # a hurdy-gurdy's two strings: they never change
            notes.append((b * bar, bar * 1.03, midi(k), "shiver", 0.1))
        notes.append((b * bar, 0.4, 62, "stomp", 0.3))
        if b % 2:
            notes.append(((b + 0.5) * bar, 0.2, 0, "brush", 0.07))
    if variant == 0:
        for s, d, m in shanty(PIRATE_CALL, bar):
            notes.append((s, d * 0.93, midi(m), "reed", 0.34))
        high, level = [(4 * bar, bar, 81), (5 * bar, bar, 79), (6 * bar, bar, 76), (7 * bar, bar * 0.7, 77)], 0.1
    else:
        tune = shanty(PIRATE_ANSWER, bar)
        high = [n for n in tune if int(n[0] / bar + 0.001) % 4 < 2]
        for s, d, m in tune:
            if int(s / bar + 0.001) % 4 >= 2:
                notes.append((s, d * 0.93, midi(m), "reed", 0.3))
                notes.append((s, d * 0.93, midi(m - 12), "reed", 0.18))
        notes.append((7.5 * bar, 0.5, 440, "ray", 0.06))
        level = 0.26
    buf = render(8 * bar, notes)
    # The theremin sings in breaths of two bars, so each group of them is a line of its own.
    for at in (0, 4):
        line = [n for n in high if at <= n[0] / bar + 0.001 < at + 4]
        if line:
            sing(buf, line, level)
    return echo(buf, 0.33, 0.25)


def pirate_threat(variant):
    """A sail on the horizon: the drone swells, boots keep time on the deck, and somebody
    starts the shanty and never gets to its end. The theremin leans on the drone a semitone
    above its fifth."""
    bar = 1.6
    notes = []
    for b in range(8):
        for k in (38, 45, 50):
            notes.append((b * bar, bar * 1.04, midi(k), "shiver", 0.11 + 0.01 * (b % 4)))
        # Stomp, stomp, clap - and then a bar in which the clap does not come.
        for at in (0, 1 / 3, 1 / 2):
            notes.append(((b + at) * bar, 0.4, 58, "stomp", 0.28 if at != 1 / 3 else 0.18))
        if b % 4 != 3:
            notes.append(((b + 5 / 6) * bar, 0.2, 0, "clap", 0.13))
        for i in range(6):
            notes.append(((b + i / 6) * bar, bar / 6, midi(38 if (b % 4 < 3 or i < 3) else 39), "moog",
                          0.2 if i % 3 == 0 else 0.11))
    # The two bars of the tune that everybody knows, low down, then the first one only.
    piece = PIRATE_ANSWER[2:4] if variant else PIRATE_CALL[:2]
    for first, bars_ in ((0, piece), (4, piece[:1]), (6, piece[:1])):
        for s, d, m in shanty(bars_, bar, first):
            voice = "fiddle" if variant else "reed"
            notes.append((s, d * 0.9, midi(m - (0 if variant else 12)), voice, 0.26 if variant else 0.38))
    for b in (5, 7):
        notes.append(((b + 0.5) * bar, 0.5, 330 if b == 5 else 294, "ray", 0.08))
    buf = render(8 * bar, notes)
    for first in (2, 5):
        line = [(first * bar, bar, 70), ((first + 1) * bar, bar * 0.6, 69)]
        if variant:
            line = [(first * bar, bar * 0.5, 75), ((first + 0.5) * bar, bar * 0.5, 74), ((first + 1) * bar, bar * 0.6, 70)]
        sing(buf, line, 0.17)
    return echo(buf, 0.27, 0.22)


def pirate_battle(variant):
    """Boarders! The whole shanty, flat out: first as a jig on fiddle and concertina, then as a
    stamped reel that begins with the answer, the brass shouting along with the crew."""
    bar = 0.94
    even = variant == 1
    tune = PIRATE_ANSWER + PIRATE_CALL if even else PIRATE_CALL + PIRATE_ANSWER
    chords = ANSWER_CHORDS + CALL_CHORDS if even else CALL_CHORDS + ANSWER_CHORDS
    notes = crew(chords, bar, 1.0, even)
    for b in range(16):
        for beat in (0, 0.5):
            notes.append(((b + beat) * bar, 0.3, 66, "stomp", 0.42))
        # In the jig the hands answer the second boot, in the reel both.
        for beat in (0.25, 0.75) if even else (0.5,):
            notes.append(((b + beat) * bar, 0.15, 0, "clap", 0.15))
        if b % 4 == 3:
            notes.append(((b + 0.5) * bar, 0.4, 392 if b % 8 == 3 else 294, "ray", 0.07))
    for s, d, m in shanty(tune, bar, 0, even):
        notes.append((s, d * 0.92, midi(m), "reed", 0.34))
        if d < bar * 0.45:
            notes.append((s, d * 0.92, midi(m), "fiddle", 0.24))
        else:  # the fiddler cannot hold a long note: he shakes it with the one above
            for i, off in enumerate((0, 2 if m in (67, 72, 74, 79) else 1, 0)):
                notes.append((s + i * d / 3, d / 3, midi(m + off), "fiddle", 0.24))
    for b, name in enumerate(chords):
        if b % 2 == 1 and (even or b >= 8):  # Hey!
            for k in TRIADS[name]:
                notes.append(((b + 0.5) * bar, bar * 0.42, midi(k + 12 if k < 50 else k), "blare", 0.1))
    buf = render(16 * bar, notes)
    if not even:  # the theremin flies over the answer
        sing(buf, [((8 + b) * bar, bar * (0.5 if b % 4 == 3 else 1), m)
                   for b, m in enumerate((81, 79, 81, 76, 83, 81, 79, 81))], 0.1)
    return buf


def once(length, notes, line=(), level=0.0, tail=0.0):
    """A cue: `notes`, and `line` on a theremin. Unlike a loop it must not wrap round, so a note
    that does not fit is a mistake. `tail` is how loud an echo it leaves, which has to have
    died away at the end as well, or it would be heard at the start (see `echo`)."""
    for start, dur, *_ in list(notes) + [(s, d + 0.5) for s, d, _ in line]:
        if start + dur > length + 1e-6:
            raise ValueError(f"a note at {start} s runs past the end of the cue")
    # Silence for the echoes to fall into, cut off again below.
    buf = render(length + 1.0, notes)
    if line:
        sing(buf, line, level)
    if tail:
        buf = echo(buf, 0.23, tail)
    return buf[: int(length * RATE)]


def push(buf, drive):
    """Plays `buf` through an amplifier turned up too far: the peaks are squashed (tanh never goes
    beyond 1) and all the rest comes up, so a great blow does not leave what follows it faint."""
    m = max(abs(x) for x in buf)
    return [math.tanh(x / m * drive) for x in buf]


# The cues. They come over music that is already playing, mostly in D minor, so they are in D
# minor too, short, and begin with an edge that cuts through: brass, reeds or a drum.
def cue_arrival_enemy():
    """Enemies: two steps up in the low brass and a swell on the tritone, which wants to go
    somewhere and is not let."""
    notes = [(0.0, 0.3, midi(k), "blare", 0.26) for k in (38, 50, 57)]
    notes += [(0.28, 0.3, midi(k), "blare", 0.26) for k in (41, 53, 60)]
    notes += [(0.56, 1.44, midi(k), "swell", 0.34) for k in (38, 50, 56, 62)]
    notes += [(0.56, 0.5, midi(k), "blare", 0.16) for k in (50, 56)]
    notes += [(t, 0.4, midi(38), "drum", v) for t, v in ((0, 0.5), (0.28, 0.4), (0.56, 0.6), (1.2, 0.25), (1.4, 0.35))]
    return once(2.0, notes)


def cue_arrival_big():
    """Something huge: three steps down, each heavier, and the ground shakes."""
    notes = []
    for at, dur, root in ((0.0, 0.85, 41), (0.75, 0.85, 40), (1.5, 1.5, 39)):
        for k in (root - 12, root, root + 6, root + 12, root + 18):
            notes.append((at, dur, midi(k), "blare", 0.2 if k < root else 0.32))
        notes.append((at, 0.9, midi(root - 5), "drum", 0.5))
    notes += [(1.5, 1.5, midi(k), "swell", 0.24) for k in (38, 50)]  # D against E flat
    notes += [(0.0, 2.9, 0, "noise", 0.07), (1.5, 1.5, 0, "noise", 0.14)]
    return push(once(3.0, notes), 1.7)


def cue_arrival_friend():
    """Help: a fanfare up the chord of F, the major key next door to D minor."""
    notes = []
    for i, m in enumerate((65, 69, 72)):
        notes += [(i * 0.15, 0.17, midi(m), "stab", 0.2), (i * 0.15, 0.25, midi(m), "blare", 0.3)]
    notes += [(0.45, 1.55, midi(k), "blare", v) for k, v in ((53, 0.2), (60, 0.2), (65, 0.2), (69, 0.22), (77, 0.34))]
    notes += [(0.45, 0.3, midi(77), "stab", 0.16), (0.0, 0.4, midi(41), "drum", 0.35), (0.45, 0.8, midi(41), "drum", 0.55)]
    return once(2.0, notes)


def cue_arrival_pirate():
    """Pirates: the first two bars of their shanty, concertina, fiddle and boots."""
    bar = 0.84
    notes = []
    for s, d, m in shanty(PIRATE_CALL[:2], bar):
        notes += [(s, d * 0.95, midi(m), "reed", 0.45), (s, d * 0.95, midi(m - 12), "reed", 0.25),
                  (s, d * 0.95, midi(m), "fiddle", 0.26)]
    for at, v in ((0, 0.6), (0.5, 0.45), (1, 0.6), (1.5, 0.7)):
        notes.append((at * bar, 0.35, 66, "stomp", v))
    notes += [(1.5 * bar, 0.2, 0, "clap", 0.25), (1.5 * bar, 0.5, 440, "ray", 0.1)]
    return once(2.1, notes, tail=0.25)


def cue_arrival_neutral():
    """Something that takes no side and no notice: two theremins a tritone apart, over nothing."""
    notes = [(0.0, 2.9, midi(k), "swell", 0.16) for k in (38, 44, 50)]
    notes += [(t, 0.6, midi(33), "drum", 0.22) for t in (0.0, 1.1, 2.2)]
    line = [(0.0, 0.9, 74), (0.9, 0.7, 80), (1.6, 0.9, 79)]
    return once(3.0, notes, line, 0.5, 0.35)


def cue_kill():
    """One less: a quick leap up a bare fifth (neither major nor minor, so it suits any chord)
    over a thump. Short and plain, because it is heard many times in a battle."""
    notes = [(0.0, 0.1, midi(69), "blare", 0.2), (0.0, 0.12, midi(69), "stab", 0.12)]
    notes += [(0.1, 0.8, midi(k), "blare", v) for k, v in ((62, 0.2), (69, 0.16), (74, 0.26))]
    notes += [(0.1, 0.4, midi(74), "stab", 0.14), (0.1, 0.5, midi(38), "drum", 0.5), (0.0, 0.3, 587, "ray", 0.05)]
    return once(0.95, notes)


def cue_wingman_lost():
    """One of ours: a blow, and a theremin that sinks from a sigh to the D below."""
    notes = [(0.0, 1.0, midi(38), "drum", 0.9), (0.0, 1.0, midi(33), "drum", 0.5), (0.0, 1.2, 0, "noise", 0.12)]
    notes += [(0.0, 0.9, midi(k), "blare", 0.22) for k in (38, 50, 53, 58)]          # B flat over D
    notes += [(0.85, 0.85, midi(k), "blare", 0.13) for k in (43, 50, 55, 58)]         # G minor
    notes += [(1.65, 1.55, midi(k), "blare", 0.16) for k in (38, 50, 53, 57)]         # home, and no comfort
    notes.append((1.65, 0.9, midi(38), "drum", 0.55))
    line = [(0.12, 0.3, 82), (0.42, 0.45, 81), (0.87, 0.4, 77), (1.27, 0.4, 76), (1.67, 1.0, 74)]
    return push(once(3.2, notes, line, 0.42, 0.3), 1.4)


def cue_setback():
    """The end of the second act: a station is gone. The whole orchestra falls, step by step,
    from the blast to a bare D with nothing in the middle of it."""
    notes = [(0.0, 2.5, 0, "noise", 0.34), (0.0, 0.5, 0, "snare", 0.4)]
    steps = ((0.0, 1.1, (38, 50, 53, 57, 69)), (1.0, 0.7, (34, 46, 53, 58, 65)),
             (1.6, 0.9, (31, 43, 50, 58, 64)), (2.4, 2.0, (26, 38, 45, 50, 62)))
    for at, dur, chord in steps:
        for k in chord:
            notes.append((at, dur, midi(k), "blare", 0.36 if k == chord[-1] else 0.16 if k < 40 else 0.24))
        notes.append((at, 1.0, midi(38 if at in (0.0, 2.4) else chord[0] + 7), "drum", 0.6 if at in (0.0, 2.4) else 0.35))
    notes += [(t, 0.6, midi(33), "drum", v) for t, v in ((0.15, 0.4), (2.55, 0.3), (3.3, 0.3))]
    line = [(0.1, 0.9, 81), (1.0, 0.6, 77), (1.6, 0.8, 76), (2.4, 1.2, 74)]
    return push(once(4.4, notes, line, 0.3, 0.3), 2.2)


def victory():
    notes = [(i * 0.18, 0.5 if i < 3 else 1.6, midi(n), "stab", 0.3) for i, n in enumerate([62, 66, 69, 74])]
    notes += [(0.54, 1.6, midi(n), "pad", 0.25) for n in (62, 66, 69)]
    buf = render(2.4, notes)
    return buf[: int(2.3 * RATE)]


def death():
    notes = [(i * 0.25, 0.6, midi(n), "theremin", 0.3) for i, n in enumerate([69, 65, 62, 57])]
    notes.append((0.9, 1.5, 0, "noise", 0.25))
    return render(2.6, notes)


def loudness(buf):
    """How loud `buf` sounds: its mean level (root of the mean square) without the deepest
    notes, which take a lot of level to be heard at all."""
    low, total = 0.0, 0.0
    for x in buf:
        low += (x - low) * 0.075  # about 200 Hz
        total += (x - low) ** 2
    return math.sqrt(total / len(buf))


def write(name, buf, peak=0.8, fade=False, like=None):
    """Writes one WAV, its highest point at `peak` - or lower, if it would sound louder than
    `like`, the `loudness` of a finished track."""
    if fade:  # a stinger ends in silence
        k = int(0.05 * RATE)
        for i in range(k):
            buf[-1 - i] *= i / k
    m = max(1e-9, max(abs(x) for x in buf))
    if like is not None:
        peak = min(peak, like * m / max(1e-9, loudness(buf)))
    data = b"".join(struct.pack("<h", int(round(x / m * peak * 32767))) for x in buf)
    with wave.open(os.path.join(OUT, name + ".wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(data)
    return len(buf) / RATE


def build_all():
    random.seed(1984)
    os.makedirs(OUT, exist_ok=True)
    out = []
    for name, fn in (("cruise", cruise), ("threat", threat), ("battle", battle), ("strategy", strategy),
                     # (After the others, so that their random noise is as it was.)
                     ("strange_cruise", strange_cruise), ("strange_threat", strange_threat)):
        for v in (0, 1):
            out.append((f"{name}{v + 1}", write(f"{name}{v + 1}", fn(v))))
    out.append(("victory", write("victory", victory(), fade=True)))
    out.append(("death", write("death", death(), fade=True)))
    for v in (0, 1):
        out.append((f"strange_battle{v + 1}", write(f"strange_battle{v + 1}", strange_battle(v))))
    # The star map's further tracks: none louder than the quieter of its first two.
    own = [strategy(v) for v in (0, 1)]
    like = min(0.8 * loudness(b) / max(abs(x) for x in b) for b in own)
    for name, fn in (("strategy3", strategy_organ), ("strategy4", strategy_clarinet),
                     ("strategy5", strategy_brass), ("strategy6", strategy_celesta),
                     ("strategy7", strategy_lounge),
                     ("strategy_contacts1", contacts_clock), ("strategy_contacts2", contacts_theremin),
                     ("strategy_contacts3", contacts_stalker)):
        out.append((name, write(name, edges(fn()), like=like)))
    # The pirates, never louder than the first set's calm music. New music goes on here, at the
    # end: whatever drew random numbers earlier would change the noise of all that follows.
    calm = cruise(0)
    like = 0.8 * loudness(calm) / max(abs(x) for x in calm)
    for name, fn in (("cruise", pirate_cruise), ("threat", pirate_threat), ("battle", pirate_battle)):
        for v in (0, 1):
            out.append((f"pirate_{name}{v + 1}", write(f"pirate_{name}{v + 1}", edges(fn(v)), like=like)))
    # The cues: a little above the music, so they may come nearly to full level.
    for fn in (cue_arrival_enemy, cue_arrival_big, cue_arrival_friend, cue_arrival_pirate,
               cue_arrival_neutral, cue_kill,
               cue_wingman_lost, cue_setback):
        out.append((fn.__name__, write(fn.__name__, fn(), peak=0.92, fade=True)))
    return out


if __name__ == "__main__":
    for name, secs in build_all():
        print(f"{name:18s} {secs:5.2f} s")
