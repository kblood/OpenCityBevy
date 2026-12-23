"""Our own songs for the car radio, two for each station: chords, tunes and beats written down note by note. Each function returns
the finished song and what of it the host speaks over: the tracks, the first bar and how many."""
import numpy as np

from band import *


def each(chords, bars, start=0):
    """Bar by bar, the chords in turn."""
    return [(start + i, chords[i % len(chords)]) for i in range(bars)]


# ---- Chrome Hours: synthwave ---------------------------------------------------------------------------------------------

def chrome(s, bar, name, arp=True, bass=True, pad=.8, low=52):
    notes = close(chord(name, 48), low, low + 12)
    for n in notes:
        s.put('pad', bar * 4, strings(n, 4 * s.beat * .98, s.dice, 1900), .22 * pad)
    if bass:
        root = chord(name, 33)[0]
        for i in range(8):
            s.put('bass', bar * 4 + i / 2, synth_bass(root + (12 if i % 4 == 3 else 0), .42 * s.beat, s.dice), .5)
    if arp:
        up = [n + 12 for n in notes] + [notes[0] + 24]
        for i in range(16):
            n = up[(0, 1, 2, 3, 2, 1, 2, 3, 0, 2, 1, 3, 2, 3, 1, 2)[i] % len(up)]
            s.put('arp', bar * 4 + i / 4, pluck(n, .2 * s.beat, s.dice, 4200, .12), .2 * (1.2 if i % 4 == 0 else .9), .5 if i % 2 else -.5)


def eighties(s, bar, four=False, fill=False, soft=False):
    s.drum('kick', bar, 'x...x...x...x...' if four else 'x.....x.x.......', kick, .85, click=.7)
    s.drum('snare', bar, '....x.......x.oo' if fill else '....x.......x...', snare, .6, tone=175, long=.16)
    s.drum('hats', bar, 'x.o.x.o.x.o.x.o.' if soft else 'xoxoxoxoxoxoxoxo', hat, .16, .25)
    if four:
        s.drum('hats', bar, '..x...x...x...x.', hat, .2, -.2, long=.09)
    if fill:
        for i, n in enumerate((50, 50, 45, 45, 41, 38)):
            s.put('snare', bar * 4 + 2.5 + i / 4, tom(s.dice, n), .6, i / 4 - .6)


def chrome_desk(s, step):
    s.send('snare', gated, .5)
    s.duck('pad', .55)
    s.duck('arp', .3)
    s.send('pad', lambda x: hall(x, 2.6), .4)
    s.send('arp', lambda x: echo(x, .75 * s.beat), .5)
    s.send('lead', lambda x: echo(x, step * s.beat) + .7 * hall(x, 2.2), .45)


def carbon_skyline():
    s = Song(104, 43, 101)
    a, b = ['Am', 'F', 'C', 'G'], ['Am', 'F', 'C', 'G', 'Am', 'F', 'Dm', 'E']
    tune = ('E5/1.5 D5/.5 C5/1 A4/1 C5/1.5 D5/.5 E5/2 G5/1.5 E5/.5 D5/1 C5/1 D5/3 B4/1 '
            'E5/1.5 D5/.5 C5/1 E5/1 A5/2 G5/1 F5/1 F5/1.5 E5/.5 D5/1 F5/1 E5/2 B4/1 G#4/1')
    calm = 'A4/3 C5/1 A4/4 G4/3 E4/1 D4/4'
    for bar, c in each(a, 4):
        chrome(s, bar, c, bass=bar > 1)
        if bar > 1:
            s.drum('hats', bar, 'x.o.x.o.x.o.x.o.', hat, .14, .25)
    for bar, c in each(a, 7, 4):
        chrome(s, bar, c)
        eighties(s, bar, fill=bar == 10)
    for bar, c in each(b, 8, 11):
        chrome(s, bar, c)
        eighties(s, bar, fill=bar == 18)
    s.play('lead', 44, tune, lead, .34)
    for bar, c in each(a, 4, 19):
        chrome(s, bar, c, bass=False, pad=1.1)
        s.drum('kick', bar, 'x...............', kick, .6)
    s.play('lead', 76, calm, lead, .26, bright=1800)
    for i in range(16):
        s.put('snare', 88 + i / 4, snare(s.dice), .1 + .03 * i)
    for start in (23, 31):
        for bar, c in each(b, 8, start):
            chrome(s, bar, c)
            eighties(s, bar, four=True, fill=bar % 8 == 6)
        s.play('lead', start * 4, tune, lead, .32)
    s.play('lead', 124, tune, lead, .15, .4, up=-12, kind='square')
    s.play('high', 124, 'r/4 A5/4 G5/4 B5/4 C6/4 A5/4 A5/4 B5/4', strings, .16, attack=.1, bright=5000)
    for bar, c in each(a, 4, 39):
        chrome(s, bar, c, bass=bar < 41, pad=1 if bar < 42 else 1.2)
        if bar < 41:
            eighties(s, bar, soft=True)
    for bar in (4, 11, 23, 31, 39):
        s.put('crash', bar * 4, crash(s.dice), .3)
    chrome_desk(s, .75)
    return s.mix({'hats': .8}), s.mix({'hats': .5, 'kick': .6, 'snare': .4}, {'pad', 'arp', 'bass', 'kick', 'hats'}), 4


