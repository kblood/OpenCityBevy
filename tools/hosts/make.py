"""Lets the hosts of the radio read lines.json, and writes one strip for each with its lines one after the other, and hosts.json.

    python tools/hosts/make.py --models <folder with kokoro-v1.0.onnx and voices-v1.0.bin> [--only low-tide] [--jobs 3]

The speech model is Kokoro-82M (weights and stock voices Apache-2.0) through kokoro-onnx (MIT), on the processor. Each host is a blend of
its stock voices; nobody's voice is copied. Needs kokoro-onnx, soundfile, pyloudnorm, numpy and scipy. Nothing is played."""
import argparse
import json
import sys
import time
import unicodedata
from concurrent.futures import ProcessPoolExecutor
from fractions import Fraction
from pathlib import Path

import numpy as np
import soundfile
from scipy.signal import butter, resample_poly, sosfilt

HERE = Path(__file__).resolve().parent
RADIO = HERE.parents[1] / 'assets/sound/radio'
RATE = 24000
LOUD = -17.5
PEAK = .89
GAP = int(.05 * RATE)
SMALL = .92


def lines_of(host):
    """Everything a host can say: what it is about, the song, weather or deed, the hours, and the words."""
    for about in ('after', 'next'):
        for song, text in host[about].items():
            yield dict(about=about, of=song), text
    for about in ('ident', 'chat'):
        for text in host[about]:
            yield dict(about=about), text
    for start, end, text in host['hour']:
        yield dict(about='hour', hours=[start, end]), text
    for about in ('sky', 'deed'):
        for of, texts in host[about].items():
            for text in texts:
                yield dict(about=about, of=of), text


def plain(text):
    """As the game's font can write it."""
    return ''.join(c for c in unicodedata.normalize('NFKD', text) if c.isascii())


def trim(x):
    loud = np.abs(x) > np.abs(x).max() * 10 ** (-40 / 20)
    a, b = np.argmax(loud), len(x) - np.argmax(loud[::-1])
    x = x[max(0, a - int(.03 * RATE)):b + int(.06 * RATE)].copy()
    fade = int(.012 * RATE)
    x[:fade] *= np.linspace(0, 1, fade)
    x[-fade:] *= np.linspace(1, 0, fade)
    return x


def read(job):
    station, host, models, threads = job
    import onnxruntime
    import pyloudnorm
    from kokoro_onnx import Kokoro
    began = time.time()
    options = onnxruntime.SessionOptions()
    options.intra_op_num_threads = threads
    session = onnxruntime.InferenceSession(str(Path(models) / 'kokoro-v1.0.onnx'), options, providers=['CPUExecutionProvider'])
    kokoro = Kokoro.from_session(session, str(Path(models) / 'voices-v1.0.bin'))
    how = host['voice']
    style = sum(kokoro.get_voice_style(name) * much for name, much in how['mix'].items())
    ratio = Fraction(1 / how['pitch']).limit_denominator(100)
    meter = pyloudnorm.Meter(RATE)
    strip, lines, at = [], [], 0
    for line, text in lines_of(host):
        spanish = text.startswith('es:')
        text = text.removeprefix('es:')
        x, rate = kokoro.create(text, voice=style, speed=how['speed'] / how['pitch'], lang='es' if spanish else 'en-us')
        assert rate == RATE
        x = resample_poly(np.asarray(x, np.float64), ratio.numerator, ratio.denominator)
        # As a studio does it: nothing below the voice, a little more of its presence, and its peaks held.
        x = sosfilt(butter(2, 75, 'high', fs=RATE, output='sos'), x)
        x = x + .25 * sosfilt(butter(1, [2500, 6000], 'band', fs=RATE, output='sos'), x)
        x = trim(x)
        long = np.concatenate([x, np.zeros(max(0, int(.45 * RATE) - len(x)))])
        for _ in range(3):
            gain = 10 ** ((LOUD - meter.integrated_loudness(long)) / 20)
            x, long = x * gain, long * gain
            for wave in (x, long):
                over = np.abs(wave) > .5
                wave[over] = np.sign(wave[over]) * (.5 + (PEAK - .5) * np.tanh((np.abs(wave[over]) - .5) / (PEAK - .5)))
        lines.append(line | {'text': plain(text), 'from': at, 'frames': len(x)})
        strip += [x, np.zeros(GAP)]
        at += len(x) + GAP
    strip = np.concatenate(strip).astype(np.float32)
    path = RADIO / f'hosts/{station}.ogg'
    path.parent.mkdir(exist_ok=True)
    with soundfile.SoundFile(path, 'w', RATE, 1, format='OGG', subtype='VORBIS', compression_level=SMALL) as f:
        for i in range(0, len(strip), 65536):
            f.write(strip[i:i + 65536])
    return station, lines, len(strip) / RATE, path.stat().st_size, time.time() - began


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--models', required=True)
    args.add_argument('--only', default='')
    args.add_argument('--jobs', type=int, default=3)
    args.add_argument('--threads', type=int, default=3)
    args = args.parse_args()
    if sys.platform == 'win32':
        # Whoever works at this computer goes first.
        import ctypes
        ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x4000)
    book = json.loads((HERE / 'lines.json').read_text('utf8'))
    hosts = {k: v for k, v in book.items() if not k.startswith('_')}
    path = RADIO / 'hosts.json'
    out = json.loads(path.read_text('utf8'))['hosts'] if path.exists() else {}
    only = set(filter(None, args.only.split(',')))
    jobs = [(k, v, args.models, args.threads) for k, v in hosts.items() if not only or k in only]
    with ProcessPoolExecutor(args.jobs) as pool:
        for station, lines, seconds, size, took in pool.map(read, jobs):
            longest = max(lines, key=lambda l: l['frames'])
            print(f'{station:14} {len(lines)} lines, {seconds:.0f} s, {size / 1e6:.2f} MB, read in {took:.0f} s; '
                  f'the longest takes {longest["frames"] / RATE:.1f} s: {longest["text"]}', flush=True)
            out[station] = {'file': f'hosts/{station}.ogg', 'lines': lines}
    rows = []
    for station in hosts:
        if station in out:
            each = ',\n'.join('   ' + json.dumps(line, ensure_ascii=False) for line in out[station]['lines'])
            rows.append(f' "{station}": {{"file": "{out[station]["file"]}", "lines": [\n{each}\n ]}}')
    text = f'{{"rate": {RATE}, "hosts": {{\n' + ',\n'.join(rows) + '\n}}\n'
    json.loads(text)
    path.write_text(text, 'utf8', newline='\n')


if __name__ == '__main__':
    main()
