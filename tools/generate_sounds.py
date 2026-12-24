#!/usr/bin/env python3
"""Procedurally synthesise every sound effect used by VELEHO 2.0.

No samples or external packs are used: every cue is built from sine/noise
oscillators, envelopes and simple FFT filters, then written as 16-bit mono WAV
under assets/sounds/. Re-run with:

    python3 tools/generate_sounds.py

The cues are deliberately short, dry and distinct so CPU turns can be followed
with the ears alone: papery card sounds, glassy wards, a punchy fireball and a
low funereal gong for eliminations.
"""

from __future__ import annotations

import pathlib
import wave

import numpy as np

SR = 44_100
OUT_DIR = pathlib.Path(__file__).resolve().parent.parent / "assets" / "sounds"


# ---------------------------------------------------------------------------
# Synthesis helpers
# ---------------------------------------------------------------------------
def tgrid(dur: float) -> np.ndarray:
    return np.arange(int(SR * dur), dtype=np.float64) / SR


def rng(seed: int) -> np.random.Generator:
    return np.random.default_rng(seed)


def sine(freq, t, phase: float = 0.0):
    freq = np.asarray(freq, dtype=np.float64)
    if freq.ndim == 0:
        return np.sin(2 * np.pi * freq * t + phase)
    # Frequency sweep: integrate instantaneous frequency.
    dt = np.diff(t, prepend=0.0)
    return np.sin(2 * np.pi * np.cumsum(freq * dt) + phase)


def exp_env(t, attack: float, decay: float, power: float = 1.0):
    """Fast attack, exponential decay envelope."""
    a = np.clip(t / max(attack, 1e-5), 0.0, 1.0)
    d = np.exp(-np.maximum(t - attack, 0.0) / max(decay, 1e-5))
    return (a**power) * d


def adsr(t, a: float, d: float, s: float, r: float, hold: float):
    """Simple attack/decay/sustain/release envelope over the whole buffer."""
    total = t[-1] if len(t) else 0.0
    env = np.zeros_like(t)
    for i, x in enumerate(t):
        if x < a:
            v = x / max(a, 1e-6)
        elif x < a + d:
            v = 1.0 - (1.0 - s) * ((x - a) / max(d, 1e-6))
        elif x < a + d + hold:
            v = s
        elif x < a + d + hold + r:
            v = s * (1.0 - (x - a - d - hold) / max(r, 1e-6))
        else:
            v = 0.0
        env[i] = v
    return env


def lowpass(x: np.ndarray, cutoff: float, order: float = 4.0) -> np.ndarray:
    n = len(x)
    if n == 0:
        return x
    spec = np.fft.rfft(x)
    freq = np.fft.rfftfreq(n, 1.0 / SR)
    gain = 1.0 / np.sqrt(1.0 + (freq / max(cutoff, 1.0)) ** (2.0 * order))
    return np.fft.irfft(spec * gain, n=n)


def highpass(x: np.ndarray, cutoff: float, order: float = 4.0) -> np.ndarray:
    n = len(x)
    if n == 0:
        return x
    spec = np.fft.rfft(x)
    freq = np.fft.rfftfreq(n, 1.0 / SR)
    gain = 1.0 - 1.0 / np.sqrt(1.0 + (freq / max(cutoff, 1.0)) ** (2.0 * order))
    return np.fft.irfft(spec * gain, n=n)


def bandpass(x: np.ndarray, lo: float, hi: float) -> np.ndarray:
    return lowpass(highpass(x, lo, 3.0), hi, 3.0)


def noise(n: int, r: np.random.Generator) -> np.ndarray:
    return r.standard_normal(n)


def mix(buf: np.ndarray, sound: np.ndarray, at: float = 0.0, gain: float = 1.0) -> None:
    """Add `sound` into `buf` starting at `at` seconds (in place)."""
    start = int(round(at * SR))
    if start >= len(buf):
        return
    end = min(len(buf), start + len(sound))
    buf[start:end] += sound[: end - start] * gain