def static_hearts():
    s = Song(118, 50, 102)
    a, b = ['F#m', 'D', 'A', 'E'], ['Bm', 'D', 'F#m', 'E']
    tune = ('C#5/.75 C#5/.75 B4/.5 A4/1 B4/1 A4/.75 A4/.75 F#4/.5 A4/2 E5/.75 E5/.75 C#5/.5 B4/1 C#5/1 B4/3 r/1 '
            'C#5/.75 C#5/.75 E5/.5 F#5/2 F#5/1 E5/1 D5/1 C#5/1 E5/1.5 C#5/.5 A4/2 G#4/1 B4/1 E5/2')
    second = 'D5/1.5 C#5/.5 B4/2 F#5/1.5 E5/.5 D5/2 C#5/1.5 B4/.5 A4/1 C#5/1 B4/4'
    plan = [(0, 4, a, 0), (4, 8, a, 1), (12, 8, a, 2), (20, 4, b, 3), (24, 8, a, 2), (32, 4, b, 0), (36, 8, a, 2), (44, 6, a, 1)]
    for start, bars, chords, what in plan:
        for bar, c in each(chords, bars, start):
            chrome(s, bar, c, arp=what != 3, bass=what > 0, low=54)
            if what and bar < 48:
                eighties(s, bar, four=True, fill=bar == start + bars - 1)
        if what == 2:
            s.play('lead', start * 4, tune, lead, .3, kind='square', bright=3000)
        s.put('crash', start * 4, crash(s.dice), .26 if start else 0)
    s.play('lead', 80, second, lead, .3, kind='saw')
    s.play('lead', 128, second, lead, .22, up=-12, bright=1700)
    s.play('high', 144, 'C#6/4 A5/4 C#6/4 B5/4 C#6/4 D6/4 C#6/4 B5/4', strings, .15, attack=.1, bright=5200)
    # The clap beside the snare.
    for bar in range(24, 44):
        if not 32 <= bar < 36:
            s.drum('snare', bar, '....x.......x...', clap, .4, .1)
    chrome_desk(s, .5)
    return s.mix({'hats': .75}), s.mix({'kick': .6, 'hats': .5}, {'pad', 'arp', 'bass', 'kick', 'hats'}), 4


# ---- Low Tide: lo-fi hip hop -----------------------------------------------------------------------------------------------

def dusty(s, bar, fill=False, hats=True):
    s.drum('drums', bar, 'x......x..x.....' if bar % 2 else 'x.........x..o..', kick, .8, low=52, high=110, long=.15, click=.2)
    s.drum('drums', bar, '....x.......x..o' if fill else '....x.......x...', snare, .5, tone=170, long=.09, bright=.7)
    if hats:
        s.drum('drums', bar, 'x.x.x.xox.x.x.x.', hat, .13, .2, long=.022, low=6000)


def crackle(s, much=.02):
    n = int(s.seconds * SR)
    x = np.zeros(n)
    where = s.dice.integers(0, n, int(s.seconds * 14))
    x[where] = s.dice.uniform(-1, 1, len(where)) ** 3
    noise = bandpass(s.dice.standard_normal(n), 500, 5000, 1) * .05
    s.tracks['dust'] = (np.stack([lowpass(x, 5000) * 8 + noise] * 2, 1) * much).astype(np.float32)


def old_tape(x):
    """A tape that does not run quite evenly, and has lost its top."""
    n = len(x)
    t = np.arange(n) / SR
    where = np.arange(n) + (.0011 * np.sin(TAU * .55 * t) + .00012 * np.sin(TAU * 6.1 * t)) * SR
    x = np.stack([np.interp(where, np.arange(n), x[:, c]) for c in (0, 1)], 1)
    return np.tanh(lowpass(x, 5200, 1) * 1.2)


def lazy_chords(s, bar, name, low=53, gain=.24, make=electric_piano):
    notes = close(chord(name, 48)[1:], low, low + 14)
    for i, n in enumerate(notes):
        s.put('keys', bar * 4 + i * .03, make(n, 1.4 * s.beat, s.dice), gain)
        s.put('keys', bar * 4 + 2.5 + i * .02, make(n, 1.1 * s.beat, s.dice), gain * .7)


def low_tide_desk(s):
    s.treat('drums', lambda x: np.tanh(lowpass(x, 7000, 1) * 1.3) * .8)
    s.duck('keys', .3, .2)
    s.send('keys', lambda x: hall(x, 1.4, 3000), .25)
    s.send('tune', lambda x: echo(x, .75 * s.beat, .35, 3, 2200) + .8 * hall(x, 1.8, 3200), .4)
    crackle(s)


