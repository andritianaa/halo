#!/usr/bin/env python3
"""Writes the two sounds of Assets/Sounds and the click of the search (needs ffmpeg). They are sums of fading sines, nothing is sampled."""

import math
import random
import struct
import subprocess
import wave
from pathlib import Path

RATE = 44100
FOLDER = Path(__file__).resolve().parents[2] / "Assets/Sounds"
# Name: frames, peak, attack in seconds, noise of the tap, (frequency, level, fade in seconds)...
SOUNDS = {
    "bong-ui-sound": (5289, 0.85, 0.0012, 0.0, [(238, 1.0, 0.0135), (476, 0.22, 0.009), (655, 0.12, 0.007), (120, 0.18, 0.015)]),
    "glass-tap-01-ui-sound": (8926, 0.98, 0.0002, 0.35, [(2010, 1.0, 0.013), (2032, 0.45, 0.026), (5480, 0.40, 0.006), (9150, 0.18, 0.003)]),
}
CLICK = (14800, 0.6, 0.0004, 0.35, [(1320, 1.0, 0.0018), (2640, 0.35, 0.001), (420, 0.35, 0.003)])


def samples(frames, peak, attack, noise, partials):
    dice = random.Random(1)
    sound = []
    for frame in range(frames):
        t = frame / RATE
        value = sum(level * math.exp(-t / fade) * math.sin(2 * math.pi * pitch * t) for pitch, level, fade in partials)
        value += noise * math.exp(-t / 0.0008) * dice.uniform(-1, 1)
        sound.append(value * min(1.0, t / attack) * min(1.0, (frames - frame) / 400))
    loudest = max(map(abs, sound))
    return [round(value / loudest * peak * 32767) for value in sound]


def write(path, settings):
    data = samples(*settings)
    with wave.open(str(path), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(struct.pack(f"<{len(data)}h", *data))


for name, settings in SOUNDS.items():
    write(FOLDER / f"{name}.wav", settings)
click = FOLDER / "click.wav"
write(click, CLICK)
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", click, "-ar", "48000", "-ac", "2", "-c:a", "aac", "-b:a", "192k", "-map_metadata", "-1", FOLDER.parent / "SPL_CLICK_SFX.m4a"], check=True)
click.unlink()
