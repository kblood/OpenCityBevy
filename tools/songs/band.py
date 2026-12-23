"""The instruments of our own songs: tones, noise, plucked strings and drums made with numpy. No recording and no model."""
import functools
import re

import numpy as np
from scipy import signal

SR = 44100
TAU = 2 * np.pi
NOTE = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}
KINDS = {
    '': (0, 4, 7), 'm': (0, 3, 7), '5': (0, 7, 12), '7': (0, 4, 7, 10), 'm7': (0, 3, 7, 10), 'maj7': (0, 4, 7, 11), '6': (0, 4, 7, 9),
    'm9': (0, 3, 7, 10, 14), 'maj9': (0, 4, 7, 11, 14), '9': (0, 4, 7, 10, 14), '13': (0, 4, 10, 14, 21), '7b9': (0, 4, 7, 10, 13),
    'sus2': (0, 2, 7), 'sus4': (0, 5, 7), 'add9': (0, 4, 7, 14), 'm6': (0, 3, 7, 9),
}


def midi(name):
    """`C#5` or `Bb3`; 60 is C4."""
    letter, sign, octave = re.fullmatch(r'([A-G])([#b]?)(-?\d)', name).groups()
    return NOTE[letter] + {'#': 1, 'b': -1, '': 0}[sign] + 12 * (int(octave) + 1)


def chord(name, low=48):
    """The notes of a chord, its root the first one from `low` up."""
    letter, kind = re.fullmatch(r'([A-G][#b]?)(.*)', name).groups()
    root = low + (midi(letter + '0') - low) % 12
    return [root + step for step in KINDS[kind]]


def close(notes, low, high):
    """The same chord folded into a range, so that one follows the other without a leap."""
    return sorted({low + (n - low) % 12 if not low <= n < high else n for n in notes})


def hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def times(seconds):
    return np.arange(int(seconds * SR)) / SR


def envelope(n, attack, release, decay=None, hold=1.0):
    """Up, down towards `hold` with the time constant `decay`, and out over the last `release` seconds."""
    t = np.arange(n) / SR
    e = np.minimum(1, t / max(attack, 1e-4))
    if decay:
        e = e * (hold + (1 - hold) * np.exp(-np.maximum(0, t - attack) / decay))
    return e * np.clip((n / SR - t) / max(release, 1e-4), 0, 1)


def lowpass(x, cutoff, order=2):
    return signal.sosfilt(signal.butter(order, min(cutoff, SR * .45), 'low', fs=SR, output='sos'), x, axis=0)


def highpass(x, cutoff, order=2):
    return signal.sosfilt(signal.butter(order, cutoff, 'high', fs=SR, output='sos'), x, axis=0)


def bandpass(x, low, high, order=2):
    return signal.sosfilt(signal.butter(order, [low, high], 'band', fs=SR, output='sos'), x, axis=0)


def sweep(x, cutoff):
    """A low-pass whose cutoff moves: between five fixed ones."""
    steps = np.geomspace(150, 12000, 6)
    at = np.clip(np.interp(np.log(cutoff), np.log(steps), np.arange(6)), 0, 4.999)
    low, part = at.astype(int), at % 1
    out = np.zeros_like(x)
    for i, step in enumerate(steps):
        weight = np.where(low == i, 1 - part, 0) + np.where(low + 1 == i, part, 0)
        if weight.any():
            out += lowpass(x, step) * weight
    return out


def _blep(phase, step):
    out = np.zeros_like(phase)
    a = phase < step
    t = phase[a] / step
    out[a] = t + t - t * t - 1
    b = phase > 1 - step
    t = (phase[b] - 1) / step
    out[b] = t * t + t + t + 1
    return out


def saw(freq, n, start=0.0):
    step = freq / SR
    phase = (start + np.arange(n) * step) % 1
    return 2 * phase - 1 - _blep(phase, step)


def pulse(freq, n, width=.5, start=0.0):
    return (saw(freq, n, start) - saw(freq, n, start + width)) * .8


def sine(freq, n, vibrato=0.0, rate=5.2):
    t = np.arange(n) / SR
    bend = vibrato * np.clip(t / .5 - .4, 0, 1) * np.sin(TAU * rate * t)
    return np.sin(TAU * np.cumsum(freq * 2 ** (bend / 12)) / SR)