def paper_lanterns():
    s = Song(76, 33, 103, swing=.28, loose=.008)
    a, b = ['Dm9', 'G13', 'Cmaj9', 'A7b9'], ['Fmaj7', 'Em7', 'Dm9', 'G13']
    one = 'r/1 A4/.5 C5/.5 E5/1 D5/1 B4/1.5 A4/.5 G4/1 r/1 r/.5 G4/.5 B4/.5 D5/.5 E5/1 D5/1 C#5/1.5 Bb4/.5 A4/2'
    two = 'r/.5 C5/.5 A4/.5 C5/.5 E5/2 D5/1.5 B4/.5 G4/2 F4/.5 A4/.5 C5/1 D5/1.5 C5/.5 B4/2 r/2'
    end = 'r/1 A4/.5 C5/.5 E5/1 D5/1 B4/1.5 A4/.5 G4/1 r/1 E4/4'
    def bars(chords, count, start, beat=True, bass=True):
        for bar, c in each(chords, count, start):
            lazy_chords(s, bar, c)
            root = chord(c, 33)[0]
            if bass:
                s.put('bass', bar * 4, bass_guitar(root, 1.6 * s.beat, s.dice), .6)
                s.put('bass', bar * 4 + 2.5, bass_guitar(root + 7 if bar % 2 else root + 12, .5 * s.beat, s.dice), .42)
                s.put('bass', bar * 4 + 3.25, bass_guitar(root + (5 if bar % 2 else 7), .6 * s.beat, s.dice), .42)
            if beat:
                dusty(s, bar, fill=bar == start + count - 1)
    bars(a, 4, 0, beat=False, bass=False)
    bars(a, 8, 4)
    s.play('tune', 32, one, bell, .3, .25)
    bars(b, 4, 12)
    s.play('tune', 48, two, string, .34, -.25, sharp=1800., ring=.8)
    bars(a, 8, 16)
    s.play('tune', 64, one, bell, .3, .25)
    s.play('tune', 80, one, string, .26, -.25, up=-12, sharp=1800., ring=.8)
    bars(b, 4, 24)
    s.play('tune', 96, two, bell, .26, .2)
    bars(a, 3, 28, beat=False)
    s.play('tune', 112, end, bell, .26, .25)
    lazy_chords(s, 31, 'Cmaj9')
    low_tide_desk(s)
    return old_tape(s.mix({})), old_tape(s.mix({'drums': .55}, {'keys', 'bass', 'drums', 'dust'})), 4


def second_cup():
    s = Song(84, 36, 104, swing=.3, loose=.008)
    a, b = ['Abmaj7', 'Gm7', 'Fm9', 'Bb13'], ['Cm9', 'Fm9', 'Bb13', 'Ebmaj9']
    one = 'C5/1 Eb5/.5 G5/.5 r/.5 F5/.5 Eb5/1 D5/1.5 Bb4/.5 r/2 C5/.5 Ab4/.5 C5/.5 Eb5/.5 G5/1 F5/1 D5/3 r/1'
    two = 'Eb5/1.5 D5/.5 C5/1 G4/1 Ab4/1.5 G4/.5 F4/1 Ab4/1 D5/1.5 C5/.5 Bb4/2 G4/3 r/1'
    def bars(chords, count, start, beat=True):
        for bar, c in each(chords, count, start):
            notes = close(chord(c, 48)[1:], 55, 69)
            # Picked one after the other instead of struck.
            for i in range(8):
                n = notes[(0, 2, 1, 3, 2, 1, 3, 2)[i] % len(notes)]
                s.put('keys', bar * 4 + i / 2, string(n, .9 * s.beat, s.dice, 2200., .88), .2 * (1.15 if i in (0, 5) else .85), -.3)
            for n in notes:
                s.put('keys', bar * 4, electric_piano(n, 3 * s.beat, s.dice, .2), .12)
            root = chord(c, 32)[0]
            for at, step, long in ((0, 0, 1.3), (1.75, 0, .4), (2.5, 7, .9)):
                s.put('bass', bar * 4 + at, sub_bass(root + step, long * s.beat, s.dice), .45)
            if beat:
                dusty(s, bar, fill=bar == start + count - 1)
                s.drum('drums', bar, '......o...o.....', rim, .16, -.4)
    bars(a, 4, 0, beat=False)
    bars(a, 8, 4)
    s.play('tune', 32, one, electric_piano, .4, hard=.9)
    bars(b, 4, 12)
    s.play('tune', 48, two, electric_piano, .4, hard=.9)
    bars(a, 8, 16)
    s.play('tune', 64, one, marimba, .4, .2)
    s.play('tune', 80, one, electric_piano, .38, hard=.9)
    bars(b, 8, 24)
    s.play('tune', 96, two, electric_piano, .38, hard=.9)
    s.play('tune', 112, two, marimba, .36, .2, up=12)
    bars(a, 3, 32, beat=False)
    for n in chord('Abmaj9', 56):
        s.put('keys', 140, electric_piano(n, 3 * s.beat, s.dice, .3), .2)
    low_tide_desk(s)
    return old_tape(s.mix({})), old_tape(s.mix({'drums': .55}, {'keys', 'bass', 'drums', 'dust'})), 4


