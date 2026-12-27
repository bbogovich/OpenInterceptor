#!/usr/bin/env python3
"""Synthesises the default campaign's interactive music (Stage 6.4).

Four states, two segments each, every segment a seamless loop of four bars, plus two
stingers - all written to resources/default/music/ as 16 kHz mono WAVs:

* cruise   - a calm saw-pad progression with a soft vibraphone arpeggio
* threat   - the same chords darkened, a pulsing bass and a theremin glide (the pulp
             serial's warning sound)
* battle   - faster, a driving bass ostinato, snare and brassy square stabs
* strategy - slow pads and a glockenspiel figure for the star map
* strange_* - the same first three for battles with the visitors: unresolved chords, a
             heartbeat, and theremins that lead instead of warning
* victory  - a rising major fanfare; death - a falling minor figure into noise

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
            else:
                continue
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


def strategy(variant):
    bar = bars(72)
    notes = []
    for b, ch in enumerate(CHORDS if variant == 0 else [CHORDS[2], CHORDS[3], CHORDS[0], CHORDS[1]]):
        for k in ch:
            notes.append((b * bar, bar * 1.02, midi(k - 12), "pad", 0.2))
        for i, c in enumerate([2, 0, 1]):
            notes.append((b * bar + i * bar / 3, bar / 2, midi(ch[c] + 24), "glock", 0.12))
    return render(4 * bar, notes)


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


def write(name, buf, peak=0.8, fade=False):
    if fade:  # a stinger ends in silence
        k = int(0.05 * RATE)
        for i in range(k):
            buf[-1 - i] *= i / k
    m = max(1e-9, max(abs(x) for x in buf))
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
    return out


if __name__ == "__main__":
    for name, secs in build_all():
        print(f"{name:10s} {secs:5.2f} s")
