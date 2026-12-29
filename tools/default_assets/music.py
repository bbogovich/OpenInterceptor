#!/usr/bin/env python3
"""Synthesises the default campaign's interactive music (Stage 6.4).

Most states have two segments, each a seamless loop of four bars; the star map has more and
longer ones. With two stingers they are - all written to resources/default/music/ as 16 kHz mono WAVs:

* cruise   - a calm saw-pad progression with a soft vibraphone arpeggio
* threat   - the same chords darkened, a pulsing bass and a theremin glide (the pulp
             serial's warning sound)
* battle   - faster, a driving bass ostinato, snare and brassy square stabs
* strategy - slow pads and a glockenspiel figure for the star map: the theme. Tracks 3 to 8
             play the same theme at other speeds on other instruments, two of them led by a
             theremin (THEME, below)
* strategy_contacts - the theme in its darkened chords, over a bass that never moves: the
             star map with an enemy on the radar
* strange_* - the same first three for battles with the visitors: unresolved chords, a
             heartbeat, and theremins that lead instead of warning
* victory  - a rising major fanfare; death - a falling minor figure into noise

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


# The star map's other instruments: what each sounds like at phase `p` (in turns), `t` seconds
# after it is struck or blown, its dying away included.
EXTRA = {
    # An electric organ: four drawbars and a slow tremulant.
    "organ": lambda p, t: (math.sin(TAU * p) + 0.5 * math.sin(TAU * 2 * p) + 0.3 * math.sin(TAU * 3 * p)
                           + 0.15 * math.sin(TAU * 4 * p)) * 0.5 * (1 + 0.15 * math.sin(TAU * 5.5 * t))
    * min(1.0, t / 0.08),
    # Wooden bars: a hard knock three times as high, gone at once.
    "xylo": lambda p, t: (math.sin(TAU * p) + 0.5 * math.sin(TAU * 3 * p) * math.exp(-t / 0.03))
    * math.exp(-t / 0.13) * min(1.0, t / 0.002),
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
}
# Bowed and blown ones, made of two saws: (attack s, release s, brightness 0 to 1). The brass
# is trombones and horns; `shiver` is strings trembling on one note.
SUNG = {"brass": (0.09, 0.18, 0.16), "shiver": (0.5, 0.5, 0.1)}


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


def strategy_xylophone():
    """Track 4, a brisk waltz: xylophone, plucked bass and brushes. The second half breaks the
    theme up into running notes."""
    bar = 1.32
    beat = bar / 3
    notes = []
    for b, ch in enumerate((CHORDS + TURNED) * 2):
        notes.append((b * bar, 0.8, midi(ch[0] - 12), "pizz", 0.42))
        for i in (1, 2):
            for k in ch[1:]:
                notes.append((b * bar + i * beat, 0.4, midi(k), "pizz", 0.13))
            notes.append((b * bar + i * beat, 0.3, 0, "brush", 0.09))
        if b % 4 == 3:
            notes.append((b * bar + 2.5 * beat, 0.3, 0, "brush", 0.07))
        for i, c in enumerate(THEME):
            m = ch[c] + 24
            notes.append((b * bar + i * beat, 0.6, midi(m), "xylo", 0.3))
            if b >= 8:  # the next note of the chord in between
                notes.append((b * bar + (i + 0.5) * beat, 0.5, midi(ch[(c + 1) % 3] + 24), "xylo", 0.16))
    return echo(render(16 * bar, notes), 0.17, 0.2)


def strategy_brass():
    """Track 5, a slow march of low brass: the theme deep in the trombones, drums under it,
    and horns an octave above the second time."""
    bar = 3.2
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
    bar = 2.55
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
    bar = 2.1
    beat = bar / 3
    chords = CHORDS + CHORDS + TURNED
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
    """Track 8, at a walk: a low clarinet has the theme over plucked strings, and the
    glockenspiel of the first tracks joins in the second time."""
    bar = 2.85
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
    bar = 2.4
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
    bar = 2.9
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
    bar = 2.0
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
    for i in range(6):  # the drum hurries through the last bar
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
    for name, fn in (("strategy3", strategy_organ), ("strategy4", strategy_xylophone),
                     ("strategy5", strategy_brass), ("strategy6", strategy_celesta),
                     ("strategy7", strategy_lounge), ("strategy8", strategy_clarinet),
                     ("strategy_contacts1", contacts_clock), ("strategy_contacts2", contacts_theremin),
                     ("strategy_contacts3", contacts_stalker)):
        out.append((name, write(name, edges(fn()), like=like)))
    return out


if __name__ == "__main__":
    for name, secs in build_all():
        print(f"{name:18s} {secs:5.2f} s")