# ---- Rustline: rock ----------------------------------------------------------------------------------------------------------

def rock_beat(s, bar, kind, fill=False):
    feet = {'drive': 'x...x.x.', 'open': 'x..xx...', 'half': 'x...o...', 'stomp': 'x.x.x.x.'}[kind]
    s.drum('kick', bar, feet if not fill else 'x.......', kick, .9, low=56, high=130, long=.13, click=1.)
    back = {'half': '....x...', 'stomp': '........'}.get(kind, '..x...x.')
    if fill:
        s.drum('snare', bar, '..x.....' if kind != 'half' else '........', snare, .7, tone=205)
        for i, n in enumerate((None, None, 50, 50, 46, 46, 41, 41)):
            wave = snare(s.dice, 205) if n is None else tom(s.dice, n)
            s.put('snare', bar * 4 + 2 + i / 4, wave, .62, 0 if n is None else (n - 46) / -8)
    else:
        s.drum('snare', bar, back, snare, .75, tone=205)
    if kind == 'open':
        s.drum('metal', bar, 'x.x.x.x.', crash, .1, long=.25)
    else:
        s.drum('metal', bar, 'xoxoxoxo', hat, .3, .3, long=.028)


def rock_desk(s):
    s.treat('guitars', lambda x: highpass(x, 95))
    s.send('snare', lambda x: hall(x, .7, 6000), .28)
    s.send('kick', lambda x: hall(x, .4, 3000), .1)
    s.send('guitars', lambda x: hall(x, .6, 4500), .15)
    s.send('solo', lambda x: echo(x, .5 * s.beat, .35, 3) + hall(x, 1.4), .35)


def power(name, low=40):
    root = chord(name, low)[0]
    return [root, root + 7, root + 12]


def burnt_toast():
    s = Song(150, 64, 105, loose=.005)
    verse, chorus, bridge = ['E', 'E', 'G', 'A'], ['C', 'G', 'D', 'A', 'C', 'G', 'D', 'E'], ['Am', 'C', 'G', 'E']
    riff = 'E4/.5 G4/.5 E4/.5 A4/.5 r/.5 G4/.5 E4/1 E4/.5 G4/.5 B4/.5 A4/.5 r/.5 G4/.5 A4/1 '
    riff += 'D5/.5 B4/.5 G4/.5 B4/.5 r/.5 D5/.5 B4/1 C#5/.5 A4/.5 E4/.5 A4/.5 C#5/1 E5/1'
    tune = 'G5/1.5 E5/.5 C5/1 E5/1 D5/3 B4/1 F#5/1.5 D5/.5 A4/1 D5/1 E5/3 C#5/1 G5/1.5 E5/.5 G5/1 A5/1 B5/2 G5/1 D5/1 A5/1.5 F#5/.5 D5/2 E5/4'
    solo = ('B4/.5 D5/.5 E5/1 G5/.5 E5/.5 D5/.5 B4/.5 D5/1.5 E5/.5 B4/2 G5/.5 A5/.5 B5/1 A5/.5 G5/.5 E5/1 C#6/1.5 A5/.5 E5/2 '
            'E5/.5 G5/.5 E5/.5 D5/.5 E5/.5 G5/.5 A5/1 B5/.5 A5/.5 G5/.5 E5/.5 G5/2 D5/.5 G5/.5 B5/.5 D6/.5 B5/1 G5/1 E5/1 C#5/1 A4/2')
    def verse_(start, bars, quiet=False):
        for bar, c in each(verse, bars, start):
            for i in range(8):
                loud = i in (0, 3, 6)
                notes = power(c) if loud else power(c)[:2]
                s.put('guitars', bar * 4 + i / 2, guitars(notes, (.45 if loud else .3) * s.beat, s.dice, 7., not loud), .3 if loud else .26)
                s.put('bass', bar * 4 + i / 2, bass_guitar(chord(c, 28)[0], .45 * s.beat, s.dice), .55)
            if not quiet:
                rock_beat(s, bar, 'drive', bar == start + bars - 1)
    def chorus_(start):
        for bar, c in each(chorus, 8, start):
            for at, long in ((0, 1.4), (1.5, .9), (2.5, 1.4)):
                s.put('guitars', bar * 4 + at, guitars(power(c) + [power(c)[0] + 16], long * s.beat, s.dice, 8.), .34)
            for i in range(8):
                s.put('bass', bar * 4 + i / 2, bass_guitar(chord(c, 28)[0], .45 * s.beat, s.dice), .55)
            rock_beat(s, bar, 'open', bar == start + 7)
        s.play('solo', start * 4, tune, lead_guitar, .26, .15)
    verse_(0, 4, quiet=True)
    s.play('solo', 0, riff, lead_guitar, .28, .1)
    verse_(4, 8)
    s.play('solo', 32, riff, lead_guitar, .28, .1)
    chorus_(12)
    verse_(20, 8)
    s.play('solo', 80, riff, lead_guitar, .27, .1)
    s.play('solo', 96, riff, lead_guitar, .27, .1)
    chorus_(28)
    for bar, c in each(bridge, 8, 36):
        for n in close(chord(c, 48), 57, 69):
            s.put('organ', bar * 4, organ(n, 3.9 * s.beat, s.dice), .3)
        for i in range(8):
            s.put('bass', bar * 4 + i / 2, bass_guitar(chord(c, 28)[0] + (0, 0, 7, 0, 12, 0, 7, 10)[i], .45 * s.beat, s.dice), .6)
        rock_beat(s, bar, 'stomp' if bar < 40 else 'drive', bar == 43)
    verse_(44, 8)
    s.play('solo', 176, solo, lead_guitar, .3, bend=1.)
    chorus_(52)
    verse_(60, 3)
    s.play('solo', 240, riff[:riff.index('D5/.5 B4')], lead_guitar, .28, .1)
    s.put('guitars', 252, guitars(power('E') + [56], 3.6 * s.beat, s.dice, 9.), .4)
    s.put('bass', 252, bass_guitar(28, 3.6 * s.beat, s.dice), .6)
    s.put('metal', 252, crash(s.dice), .4)
    for bar in (4, 12, 20, 28, 36, 44, 52, 60):
        s.put('metal', bar * 4, crash(s.dice), .4)
    rock_desk(s)
    return s.mix({}), s.mix({'kick': .5, 'metal': .6}, {'organ', 'bass', 'kick', 'metal'}), 36