def wide(left, right):
    return np.stack([left, right], 1)


# ---- instruments: note, seconds, dice -> mono or stereo ------------------------------------------------------------------

def strings(note, seconds, dice, bright=2500.0, attack=.35, release=.7, voices=6, spread=.12):
    n = int((seconds + release) * SR)
    sides = [np.zeros(n), np.zeros(n)]
    for i in range(voices):
        off = spread * (i / (voices - 1) * 2 - 1) + .02 * dice.standard_normal()
        sides[i % 2] += saw(hz(note + off), n, dice.random())
    x = lowpass(wide(*sides) / voices, bright)
    return x * envelope(n, attack, release)[:, None]


def lead(note, seconds, dice, bright=3500.0, kind='saw'):
    n = int((seconds + .12) * SR)
    t = np.arange(n) / SR
    bend = .18 * np.clip(t / .4 - .5, 0, 1) * np.sin(TAU * 5.4 * t) - .5 * np.exp(-t / .018)
    out = 0
    for off, much in ((-.07, 1), (.07, 1), (-12, .5)):
        phase = np.cumsum(hz(note + off) * 2 ** (bend / 12)) / SR % 1
        step = hz(note + off) / SR
        wave = 2 * phase - 1 - _blep(phase, step)
        if kind == 'square':
            other = (phase + .5) % 1
            wave = (wave - (2 * other - 1 - _blep(other, step))) * .7
        out = out + much * wave
    return sweep(out * .4, bright * (.35 + .65 * np.exp(-t / .5))) * envelope(n, .008, .1, .5, .7)


def pluck(note, seconds, dice, bright=5000.0, decay=.18):
    n = int((seconds + .25) * SR)
    t = np.arange(n) / SR
    x = saw(hz(note), n, dice.random()) + saw(hz(note + .09), n, dice.random()) + .6 * pulse(hz(note - 12), n, .5, dice.random())
    return sweep(x * .35, 250 + bright * np.exp(-t / (decay * .6))) * envelope(n, .003, .06, decay, .08)


def synth_bass(note, seconds, dice, bright=1400.0):
    n = int((seconds + .03) * SR)
    t = np.arange(n) / SR
    x = .7 * saw(hz(note), n) + .5 * pulse(hz(note + .05), n, .5) + .7 * np.sin(TAU * hz(note) * t)
    return np.tanh(sweep(x, 180 + bright * np.exp(-t / .12)) * 1.1) * envelope(n, .004, .03, .3, .7)


def sub_bass(note, seconds, dice):
    n = int((seconds + .04) * SR)
    x = sine(hz(note), n) + .18 * sine(2 * hz(note), n) + .06 * sine(3 * hz(note), n)
    return np.tanh(x * 1.3) * envelope(n, .006, .05, .6, .7)


@functools.lru_cache(maxsize=900)
def _string(note, seconds, sharp, ring, seed):
    """A plucked string: noise that goes round a delay and gets duller."""
    freq = hz(note)
    period = max(8, int(SR / freq - .5))
    n = int(seconds * SR * (SR / freq) / (period + .5)) + period + 8
    dice = np.random.default_rng(seed)
    burst = np.zeros(n)
    burst[:period] = dice.uniform(-1, 1, period)
    burst = lowpass(burst, sharp, 1)
    # Plucked near the bridge: a comb takes some of the harmonics away.
    at = max(1, int(period * .19))
    burst[at:] -= .7 * burst[:-at].copy()
    keep = ring ** (1 / freq * 10)
    a = np.zeros(period + 2)
    a[0], a[period], a[period + 1] = 1, -.5 * keep, -.5 * keep
    x = signal.lfilter([1], a, burst)
    # A whole number of samples is out of tune: play it at the right speed.
    rate = freq * (period + .5) / SR
    want = int(seconds * SR)
    x = np.interp(np.arange(want) * rate, np.arange(n), x)
    x = highpass(x, 60)
    return x / (np.abs(x).max() + 1e-9)


