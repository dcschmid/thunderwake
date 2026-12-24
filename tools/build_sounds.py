"""Makes every sound of the game from noise and sine waves. Nothing is recorded or taken from elsewhere.

    python3 tools/build_sounds.py

Writes assets/sounds/*.wav (44.1 kHz, mono, 16 bit). Every noise has a fixed seed, so nothing changes by
itself. After a change of a length, `src/sound.rs` has to know it; a test compares the two.
"""
import math
import pathlib
import random
import struct
import wave

RATE = 44100
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "sounds"


def sound(seconds, wave_at):
    return [wave_at(i / RATE) for i in range(int(seconds * RATE))]


def noise(seconds, seed, start, end):
    """Noise without what lies above a frequency that glides from `start` to `end` Hz."""
    rng = random.Random(seed)
    count = int(seconds * RATE)
    low = lower = 0.0
    out = []
    for i in range(count):
        cut = start * (end / start) ** (i / count)
        share = 1.0 - math.exp(-2.0 * math.pi * cut / RATE)
        # Twice, or too much of the hiss would remain.
        low += share * (rng.uniform(-1.0, 1.0) - low)
        lower += share * (low - lower)
        # What is taken away makes it quieter; this brings it back.
        out.append(lower * math.sqrt(RATE / (2.0 * cut)))
    return out


def glide(seconds, start, end):
    """A sine whose pitch glides from `start` to `end` Hz."""
    count = int(seconds * RATE)
    phase, out = 0.0, []
    for i in range(count):
        phase += 2.0 * math.pi * start * (end / start) ** (i / count) / RATE
        out.append(math.sin(phase))
    return out


def fade(samples, per_second, attack=0.001):
    """Rises within `attack` seconds and dies away."""
    return [
        s * min(1.0, i / RATE / attack) * math.exp(-per_second * i / RATE)
        for i, s in enumerate(samples)
    ]


def mix(*parts):
    """Adds (level, samples) pairs. The first one is the longest."""
    out = [0.0] * len(parts[0][1])
    for level, samples in parts:
        for i, s in enumerate(samples):
            out[i] += level * s
    return out


def metal(seconds, pitches, per_second):
    return fade(
        sound(seconds, lambda t: sum(math.sin(2.0 * math.pi * p * t) for p in pitches) / len(pitches)),
        per_second,
    )


def beeps(notes, length, gap, edge):
    """Short tones one after the other. A higher `edge` sounds sharper."""
    out = []
    for pitch in notes:
        for i in range(int(length * RATE)):
            t = i / RATE
            soft = min(1.0, t / 0.006, (length - t) / 0.012)
            out.append(soft * math.tanh(edge * math.sin(2.0 * math.pi * pitch * t)) / math.tanh(edge))
        out += [0.0] * int(gap * RATE)
    return out


SOUNDS = {
    # The own cannon: short and dry, because it repeats seven times a second.
    "cannon": lambda: mix(
        (1.0, fade(noise(0.20, 1, 3800, 700), 32)),
        (0.9, fade(glide(0.20, 150, 55), 26)),
    ),
    # The cannon of an enemy: duller, with a second knock behind it.
    "enemy_cannon": lambda: mix(
        (0.9, fade(noise(0.26, 2, 1100, 250), 20)),
        (0.8, fade(glide(0.26, 95, 45), 18)),
        (0.35, [0.0] * int(0.07 * RATE) + fade(noise(0.19, 3, 700, 200), 22)),
    ),
    "launch": lambda: mix(
        (1.0, fade(noise(1.30, 4, 900, 4200), 2.6, 0.05)),
        (0.8, fade(noise(1.30, 5, 500, 120), 3.2, 0.02)),
    ),
    # Four small pops and a hiss that dies away.
    "flares": lambda: mix(
        (0.7, fade(noise(0.80, 11, 5200, 1500), 4.5, 0.01)),
        *((0.9, [0.0] * int(at * RATE) + fade(noise(0.10, 12 + i, 1400, 300), 45))
          for i, at in enumerate((0.0, 0.08, 0.17, 0.27))),
    ),
    # A missile is coming: higher and faster than the warning, and all on one note.
    "incoming": lambda: beeps((1174.7,) * 4, 0.07, 0.04, 3.0),
    # Rising and clear: something good.
    "locked": lambda: beeps((1318.5, 1760.0), 0.09, 0.02, 0.5),
    # Falling: it is gone.
    "lock_lost": lambda: beeps((880.0, 587.3), 0.09, 0.02, 0.5),
    # A small tick of metal, far away.
    "hit": lambda: mix(
        (1.0, metal(0.14, (2093, 3322, 4699), 38)),
        (0.5, fade(noise(0.14, 6, 6000, 2000), 70)),
    ),
    # The own aircraft: a dull knock and rattling metal.
    "damage": lambda: mix(
        (1.0, fade(glide(0.45, 120, 48), 11)),
        (0.8, fade(noise(0.45, 7, 1700, 300), 14)),
        (0.5, metal(0.45, (417, 689, 1131, 1787), 12)),
    ),
    # Low and rough, so nobody takes it for the lock.
    "warning": lambda: beeps((740.0, 554.4, 740.0, 554.4), 0.11, 0.03, 3.0),
    "impact": lambda: mix(
        (1.0, fade(noise(0.90, 8, 1500, 130), 5.5)),
        (0.9, fade(glide(0.90, 85, 32), 5.0)),
    ),
    "explosion": lambda: mix(
        (1.0, fade(noise(2.20, 9, 2200, 90), 2.3)),
        (0.9, fade(glide(2.20, 70, 26), 2.0)),
        (0.4, fade(noise(2.20, 10, 260, 120), 1.6, 0.15)),
    ),
}


def write(name, samples):
    # Nothing may end with a click.
    tail = int(0.012 * RATE)
    for i in range(tail):
        samples[-1 - i] *= i / tail
    peak = max(abs(s) for s in samples)
    data = b"".join(struct.pack("<h", round(s / peak * 0.8 * 32767)) for s in samples)
    with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(data)
    print(f"{name:13} {len(samples) / RATE:.2f} s  {len(data) // 1024} KiB")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, make in SOUNDS.items():
        write(name, make())