def fence_season():
    s = Song(108, 46, 106, loose=.006)
    verse, chorus = ['Am', 'C', 'G', 'D'], ['F', 'C', 'G', 'Am', 'F', 'C', 'E', 'E']
    line = 'A4/1.5 C5/.5 D5/.5 E5/1.5 G5/1 E5/1 D5/.5 C5/1.5 D5/1.5 B4/.5 G4/1 B4/1 D5/1 A4/1 F#4/2'
    tune = 'C5/1 A4/.5 C5/.5 F5/2 E5/1.5 D5/.5 C5/1 G4/1 B4/1 D5/1 G5/1.5 F#5/.5 E5/3 C5/1 A5/1.5 G5/.5 F5/1 C5/1 G5/1.5 E5/.5 C5/2 E5/2 G#5/2 B5/3 r/1'
    def pick(start, bars, beat=None):
        for bar, c in each(verse, bars, start):
            notes = close(chord(c, 45), 52, 64) + [chord(c, 45)[0] + 12]
            for i in range(8):
                s.put('clean', bar * 4 + i / 2, string(notes[(0, 1, 2, 3, 2, 1, 2, 1)[i] % len(notes)], .8 * s.beat, s.dice, 5000., .93), .3, -.35)
            root = chord(c, 28)[0]
            for at, step in ((0, 0), (.75, 0), (1.5, 12), (2, 0), (2.75, 7), (3.5, 10)):
                s.put('bass', bar * 4 + at, bass_guitar(root + step, .5 * s.beat, s.dice), .55)
            if beat:
                rock_beat(s, bar, beat, bar == start + bars - 1)
    def big(start):
        for bar, c in each(chorus, 8, start):
            for at, long in ((0, 1.9), (2, .7), (2.75, 1.2)):
                s.put('guitars', bar * 4 + at, guitars(power(c) + [power(c)[0] + (15 if c == 'Am' else 16)], long * s.beat, s.dice, 10.), .36)
            for i in range(8):
                s.put('bass', bar * 4 + i / 2, bass_guitar(chord(c, 28)[0], .46 * s.beat, s.dice), .58)
            rock_beat(s, bar, 'open', bar == start + 7)
        s.play('solo', start * 4, tune, lead_guitar, .28, .1, drive=6.)
    pick(0, 4)
    pick(4, 8, 'half')
    s.play('solo', 32, line, lead_guitar, .24, .25, drive=4.)
    big(12)
    pick(20, 8, 'drive')
    s.play('solo', 80, line, lead_guitar, .24, .25, drive=4.)
    s.play('solo', 96, line, lead_guitar, .2, -.25, up=12, drive=4.)
    big(28)
    for bar, c in each(['Am', 'G', 'F', 'E'], 4, 36):
        for i in range(8):
            s.put('guitars', bar * 4 + i / 2, guitars(power(c), .3 * s.beat, s.dice, 11., i not in (0, 3, 6)), .34)
            s.put('bass', bar * 4 + i / 2, bass_guitar(chord(c, 28)[0], .4 * s.beat, s.dice), .6)
        rock_beat(s, bar, 'stomp', bar == 39)
    for bar, c in each(['F', 'C', 'G', 'Am'], 4, 40):
        s.put('guitars', bar * 4, guitars(power(c) + [power(c)[0] + (15 if c == 'Am' else 16)], 3.8 * s.beat, s.dice, 10.), .38)
        s.put('bass', bar * 4, bass_guitar(chord(c, 28)[0], 3.6 * s.beat, s.dice), .6)
        rock_beat(s, bar, 'open', bar == 43)
    s.play('solo', 160, 'C5/1 A4/.5 C5/.5 F5/2 E5/1.5 D5/.5 C5/1 G4/1 B4/1 D5/1 G5/1.5 F#5/.5 E5/4', lead_guitar, .28, .1, drive=6.)
    pick(44, 1)
    s.put('guitars', 180, guitars(power('A') + [57], 3.8 * s.beat, s.dice, 10.), .3)
    for bar in (4, 12, 20, 28, 36, 40, 45):
        s.put('metal', bar * 4, crash(s.dice), .36)
    rock_desk(s)
    s.send('clean', lambda x: echo(x, .75 * s.beat, .3, 3) + hall(x, 1.6), .3)
    return s.mix({}), s.mix({'metal': .6, 'kick': .6}, {'clean', 'bass', 'metal', 'kick'}), 4