def string(note, seconds, dice, sharp=3500.0, ring=.86, tail=.35):
    x = _string(round(note, 2), round(seconds + tail, 2), sharp, ring, int(dice.integers(3)))
    return x * envelope(len(x), .001, tail * .8)


def bass_guitar(note, seconds, dice):
    x = string(note, seconds, dice, 900.0, .9, .06)
    return np.tanh(1.8 * lowpass(x, 1100) + .5 * sine(hz(note), len(x)) * envelope(len(x), .005, .05, .5, .5))


def electric_piano(note, seconds, dice, hard=.5):
    n = int((seconds + .4) * SR)
    t = np.arange(n) / SR
    f = hz(note)
    bark = (.5 + 1.6 * hard) * np.exp(-t / .5) * min(1, 300 / f + .3)
    x = np.sin(TAU * f * t + bark * np.sin(TAU * f * t)) + .16 * np.exp(-t / .09) * np.sin(TAU * f * 7 * t)
    shake = .22 * np.sin(TAU * 4.3 * t + dice.random() * .3)
    x = x * envelope(n, .003, .35, 1.1, .12) * .5
    return wide(x * (1 + shake), x * (1 - shake))


def piano(note, seconds, dice, soft=.6):
    n = int((seconds + .8) * SR)
    t = np.arange(n) / SR
    f = hz(note)
    x = np.zeros(n)
    for h in range(1, 13):
        g = f * h * np.sqrt(1 + .0004 * h * h)
        if g > 9000:
            break
        long = 2.6 * (220 / f) ** .5 / h ** .7
        for off in (-.25, .3):
            x += np.sin(TAU * (g + off * h * .3) * t + dice.random() * TAU) * np.exp(-t / long) / h ** (1 + soft)
    knock = lowpass(dice.standard_normal(n), 700) * np.exp(-t / .012) * .25
    x = (x * .4 + knock) * envelope(n, .004, .6)
    side = np.clip((note - 60) / 60, -.3, .3)
    return wide(x * (1 - side), x * (1 + side))


def bell(note, seconds, dice):
    n = int((seconds + 2.5) * SR)
    t = np.arange(n) / SR
    f = hz(note)
    x = sum(np.sin(TAU * f * r * t) * np.exp(-t / d) * a for r, d, a in ((1, 1.6, 1), (2.76, .7, .35), (5.4, .3, .15), (.5, 2, .2)))
    return x * envelope(n, .002, .8) * .5


def marimba(note, seconds, dice):
    n = int(.9 * SR)
    t = np.arange(n) / SR
    f = hz(note)
    x = np.sin(TAU * f * t) * np.exp(-t / .28) + .4 * np.sin(TAU * f * 3.93 * t) * np.exp(-t / .05)
    return (x + .15 * bandpass(dice.standard_normal(n), 900, 3000) * np.exp(-t / .006)) * envelope(n, .002, .2)


def reed(note, seconds, dice):
    """An accordion's: two reeds a little apart, and a third an octave up."""
    n = int((seconds + .06) * SR)
    x = pulse(hz(note - .06), n, .3, dice.random()) + pulse(hz(note + .07), n, .35, dice.random()) + .4 * pulse(hz(note + 12.04), n, .4)
    x = bandpass(x, 220, 3800, 1)
    return x * envelope(n, .02, .05) * .45


def brass(note, seconds, dice, bright=3200.0):
    n = int((seconds + .08) * SR)
    t = np.arange(n) / SR
    out = [np.zeros(n), np.zeros(n)]
    for i in range(4):
        slide = -.6 * np.exp(-t / .025) + .08 * dice.standard_normal()
        phase = np.cumsum(hz(note) * 2 ** (slide / 12)) / SR + dice.random()
        out[i % 2] += 2 * (phase % 1) - 1 - _blep(phase % 1, hz(note) / SR)
    shape = 300 + bright * np.minimum(1, t / .05) * np.exp(-t / .5)
    x = wide(*(sweep(side * .4, shape) for side in out))
    return x * envelope(n, .015, .06, .35, .75)[:, None]