def make(dur: float) -> np.ndarray:
    return np.zeros(int(round(SR * dur)), dtype=np.float64)


def bell(freq: float, dur: float, decay: float = 0.35, bright: float = 0.5, seed: int = 0) -> np.ndarray:
    """Struck bell / chime voice with a few inharmonic partials."""
    t = tgrid(dur)
    r = rng(seed)
    partials = [(1.0, 1.0), (2.0, 0.35), (2.76, 0.2 * bright), (4.07, 0.12 * bright), (5.4, 0.08 * bright)]
    out = np.zeros_like(t)
    for mult, amp in partials:
        detune = 1.0 + (r.random() - 0.5) * 0.002
        out += amp * sine(freq * mult * detune, t, r.random() * 0.2) * np.exp(-t / (decay / (0.7 + 0.3 * mult)))
    attack = np.clip(t / 0.004, 0.0, 1.0)
    return out * attack


def pluck(freq: float, dur: float, decay: float = 0.18, bright: float = 0.6, seed: int = 0) -> np.ndarray:
    t = tgrid(dur)
    r = rng(seed)
    out = np.zeros_like(t)
    for k in range(1, 9):
        if freq * k > 9000:
            break
        amp = (1.0 / k) * (bright ** (k - 1))
        out += amp * sine(freq * k, t, r.random() * 0.1) * np.exp(-t / (decay / (0.6 + 0.25 * k)))
    return out * np.clip(t / 0.003, 0.0, 1.0)


def finalize(x: np.ndarray, peak: float = 0.86, fade_out: float = 0.025) -> np.ndarray:
    """Fade edges, remove DC and normalise to `peak`."""
    x = x - np.mean(x)
    n_fade_in = min(len(x), int(0.002 * SR))
    if n_fade_in > 0:
        x[:n_fade_in] *= np.linspace(0.0, 1.0, n_fade_in)
    n_fade_out = min(len(x), int(fade_out * SR))
    if n_fade_out > 0:
        x[-n_fade_out:] *= np.linspace(1.0, 0.0, n_fade_out) ** 1.5
    m = float(np.max(np.abs(x))) if len(x) else 0.0
    if m > 1e-9:
        x = x / m * peak
    return x


def whoosh(dur: float, lo: float, hi: float, seed: int, peak_at: float = 0.4) -> np.ndarray:
    """Airy filtered-noise whoosh with a smooth rise and fall."""
    n = int(SR * dur)
    t = tgrid(dur)
    r = rng(seed)
    raw = noise(n, r)
    low = bandpass(raw, lo, hi * 0.55)
    high = bandpass(raw, lo * 1.7, hi)
    # Sweep colour from low to high near the peak, then back down.
    pos = t / max(dur, 1e-6)
    shift = np.clip((pos - (peak_at - 0.22)) / 0.4, 0.0, 1.0)
    mixed = low * (1.0 - shift) + high * shift
    env = np.sin(np.pi * np.clip(pos, 0.0, 1.0)) ** 1.4
    return mixed * env


# ---------------------------------------------------------------------------
# Individual cues
# ---------------------------------------------------------------------------
def cue_click() -> np.ndarray:
    b = make(0.09)
    t = tgrid(0.07)
    r = rng(1)
    wood = sine(760, t) * exp_env(t, 0.001, 0.018) + 0.45 * sine(1520, t) * exp_env(t, 0.0005, 0.009)
    tick = highpass(noise(len(t), r), 1800) * exp_env(t, 0.0005, 0.006)
    mix(b, wood, 0.0, 0.8)
    mix(b, tick, 0.0, 0.35)
    return finalize(b, 0.72, 0.02)