# ---- Sol y Asfalto: Latin -------------------------------------------------------------------------------------------------------

def plaza_siete():
    s = Song(94, 40, 107, loose=.005)
    a, b = ['Gm', 'Eb', 'Bb', 'F'], ['Cm', 'Gm', 'Eb', 'D']
    hook = 'D5/.75 D5/.75 F5/.5 D5/.5 C5/.5 Bb4/1 Bb4/.75 Bb4/.75 C5/.5 D5/.5 Bb4/.5 G4/1 D5/.75 D5/.75 F5/.5 G5/.5 F5/.5 D5/1 C5/1.5 A4/.5 F4/1 r/1'
    second = 'Eb5/1 D5/.5 C5/.5 G5/1 Eb5/1 D5/1.5 Bb4/.5 G4/2 G5/1 F5/.5 Eb5/.5 Bb4/1 Eb5/1 D5/2 F#5/1 A5/1'
    def bars(chords, count, start, beat=1, stabs=False):
        for bar, c in each(chords, count, start):
            notes = close(chord(c, 48), 55, 67) + [close(chord(c, 48), 55, 67)[0] + 12]
            for i, k in enumerate((0, 2, 3, 1, 2, 3, 1, 2)):
                s.put('guitar', bar * 4 + (0, .5, .75, 1.5, 2, 2.5, 2.75, 3.5)[i], string(notes[k % len(notes)], .7 * s.beat, s.dice, 3200., .87), .3, -.3)
            root = chord(c, 31)[0]
            for at, long in ((0, .7), (.75, .6), (1.5, .4), (2, .7), (2.75, .6), (3.5, .4)):
                s.put('bass', bar * 4 + at, sub_bass(root, long * s.beat, s.dice), .5)
            if beat:
                fill = bar == start + count - 1
                s.drum('kick', bar, 'x...x...x...x...', kick, .85, low=50)
                s.drum('snare', bar, '...x..x....x.ooo' if fill else '...x..x....x..x.', snare, .5, tone=230, long=.07)
                s.drum('hands', bar, 'xoxoxoxoxoxoxoxo', shaker, .22, .45)
            if beat > 1:
                s.drum('hands', bar, '..x...o...x.o...', conga, .4, -.4, note=55)
                s.drum('hands', bar, '......x.......xx', conga, .36, -.2, note=60)
                s.drum('hands', bar, '....x.......x...', conga, .3, -.5, note=62, slap=True)
            if stabs:
                for at in (0, .75, 1.5) if bar % 2 else (2.5, 3.25):
                    for n in close(chord(c, 48), 62, 74):
                        s.put('brass', bar * 4 + at, brass(n, .28 * s.beat, s.dice), .17)
    bars(a, 4, 0, beat=0)
    bars(a, 8, 4)
    s.play('tune', 32, hook, marimba, .42, .15)
    bars(b, 4, 12, 2)
    s.play('tune', 48, second, string, .4, .2, sharp=4500.)
    bars(a, 8, 16, 2, stabs=True)
    s.play('tune', 64, hook, lead, .26, kind='square', bright=3800)
    s.play('tune', 80, hook, lead, .26, kind='square', bright=3800)
    bars(b, 4, 24, 0)
    s.play('tune', 96, second, string, .4, .2, sharp=4500.)
    bars(a, 8, 28, 2, stabs=True)
    s.play('tune', 112, hook, brass, .24)
    s.play('tune', 128, hook, marimba, .42, .15, up=12)
    bars(a, 4, 36, 1)
    for start in (4, 12, 16, 28, 36):
        s.put('crash', start * 4, crash(s.dice), .2)
    s.duck('guitar', .3)
    s.duck('bass', .35, .16)
    s.send('snare', lambda x: hall(x, .5, 6000), .2)
    s.send('guitar', lambda x: hall(x, 1.3), .25)
    s.send('brass', lambda x: hall(x, 1.1), .3) if 'brass' in s.tracks else None
    s.send('tune', lambda x: echo(x, .75 * s.beat, .35, 3) + hall(x, 1.3), .32)
    return s.mix({}), s.mix({'kick': .6, 'snare': .5, 'hands': .7}, {'guitar', 'bass', 'hands', 'kick', 'snare'}), 4