def organ(note, seconds, dice):
    n = int((seconds + .05) * SR)
    x = sum(a * sine(hz(note) * r, n) for r, a in ((.5, .6), (1, 1), (1.5, .5), (2, .6), (3, .25), (4, .3)))
    t = np.arange(n) / SR
    turn = np.sin(TAU * 6.3 * t)
    return wide(x * (1 + .2 * turn), x * (1 - .2 * turn)) * envelope(n, .008, .04)[:, None] * .3


def guitars(notes, seconds, dice, drive=9.0, muted=False):
    """The same chord on two electric guitars, one at each side. All strings go through one amplifier: that is the sound of it."""
    sides = []
    for _ in range(2):
        tail = .04 if muted else .1
        x = 0
        for i, note in enumerate(notes):
            s = string(note + .06 * int(dice.integers(-1, 2)), seconds, dice, 1800. if muted else 4200., .55 if muted else .95, tail)
            x = x + np.concatenate([np.zeros(i * 90), s])[:len(s)]
        x = np.tanh(highpass(x, 110) * drive) * .8 + .2 * np.tanh(x * drive * 4)
        # The loudspeaker of the amplifier.
        x = lowpass(highpass(x, 90), 4300, 4) + .5 * bandpass(x, 1500, 3200)
        sides.append(x * envelope(len(x), .002, tail))
    return wide(*sides) * .5


def lead_guitar(note, seconds, dice, drive=7.0, bend=0.0):
    n = int((seconds + .15) * SR)
    t = np.arange(n) / SR
    shake = .25 * np.clip(t / .35 - .7, 0, 1) * np.sin(TAU * 5.6 * t) - bend * np.exp(-t / .06)
    phase = np.cumsum(hz(note) * 2 ** (shake / 12)) / SR
    x = sum(np.sin(TAU * phase * h + h) / h ** .8 * np.exp(-t * h * .25) for h in range(1, 14) if hz(note) * h < 9000)
    x = np.tanh(x * drive * .4) + .1 * bandpass(dice.standard_normal(n), 1500, 4000) * np.exp(-t / .01)
    return lowpass(highpass(x, 180), 3900, 3) * envelope(n, .004, .12, 1.5, .7) * .6


# ---- drums ---------------------------------------------------------------------------------------------------------------

def kick(dice, low=48.0, high=170.0, long=.22, click=.5):
    t = times(.5)
    phase = np.cumsum(low + high * np.exp(-t / .028)) / SR
    x = np.sin(TAU * phase) * np.exp(-t / long)
    x += click * highpass(dice.standard_normal(len(t)), 1500) * np.exp(-t / .004) * .4
    return np.tanh(x * 1.6) * envelope(len(t), .0005, .08)


def snare(dice, tone=190.0, long=.13, bright=1.0):
    t = times(.45)
    body = (np.sin(TAU * tone * t) + .6 * np.sin(TAU * tone * 1.62 * t)) * np.exp(-t / .055)
    wires = bandpass(dice.standard_normal(len(t)), 1300, 9500, 1) * np.exp(-t / long) * bright
    return np.tanh((body * .8 + wires * .9) * 1.3) * envelope(len(t), .0005, .08)


def hat(dice, long=.03, low=7500.0):
    t = times(min(.6, long * 7))
    metal = sum(np.sign(np.sin(TAU * f * t + dice.random())) for f in (3170, 4210, 5430, 6390)) * .12
    return highpass(dice.standard_normal(len(t)) * .5 + metal, low) * np.exp(-t / long) * envelope(len(t), .0008, .01)


def crash(dice, long=.9):
    t = times(2.6)
    x = highpass(dice.standard_normal((len(t), 2)) * .5, 3500) + .4 * bandpass(dice.standard_normal((len(t), 2)), 1800, 6000)
    return x * (np.exp(-t / long) * envelope(len(t), .002, .5))[:, None]


def ride(dice):
    t = times(1.1)
    x = sum(np.sin(TAU * f * t + dice.random() * 6) for f in (2310, 3480, 4760, 6120, 7900)) * .1 * np.exp(-t / .4)
    return x + highpass(dice.standard_normal(len(t)), 8000) * .12 * np.exp(-t / .1)


def tom(dice, note=45):
    t = times(.5)
    f = hz(note)
    return np.sin(TAU * np.cumsum(f * (1 + .6 * np.exp(-t / .03))) / SR) * np.exp(-t / .16) * envelope(len(t), .001, .1)