def cue_page() -> np.ndarray:
    b = make(0.26)
    r = rng(2)
    n = len(b)
    t = tgrid(0.26)
    raw = bandpass(noise(n, r), 900, 5200)
    flutter = 0.55 + 0.45 * np.sin(2 * np.pi * 23 * t + 0.4) * np.sin(2 * np.pi * 7 * t)
    env = np.sin(np.pi * np.clip(t / 0.26, 0, 1)) ** 0.8
    mix(b, raw * flutter * env, 0.0, 1.0)
    return finalize(b, 0.55, 0.04)


def cue_card_play() -> np.ndarray:
    b = make(0.34)
    r = rng(3)
    mix(b, whoosh(0.22, 500, 6000, 300, 0.35), 0.0, 0.85)
    # Crisp card snap as it lands.
    t = tgrid(0.10)
    snap = bandpass(noise(len(t), r), 1600, 7000) * exp_env(t, 0.0006, 0.013)
    knock = sine(210, t) * exp_env(t, 0.001, 0.028)
    mix(b, snap, 0.16, 0.75)
    mix(b, knock, 0.16, 0.5)
    return finalize(b, 0.72, 0.03)


def cue_draw() -> np.ndarray:
    b = make(0.24)
    n = len(b)
    t = tgrid(0.24)
    raw = bandpass(noise(n, rng(4)), 1400, 6500)
    flutter = 0.35 + 0.65 * np.abs(np.sin(2 * np.pi * 19 * t))
    env = np.sin(np.pi * np.clip(t / 0.24, 0, 1)) ** 0.7
    mix(b, raw * flutter * env, 0.0, 0.8)
    return finalize(b, 0.48, 0.035)


def cue_spell() -> np.ndarray:
    b = make(0.72)
    for i, (freq, at) in enumerate([(523.25, 0.0), (659.25, 0.055), (783.99, 0.11), (1046.5, 0.17)]):
        mix(b, bell(freq, 0.55, decay=0.28, bright=0.8, seed=10 + i), at, 0.42)
    mix(b, whoosh(0.45, 1200, 7000, 11, 0.3), 0.0, 0.22)
    return finalize(b, 0.70, 0.05)


def cue_ward() -> np.ndarray:
    b = make(0.85)
    for i, freq in enumerate([659.25, 830.61, 987.77, 1318.5]):
        mix(b, bell(freq, 0.8, decay=0.45, bright=0.35, seed=20 + i), i * 0.035, 0.34)
    t = tgrid(0.8)
    shimmer = lowpass(noise(len(t), rng(21)), 6000) * (0.5 + 0.5 * np.sin(2 * np.pi * 9 * t)) * np.exp(-t / 0.35)
    mix(b, shimmer, 0.0, 0.12)
    return finalize(b, 0.62, 0.06)


def cue_fireball() -> np.ndarray:
    b = make(1.0)
    r = rng(31)
    mix(b, whoosh(0.46, 180, 5200, 32, 0.55), 0.0, 0.9)
    # Ignition crackle before impact.
    cr_t = tgrid(0.36)
    crackle = np.zeros_like(cr_t)
    for _ in range(26):
        at = r.random() * 0.34
        i = int(at * SR)
        ln = int((0.004 + r.random() * 0.012) * SR)
        seg = noise(ln, r) * np.exp(-np.arange(ln) / (ln * 0.32))
        crackle[i : i + ln] += seg[: len(crackle[i : i + ln])] * (0.4 + 0.6 * r.random())
    mix(b, highpass(crackle, 1500), 0.03, 0.28)
    # Deep impact.
    t = tgrid(0.56)
    sweep = 42 + 120 * np.exp(-t / 0.07)
    boom = sine(sweep, t) * exp_env(t, 0.004, 0.19)
    body = bandpass(noise(len(t), r), 70, 420) * exp_env(t, 0.003, 0.12)
    mix(b, lowpass(boom, 800), 0.36, 0.95)
    mix(b, body, 0.36, 0.65)
    return finalize(b, 0.95, 0.05)