def ventana_abierta():
    s = Song(96, 40, 108, loose=.006)
    a, b = ['Am', 'Dm', 'E7', 'Am'], ['F', 'C', 'E7', 'Am']
    one = 'E5/.5 E5/.5 r/.5 D5/.5 C5/.5 B4/.5 A4/1 F5/.5 F5/.5 r/.5 E5/.5 D5/.5 C5/.5 D5/1 G#4/.5 B4/.5 D5/.5 F5/.5 E5/.5 D5/.5 B4/1 C5/.5 B4/.5 A4/1 r/2'
    two = 'A5/1 G5/.5 F5/.5 C5/2 G5/1 F5/.5 E5/.5 C5/2 F5/.5 E5/.5 D5/.5 B4/.5 G#4/1 B4/1 A4/3 r/1'
    def bars(chords, count, start, full=True):
        for bar, c in each(chords, count, start):
            root, notes = chord(c, 33)[0], close(chord(c, 48), 57, 69)
            for at, step in ((0, 0), (2, 7), (3, 12 if bar % 2 else 7)):
                s.put('bass', bar * 4 + at, bass_guitar(root + step, .8 * s.beat, s.dice), .62)
            # Off the beat, as in every cumbia.
            for at in (.5, 1.5, 2.5, 3.5):
                for n in notes:
                    s.put('keys', bar * 4 + at, string(n, .3 * s.beat, s.dice, 4200., .7, .08), .17, .35)
            for i in range(4):
                s.put('hands', bar * 4 + i, scraper(s.dice, .2), .26, -.45)
                s.put('hands', bar * 4 + i + .5, scraper(s.dice, .07), .2, -.45)
                s.put('hands', bar * 4 + i + .75, scraper(s.dice, .07), .17, -.45)
            if full:
                s.drum('kick', bar, 'x.......x.......', kick, .75, low=52, long=.16)
                s.drum('hands', bar, '..x...x...x..xo.', conga, .42, .3, note=57)
                s.drum('hands', bar, '....x.......x...', conga, .36, .15, note=62, slap=True)
                s.drum('bell', bar, 'x...x.x.x...x.x.', rim, .16, -.2)
                if bar == start + count - 1:
                    for i in range(6):
                        s.put('hands', bar * 4 + 2.5 + i / 4, conga(s.dice, 64 - i, i % 2 == 0), .5, .4 - i / 6)
    bars(a, 4, 0, full=False)
    bars(a, 8, 4)
    s.play('tune', 16, one, reed, .3, .1, short=.85)
    s.play('tune', 32, one, reed, .3, .1, short=.85)
    bars(b, 8, 12)
    s.play('tune', 48, two, brass, .28)
    s.play('tune', 64, two, brass, .26)
    s.play('tune', 64, two, reed, .16, .3, up=-12)
    bars(a, 8, 20)
    s.play('tune', 80, one, string, .42, -.1, sharp=5000.)
    s.play('tune', 96, one, reed, .3, .1, short=.85)
    bars(b, 8, 28)
    s.play('tune', 112, two, reed, .3, .1)
    s.play('tune', 128, two, brass, .28)
    bars(a, 3, 36)
    s.play('tune', 144, one[:one.index('C5/.5 B4/.5 A4/1 r/2')] + 'A4/1 A5/1 r/2', reed, .3, .1, short=.85)
    for start in (4, 12, 20, 28):
        s.put('bell', start * 4, crash(s.dice), .18)
    s.send('keys', lambda x: hall(x, .9), .2)
    s.send('hands', lambda x: hall(x, .6), .15)
    s.send('tune', lambda x: echo(x, .5 * s.beat, .3, 3) + hall(x, 1.2), .3)
    return s.mix({}), s.mix({'hands': .7}, {'keys', 'bass', 'hands'}), 4


# ---- Quiet Hours: ambient ---------------------------------------------------------------------------------------------------------

def drifting(s, start, bars, name, low=50, gain=.22, bright=1500):
    root, *rest = chord(name, 36)
    s.put('pad', start * 4, strings(root, bars * 4 * s.beat, s.dice, 500, 2.5, 3.5), gain * .8)
    for n in close(rest, low, low + 15):
        s.put('pad', start * 4, strings(n, bars * 4 * s.beat, s.dice, bright, 2.5, 3.5, 8, .1), gain * .55)