def clap(dice):
    t = times(.3)
    shape = sum(np.where(t >= d, np.exp(-(t - d) / .006), 0) for d in (0, .011, .022)) + np.where(t > .03, np.exp(-(t - .03) / .07), 0)
    return bandpass(dice.standard_normal(len(t)), 900, 3800) * shape * 1.1 * envelope(len(t), .0005, .05)


def rim(dice):
    t = times(.09)
    return (np.sin(TAU * 1720 * t) + .5 * np.sin(TAU * 640 * t)) * np.exp(-t / .012)


def shaker(dice, long=.035):
    t = times(.12)
    return highpass(dice.standard_normal(len(t)), 5200) * np.minimum(1, t / .015) * np.exp(-t / long) * .6


def scraper(dice, seconds=.16):
    """A gourd with notches."""
    t = times(seconds)
    teeth = np.maximum(0, np.sin(TAU * 85 * t)) ** 6
    return bandpass(dice.standard_normal(len(t)), 2500, 7000) * teeth * envelope(len(t), .01, .03) * 1.6


def conga(dice, note=57, slap=False):
    t = times(.35)
    f = hz(note)
    x = np.sin(TAU * np.cumsum(f * (1 + .12 * np.exp(-t / .02))) / SR) * np.exp(-t / (.035 if slap else .13))
    return x + bandpass(dice.standard_normal(len(t)), 1200, 4500) * np.exp(-t / .008) * (1.1 if slap else .25)


# ---- rooms and the desk ----------------------------------------------------------------------------------------------------

def hall(x, seconds, bright=5000.0, seed=5, wait=.015):
    n = int(seconds * 1.3 * SR)
    dice = np.random.default_rng(seed)
    t = np.arange(n) / SR
    tail = dice.standard_normal((n, 2)) * np.exp(-6.9 * t / seconds)[:, None]
    tail = highpass(lowpass(tail, bright, 1), 180, 1)
    tail = np.concatenate([np.zeros((int(wait * SR), 2)), tail])
    tail /= np.sqrt((tail ** 2).sum(0))
    return signal.fftconvolve(x, tail, axes=0)[:len(x)]


def gated(x, seconds=.22):
    """The big snare of the eighties: a hall that is cut off."""
    n = int(seconds * SR)
    dice = np.random.default_rng(8)
    tail = highpass(dice.standard_normal((n, 2)), 300) * envelope(n, .002, .03, .25, .4)[:, None]
    tail /= np.sqrt((tail ** 2).sum(0))
    return signal.fftconvolve(x, tail, axes=0)[:len(x)]


def echo(x, seconds, back=.4, times_=5, bright=3500.0):
    out = np.zeros_like(x)
    wave = x
    n = int(seconds * SR)
    for i in range(times_):
        wave = lowpass(np.concatenate([np.zeros((n, 2)), wave[:-n]]), bright, 1) * (back if i else .6)
        # From side to side.
        wave = wave[:, ::-1] * [1, .75] if i % 2 else wave * [.75, 1]
        out += wave
    return out


