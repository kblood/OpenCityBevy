"""Renders our own songs and what the hosts speak over, and writes them down in stations.json.

    python tools/songs/make.py [--only carbon-skyline,night-ferry] [--jobs 4]

Needs numpy, scipy, soundfile and pyloudnorm. The same notes and seeds give the same songs. Nothing is played."""
import argparse
import json
import sys
import time
import traceback
from concurrent.futures import ProcessPoolExecutor, as_completed
from pathlib import Path

import numpy as np
import soundfile

sys.path.insert(0, str(Path(__file__).parent))
from band import SR, Song, master  # noqa: E402
from songs import SONGS  # noqa: E402

RADIO = Path(__file__).resolve().parents[2] / 'assets/sound/radio'
LOUD = -16.0
# A host has this many seconds between two songs; the music under the words is this loud.
BREAK = 15.0
UNDER = -27.0
SMALL = .9


def slug(title):
    return title.lower().replace(' ', '-')


def write(path, wave, small=SMALL):
    path.parent.mkdir(parents=True, exist_ok=True)
    with soundfile.SoundFile(path, 'w', SR, wave.shape[1], format='OGG', subtype='VORBIS', compression_level=small) as f:
        for i in range(0, len(wave), 65536):
            f.write(wave[i:i + 65536].astype(np.float32))


def fades(wave, start, end):
    n = len(wave)
    t = np.arange(n) / SR
    return wave * (np.minimum(1, t / start) * np.minimum(1, (n / SR - t) / end))[:, None]


def render(job):
    station, title, first, masters = job
    began = time.time()
    make = dict(SONGS[station])[title]
    tempo = {}
    # How long a bar takes is known only inside: listen in.
    init = Song.__init__
    def noted(self, bpm, *a, **k):
        init(self, bpm, *a, **k)
        tempo.update(bar=240 / bpm, song=self)
    Song.__init__ = noted
    try:
        full, bed, bar = make()
    finally:
        Song.__init__ = init
    full = master(full, LOUD)
    # No silence at the end, which would be heard as a gap.
    loud = np.abs(full).max(1) > .004
    full = full[:min(len(full), len(full) - int(np.argmax(loud[::-1])) + int(.1 * SR))]
    full = fades(full, .004, .4)
    write(RADIO / f'tracks/{station}/{slug(title)}.ogg', full)
    if first:
        i = int(bar * tempo['bar'] * SR)
        bed = fades(master(bed[i:i + int(BREAK * SR)].copy(), UNDER, .3), .25, 1.2)
        write(RADIO / f'beds/{station}.ogg', bed)
    if masters:
        Path(masters).mkdir(parents=True, exist_ok=True)
        soundfile.write(Path(masters) / f'{slug(title)}.flac', full, SR)
    return station, title, round(len(full) / SR, 3), float(np.abs(full).max()), time.time() - began, tempo['song'].report


def step_back():
    """Whoever works at this computer goes first; the jobs inherit it."""
    if sys.platform == 'win32':
        import ctypes
        ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x4000)


def main():
    step_back()
    args = argparse.ArgumentParser()
    args.add_argument('--only', default='')
    args.add_argument('--jobs', type=int, default=4)
    args.add_argument('--masters', default='', help='a folder for the songs without loss')
    args = args.parse_args()
    only = set(filter(None, args.only.split(',')))
    jobs = [(s, t, i == 0, args.masters) for s, songs in SONGS.items() for i, (t, _) in enumerate(songs) if not only or slug(t) in only]
    path = RADIO / 'stations.json'
    book = json.loads(path.read_text('utf8'))
    with ProcessPoolExecutor(args.jobs) as pool:
        for done in as_completed([pool.submit(render, job) for job in jobs]):
            try:
                station, title, seconds, peak, took, report = done.result()
            except Exception:
                traceback.print_exc()
                continue
            print(f'{station:14} {title:18} {seconds:7.2f} s, peak {peak:.2f}, made in {took:.0f} s; dB: {report}', flush=True)
            entry = next(s for s in book['stations'] if s['id'] == station)
            file = f'tracks/{station}/{slug(title)}.ogg'
            entry['tracks'] = [t for t in entry['tracks'] if t['file'] != file] + [{'title': title, 'file': file, 'seconds': seconds}]
            entry['bed'] = f'beds/{station}.ogg'
    # In the order in which they are written down, whichever was ready first.
    for entry in book['stations']:
        new = [f"tracks/{entry['id']}/{slug(t)}.ogg" for t, _ in SONGS[entry['id']]]
        entry['tracks'].sort(key=lambda t: new.index(t['file']) if t['file'] in new else -1)
    book['break_seconds'] = BREAK
    path.write_text(json.dumps(book, indent=2, ensure_ascii=False) + '\n', 'utf8', newline='\n')


if __name__ == '__main__':
    main()