def sea(s, much=.05, low=250, high=1600, breath=9.0):
    n = int(s.seconds * SR)
    t = np.arange(n) / SR
    noise = bandpass(s.dice.standard_normal((n, 2)), low, high, 1)
    swell = np.stack([.5 + .5 * np.sin(TAU * t / breath + p) * np.sin(TAU * t / (breath * 1.7)) for p in (0, .8)], 1)
    s.tracks['air'] = (noise * swell ** 2 * much).astype(np.float32)


def quiet_desk(s, long=5.0):
    s.send('pad', lambda x: hall(x, long, 3500), .6)
    s.send('tune', lambda x: hall(x, long, 4500) + .6 * echo(x, 1.5 * s.beat, .5, 6, 2500), .7)
    x = s.mix({'air': 1.0})
    fade = np.minimum(1, np.minimum(np.arange(len(x)), np.arange(len(x))[::-1]) / (3 * SR))
    return x * fade[:, None]


def low_clouds():
    s = Song(60, 25, 109, loose=.02, tail=5.0)
    for i, c in enumerate(['Dbmaj9', 'Bbm9', 'Gbmaj9', 'Ab6'] * 3):
        drifting(s, i * 2, 2, c)
    drifting(s, 24, 1, 'Dbmaj9')
    one = 'F5/3 Ab5/1 Eb5/4 Db5/3 C5/1 F4/4 Bb4/2 Db5/2 F5/4 Eb5/3 C5/1 Ab4/4'
    two = 'Ab5/2 F5/2 C5/4 Db5/2 F5/2 Ab5/3 F5/1 Gb5/3 F5/1 Db5/4 C5/2 Eb5/2 Ab4/4'
    s.play('tune', 8, 'r/1 Ab4/1 C5/1 F5/5', piano, .3)
    s.play('tune', 32, one, piano, .34)
    s.play('tune', 64, two, piano, .34)
    s.play('tune', 96, 'F5/2 Db5/6', piano, .3)
    for i in range(24):
        n = [61, 65, 68, 72, 75, 77][int(s.dice.integers(6))]
        s.put('tune', 34 + i * 2.5, bell(n + 12, 1, s.dice), .05, s.dice.uniform(-.8, .8))
    sea(s, .035, 200, 900, 13.0)
    full = quiet_desk(s, 6.0)
    return full, s.mix({}, {'pad', 'air'}), 6


def night_ferry():
    s = Song(66, 27, 110, loose=.012, tail=5.0)
    for i, c in enumerate(['Em9', 'Cmaj7', 'Gadd9', 'Dsus2'] * 3):
        drifting(s, i * 2, 2, c, 52, .2, 1300)
    drifting(s, 24, 3, 'Em9', 52)
    # A slow engine far below.
    for bar in range(4, 24):
        root = chord(['Em', 'C', 'G', 'D'][bar // 2 % 4], 28)[0]
        for i in range(8):
            s.put('engine', bar * 4 + i / 2, sub_bass(root + (12 if i % 4 == 2 else 0), .4 * s.beat, s.dice), .16 if i % 4 else .24)
        notes = close(chord(['Em9', 'Cmaj7', 'Gadd9', 'Dsus2'][bar // 2 % 4], 48), 64, 78)
        for i in range(8):
            s.put('tune', bar * 4 + i / 2, string(notes[(0, 2, 1, 3, 2, 4, 3, 1)[i] % len(notes)], 1.2 * s.beat, s.dice, 1500., .9), .09, np.sin(bar + i) * .6)
    s.play('tune', 32, 'B4/3 D5/1 G5/3 F#5/1 E5/4 B4/4 D5/3 B4/1 G4/4 A4/2 E5/2 D5/4', electric_piano, .24, hard=.2)
    s.play('tune', 64, 'G5/3 F#5/1 E5/4 E5/2 G5/2 B5/4 A5/3 G5/1 D5/4 E5/2 F#5/2 A4/4', electric_piano, .24, hard=.2)
    # Its horn, once, from the other side of the water.
    for n in (43, 50):
        s.put('horn', 26, lowpass(brass(n, 3.2, s.dice, 700), 600), .1, -.4)
    s.send('horn', lambda x: hall(x, 6, 1500), 1.4)
    sea(s, .05)
    s.duck('pad', 0) if s.kicks else None
    full = quiet_desk(s)
    return full, s.mix({}, {'pad', 'air', 'engine'}), 8


SONGS = {
    'chrome-hours': [('Carbon Skyline', carbon_skyline), ('Static Hearts', static_hearts)],
    'low-tide': [('Paper Lanterns', paper_lanterns), ('Second Cup', second_cup)],
    'rustline': [('Burnt Toast', burnt_toast), ('Fence Season', fence_season)],
    'sol-y-asfalto': [('Plaza Siete', plaza_siete), ('Ventana Abierta', ventana_abierta)],
    'quiet-hours': [('Low Clouds', low_clouds), ('Night Ferry', night_ferry)],
}