def cue_damage() -> np.ndarray:
    b = make(0.42)
    r = rng(41)
    t = tgrid(0.36)
    sweep = 58 + 65 * np.exp(-t / 0.04)
    thump = sine(sweep, t) * exp_env(t, 0.003, 0.085)
    slap = bandpass(noise(len(t), r), 280, 2400) * exp_env(t, 0.001, 0.03)
    ring = sine(1730, tgrid(0.12)) * exp_env(tgrid(0.12), 0.001, 0.025)
    mix(b, thump, 0.0, 1.0)
    mix(b, slap, 0.0, 0.42)
    mix(b, ring, 0.008, 0.08)
    return finalize(b, 0.86, 0.035)


def cue_heavy() -> np.ndarray:
    b = make(0.78)
    r = rng(51)
    t = tgrid(0.7)
    sweep = 34 + 85 * np.exp(-t / 0.08)
    boom = sine(sweep, t) * exp_env(t, 0.004, 0.21)
    rumble = bandpass(noise(len(t), r), 35, 240) * exp_env(t, 0.01, 0.2)
    mix(b, boom, 0.0, 1.0)
    mix(b, rumble, 0.0, 0.5)
    mix(b, bell(196.0, 0.4, decay=0.16, bright=0.3, seed=52), 0.01, 0.16)
    return finalize(b, 0.94, 0.06)


def cue_eliminate() -> np.ndarray:
    b = make(1.55)
    t = tgrid(1.45)
    # Dark inharmonic gong.
    gong = np.zeros_like(t)
    for freq, amp, dec in [(55.0, 1.0, 0.9), (82.5, 0.55, 0.7), (110.4, 0.42, 0.55), (164.0, 0.3, 0.4), (221.0, 0.18, 0.3)]:
        gong += amp * sine(freq, t, freq * 0.01) * np.exp(-t / dec)
    mix(b, gong * np.clip(t / 0.012, 0, 1), 0.0, 0.9)
    # Descending minor bell tolls.
    for i, (freq, at) in enumerate([(392.0, 0.0), (311.13, 0.22), (261.63, 0.44), (196.0, 0.68)]):
        mix(b, bell(freq, 0.8, decay=0.5, bright=0.3, seed=60 + i), at, 0.26)
    mix(b, whoosh(0.8, 90, 900, 61, 0.25), 0.0, 0.22)
    return finalize(b, 0.92, 0.12)


def cue_guess() -> np.ndarray:
    b = make(0.22)
    mix(b, pluck(659.25, 0.2, decay=0.11, bright=0.75, seed=70), 0.0, 0.85)
    r = rng(71)
    t = tgrid(0.05)
    mix(b, highpass(noise(len(t), r), 2200) * exp_env(t, 0.0005, 0.008), 0.0, 0.2)
    return finalize(b, 0.62, 0.03)


def cue_guess_hit() -> np.ndarray:
    b = make(0.62)
    r = rng(81)
    mix(b, pluck(880.0, 0.18, decay=0.08, bright=0.8, seed=82), 0.0, 0.65)
    # Slash.
    mix(b, whoosh(0.3, 900, 8000, 83, 0.25), 0.03, 0.7)
    t = tgrid(0.4)
    thud = sine(50 + 90 * np.exp(-t / 0.045), t) * exp_env(t, 0.003, 0.11)
    mix(b, thud, 0.16, 0.9)
    # Correct-guess sparkle.
    for i, freq in enumerate([1046.5, 1318.5, 1567.98]):
        mix(b, bell(freq, 0.32, decay=0.16, bright=0.8, seed=84 + i), 0.2 + i * 0.045, 0.28)
    return finalize(b, 0.86, 0.05)


def cue_guess_miss() -> np.ndarray:
    b = make(0.5)
    for i, (freq, at) in enumerate([(440.0, 0.0), (349.23, 0.14), (329.63, 0.26)]):
        mix(b, pluck(freq, 0.3, decay=0.15, bright=0.35, seed=90 + i), at, 0.55)
    t = tgrid(0.4)
    r = rng(95)
    mix(b, lowpass(noise(len(t), r), 500) * np.exp(-t / 0.12), 0.02, 0.1)
    return finalize(b, 0.52, 0.05)