class Song:
    """Tracks as long as the song, in beats from its start."""

    def __init__(self, bpm, bars, seed, swing=0.0, loose=.004, tail=3.0):
        self.beat = 60 / bpm
        self.bars, self.swing, self.loose = bars, swing, loose
        self.seconds = bars * 4 * self.beat + tail
        self.dice = np.random.default_rng(seed)
        self.tracks = {}
        self.kicks = []

    def at(self, beat):
        """Every second sixteenth comes a little late in a song that swings."""
        place = beat * 4 % 2
        late = self.swing * .25 * (1 - abs(place - 1)) if abs(place - 1) < .5 else 0
        return (beat + late) * self.beat

    def put(self, track, beat, wave, gain=1.0, pan=0.0, exact=False):
        full = self.tracks.setdefault(track, np.zeros((int(self.seconds * SR), 2), np.float32))
        if wave.ndim == 1:
            wave = wave[:, None] * [np.cos((pan + 1) * np.pi / 4) * 1.41, np.sin((pan + 1) * np.pi / 4) * 1.41]
        off = 0 if exact else self.dice.normal(0, self.loose)
        i = max(0, int((self.at(beat) + off) * SR))
        part = full[i:i + len(wave)]
        part += (wave[:len(part)] * gain * (1 if exact else self.dice.uniform(.9, 1.06))).astype(np.float32)

    def play(self, track, beat, line, instrument, gain=1.0, pan=0.0, up=0, short=.95, **how):
        """`E5/1.5 r/.5 C5+E5/1`: notes and how many beats each takes. Returns where it ends."""
        for word in line.split():
            notes, long = word.split('/')
            long = float(long)
            if notes != 'r':
                for name in notes.split('+'):
                    wave = instrument(midi(name) + up, long * self.beat * short, self.dice, **how)
                    self.put(track, beat, wave, gain, pan)
            beat += long
        return beat

    def drum(self, track, bar, pattern, make, gain=1.0, pan=0.0, **how):
        """A bar as sixteen (or any number of) places: `x` full, `o` softer, `.` nothing."""
        for i, c in enumerate(pattern):
            if c in 'xo':
                beat = bar * 4 + i * 4 / len(pattern)
                if make is kick:
                    self.kicks.append(self.at(beat))
                self.put(track, beat, make(self.dice, **how), gain * (1 if c == 'x' else .45), pan, exact=make is kick)

    def duck(self, track, much=.6, back=.28):
        """Steps back at every kick."""
        t = np.arange(len(self.tracks[track])) / SR
        level = np.ones(len(t))
        for k in self.kicks:
            i, j = int(k * SR), int((k + back * 3) * SR)
            level[i:j] = np.minimum(level[i:j], 1 - much * np.exp(-(t[i:j] - k) / (back * .6)))
        self.tracks[track] *= level[:, None].astype(np.float32)

    def treat(self, track, change):
        self.tracks[track] = change(self.tracks[track]).astype(np.float32)

    def send(self, track, room, much):
        self.tracks[track + ' room'] = (room(self.tracks[track]) * much).astype(np.float32)

    def mix(self, levels, only=None):
        """The sum; a room has the level of its track."""
        out = 0
        if only is None:
            loud = {n: np.sqrt((w[np.abs(w).max(1) > .002] ** 2).mean() + 1e-12) * levels.get(n, 1.0) for n, w in self.tracks.items()}
            self.report = ' '.join(f'{n} {20 * np.log10(v):.0f}' for n, v in loud.items() if ' room' not in n)
        for name, wave in self.tracks.items():
            dry = name.removesuffix(' room')
            if only is None or dry in only:
                out = out + wave * levels.get(dry, 1.0)
        return out


def widen(x, want=.55):
    """What differs between left and right, louder: but the bass stays in the middle."""
    middle, side = x.mean(1), highpass((x[:, 0] - x[:, 1]) / 2, 220)
    # A copy a hair later on one side opens the instruments that stand in the middle; it cancels out in mono.
    side = side + .3 * np.concatenate([np.zeros(int(.013 * SR)), highpass(middle, 500)[:-int(.013 * SR)]])
    much = min(3.0, want * np.sqrt((middle ** 2).mean()) / (np.sqrt((side ** 2).mean()) + 1e-9))
    return wide(middle + side * much, middle - side * much) if much > 1 else x


def master(x, loud, drive=1.0):
    """Glued together a little, and as loud as every other song of the radio."""
    import pyloudnorm
    x = widen(highpass(x, 32))
    x = x / (np.sqrt((x ** 2).mean()) + 1e-9) * .13 * drive
    # A slow hand on the fader: louder places give way a little.
    level = np.sqrt(signal.fftconvolve((x ** 2).mean(1), np.hanning(int(.12 * SR)) / np.hanning(int(.12 * SR)).sum(), 'same').clip(1e-9))
    x = x * np.minimum(1, (.16 / level) ** .35)[:, None]
    meter = pyloudnorm.Meter(SR)
    for _ in range(4):
        x = x * 10 ** ((loud - meter.integrated_loudness(x)) / 20)
        # Round the peaks, and only them.
        over = np.abs(x) > .6
        x[over] = np.sign(x[over]) * (.6 + .25 * np.tanh((np.abs(x[over]) - .6) / .25))
    return x