def cue_shuffle() -> np.ndarray:
    b = make(0.58)
    r = rng(101)
    n = len(b)
    t = tgrid(0.58)
    raw = bandpass(noise(n, r), 1100, 6200)
    # Riffle: 12 quick bursts with alternating accents.
    riffle = np.zeros(n)
    for k in range(14):
        at = 0.03 + k * 0.032 + r.random() * 0.008
        env = exp_env(np.maximum(t - at, 0.0), 0.0015, 0.012) * (t >= at)
        riffle += env * (0.5 + 0.5 * (k % 3 == 0))
    mix(b, raw * riffle, 0.0, 0.8)
    mix(b, whoosh(0.3, 400, 4000, 102, 0.4), 0.28, 0.28)
    return finalize(b, 0.58, 0.05)


def cue_turn_start() -> np.ndarray:
    b = make(0.52)
    mix(b, bell(196.0, 0.5, decay=0.3, bright=0.25, seed=110), 0.0, 0.55)
    mix(b, bell(293.66, 0.45, decay=0.26, bright=0.3, seed=111), 0.07, 0.38)
    return finalize(b, 0.52, 0.06)


def cue_your_turn() -> np.ndarray:
    b = make(0.82)
    for i, (freq, at) in enumerate([(523.25, 0.0), (659.25, 0.075), (783.99, 0.15), (1046.5, 0.225)]):
        mix(b, bell(freq, 0.6, decay=0.3, bright=0.45, seed=120 + i), at, 0.42)
    return finalize(b, 0.62, 0.08)


def cue_victory() -> np.ndarray:
    b = make(1.9)
    notes = [523.25, 659.25, 783.99, 1046.5, 1318.5, 1567.98]
    for i, freq in enumerate(notes):
        mix(b, bell(freq, 1.0, decay=0.42, bright=0.55, seed=130 + i), i * 0.11, 0.38)
    # Final warm chord.
    for i, freq in enumerate([523.25, 659.25, 783.99, 1046.5]):
        mix(b, bell(freq, 1.2, decay=0.65, bright=0.35, seed=140 + i), 0.72, 0.26)
    return finalize(b, 0.78, 0.15)


def cue_defeat() -> np.ndarray:
    b = make(1.8)
    t = tgrid(1.7)
    gong = np.zeros_like(t)
    for freq, amp, dec in [(49.0, 1.0, 1.0), (73.4, 0.5, 0.8), (98.0, 0.35, 0.6), (146.8, 0.2, 0.45)]:
        gong += amp * sine(freq, t) * np.exp(-t / dec)
    mix(b, gong * np.clip(t / 0.02, 0, 1), 0.0, 0.75)
    for i, (freq, at) in enumerate([(392.0, 0.0), (329.63, 0.22), (261.63, 0.44), (196.0, 0.68)]):
        mix(b, bell(freq, 0.9, decay=0.5, bright=0.25, seed=150 + i), at, 0.3)
    return finalize(b, 0.74, 0.15)


def cue_deny() -> np.ndarray:
    b = make(0.22)
    for at, freq in [(0.0, 155.56), (0.085, 138.59)]:
        t = tgrid(0.075)
        # Soft square-ish buzz.
        wave_ = np.tanh(3.5 * sine(freq, t)) * exp_env(t, 0.004, 0.04)
        mix(b, lowpass(wave_, 1100), at, 0.6)
    return finalize(b, 0.5, 0.03)


def cue_joker() -> np.ndarray:
    b = make(0.95)
    notes = [659.25, 783.99, 987.77, 1318.5, 1760.0, 2217.46]
    for i, freq in enumerate(notes):
        at = i * 0.065
        t = tgrid(0.3)
        # Slight upward pitch bend on each sparkle.
        sweep = freq * (1.0 + 0.018 * np.sin(np.pi * np.clip(t / 0.22, 0, 1)))
        tone = sine(sweep, t) * exp_env(t, 0.004, 0.075)
        mix(b, tone, at, 0.42 * (1.0 - i * 0.06))
        mix(b, bell(freq * 2.0, 0.28, decay=0.12, bright=0.9, seed=160 + i), at, 0.15)
    # Magical twinkle tail.
    r = rng(170)
    for _ in range(22):
        at = 0.15 + r.random() * 0.55
        freq = 1800 + r.random() * 4200
        t = tgrid(0.05)
        mix(b, sine(freq, t) * exp_env(t, 0.001, 0.012 + r.random() * 0.01), at, 0.05 + 0.05 * r.random())
    mix(b, whoosh(0.45, 1500, 9000, 171, 0.35), 0.0, 0.25)
    return finalize(b, 0.64, 0.1)


def cue_swap() -> np.ndarray:
    b = make(0.44)
    mix(b, whoosh(0.24, 350, 4600, 181, 0.5), 0.0, 0.75)
    mix(b, whoosh(0.24, 520, 5600, 182, 0.5), 0.17, 0.7)
    r = rng(183)
    t = tgrid(0.06)
    mix(b, bandpass(noise(len(t), r), 1600, 7000) * exp_env(t, 0.001, 0.012), 0.2, 0.22)
    return finalize(b, 0.6, 0.05)


def cue_peek() -> np.ndarray:
    b = make(0.8)
    mix(b, bell(880.0, 0.75, decay=0.38, bright=0.25, seed=190), 0.0, 0.42)
    mix(b, bell(1174.66, 0.7, decay=0.34, bright=0.2, seed=191), 0.1, 0.3)
    mix(b, bell(1760.0, 0.55, decay=0.25, bright=0.3, seed=192), 0.19, 0.14)
    # Breathy secretive swell.
    t = tgrid(0.65)
    air = bandpass(noise(len(t), rng(193)), 2400, 7000) * np.sin(np.pi * np.clip(t / 0.65, 0, 1)) ** 1.3
    mix(b, air, 0.02, 0.1)
    return finalize(b, 0.58, 0.08)


CUES = {
    "click": cue_click,
    "page": cue_page,
    "card_play": cue_card_play,
    "draw": cue_draw,
    "spell": cue_spell,
    "ward": cue_ward,
    "fireball": cue_fireball,
    "damage": cue_damage,
    "heavy": cue_heavy,
    "eliminate": cue_eliminate,
    "guess": cue_guess,
    "guess_hit": cue_guess_hit,
    "guess_miss": cue_guess_miss,
    "shuffle": cue_shuffle,
    "turn_start": cue_turn_start,
    "your_turn": cue_your_turn,
    "victory": cue_victory,
    "defeat": cue_defeat,
    "deny": cue_deny,
    "joker": cue_joker,
    "swap": cue_swap,
    "peek": cue_peek,
}


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    total_bytes = 0
    for name, fn in CUES.items():
        samples = fn()
        pcm = np.clip(samples, -1.0, 1.0)
        # Gentle fade edges already applied by finalize inside each cue; guard anyway.
        pcm16 = np.round(pcm * 32767.0).astype("<i2")
        path = OUT_DIR / f"{name}.wav"
        with wave.open(str(path), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes(pcm16.tobytes())
        total_bytes += pcm16.nbytes
        rms = float(np.sqrt(np.mean((pcm16 / 32768.0) ** 2)))
        print(f"  {name:<12} {len(pcm16) / SR:5.2f}s  peak {np.max(np.abs(pcm16)) / 32767:.2f}  rms {rms:.3f}")
    print(f"Wrote {len(CUES)} sound effects ({total_bytes / 1024:.0f} KiB) to {OUT_DIR}")


if __name__ == "__main__":
    main()
