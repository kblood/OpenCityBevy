# python build.py <wav folder> <folder of the first page> : makes play-8/ beside the first page. Reads and writes files, plays nothing.
# The WAV files and list.json come from the test `listening_page` (src/plugin/tests/listen.rs).
import json, sys, pathlib, numpy as np, soundfile as sf
from concurrent.futures import ThreadPoolExecutor
src = pathlib.Path(sys.argv[1]); old = pathlib.Path(sys.argv[2]); out = old / 'play-8'
out.mkdir(exist_ok=True)
FAR = 'Langt væk og bag husene'
far = {
 'maal-pistol-25-hus': ('fjern-pistol-30', 'Pistol på den anden side af husene', 'Cirka 30 meter væk'),
 'maal-pistol-250-hus': ('fjern-pistol-250', 'Pistol langt væk, bag husene', '250 meter væk'),
 'maal-riffel-250': ('fjern-riffel-250', 'Riffel langt nede ad gaden', '250 meter væk'),
 'maal-haglgevaer-250': ('fjern-haglgevaer-250', 'Haglgevær langt nede ad gaden', '250 meter væk'),
 'maal-sirene-100-hus': ('fjern-sirene-100', 'Sirene bag husene', '100 meter væk'),
 'maal-sirene-200-hus': ('fjern-sirene-200', 'Sirene længere væk, bag husene', '200 meter væk'),
 'maal-sirene-300-hus': ('fjern-sirene-300', 'Sirene meget langt væk, bag husene', '300 meter væk'),
 'maal-sirene-200-i-bil': ('fjern-sirene-200-bil', 'Sirene bag husene, hørt inde fra en bil', '200 meter væk'),
 'maal-eksplosion-250-hus': ('fjern-eksplosion-250', 'Eksplosion bag husene', '250 meter væk'),
 'maal-eksplosion-600-hus': ('fjern-eksplosion-600', 'Eksplosion i en anden bydel', '600 meter væk'),
}
takes = json.loads((src / 'list.json').read_text('utf-8'))
main, extra = [], []
for t in takes:
    t = dict(t, wav=t['id'])
    if t['id'].startswith('maal-'):
        t['id'], t['title'], t['note'] = far[t['id']]; t['group'] = FAR; extra.append(t)
    else: main.append(t)
at = max(i for i, t in enumerate(main) if t['group'] == 'Politi') + 1
rows = main[:at] + extra + main[at:]
def one(t):
    x, rate = sf.read(src / f"{t['wav']}.wav", dtype='float32', always_2d=True)
    file = out / f"{t['id']}.mp3"
    sf.write(file, x, rate, format='MP3', subtype='MPEG_LAYER_III', bitrate_mode='CONSTANT', compression_level=0.0)
    y, r2 = sf.read(file, dtype='float32', always_2d=True)
    assert r2 == rate == 48000 and y.shape == x.shape, t['id']
    db = lambda a: 10 * np.log10(max(1e-12, float((a ** 2).mean())))
    row = dict(t, file=file.name, seconds=len(y) / rate, peak=float(abs(y).max()), db=db(y), wavdb=db(x), miss=db(y - x) - db(x))
    before = old / f"{t['id']}.flac"
    if before.exists():
        o, _ = sf.read(before, dtype='float32', always_2d=True)
        row['old'] = db(o) - db(x)
        row['same'] = o.shape == x.shape and db(o - x) - db(x)
    return row
with ThreadPoolExecutor(4) as pool: rows = list(pool.map(one, rows))
json.dump(rows, open('rows.json', 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
changed = json.load(open('changed.json', encoding='utf-8')) if pathlib.Path('changed.json').exists() else {}
for r in rows:
    if r['id'] in changed: r['note'] = '. '.join(p for p in (changed[r['id']], r['note']) if p)
names = {r['file'] for r in rows}
assert len(names) == len(rows)
page = (old / 'index.html').read_text('utf-8')
a = page.index('const SOUNDS = '); b = page.index('const CHOICES')
data = json.dumps([{k: r[k] for k in ('id', 'group', 'title', 'note', 'file')} for r in rows], ensure_ascii=False, indent=0)
page = page[:a] + 'const SOUNDS = ' + data + ';\n' + page[b:]
def swap(x, y):
    global page
    assert page.count(x) == 1, (page.count(x), x); page = page.replace(x, y)
swap("const KEY = 'opencity-lyde';", "const KEY = 'opencity-lyde-play-8';")
swap('<title>OpenCity: lyt til lydene</title>', '<title>OpenCity play-8: lyt til de nye lyde</title>')
swap('<h1>Lyt til lydene i OpenCity</h1>\n', '<h1>Lyt til de nye lyde i OpenCity, play-8</h1>\n' + (pathlib.Path('intro.html').read_text('utf-8') if pathlib.Path('intro.html').exists() else ''))
swap("'OpenCity-lyde: '", "'OpenCity-lyde, play-8: '")
(out / 'index.html').write_text(page, 'utf-8', newline='\n')
g = None
for r in rows:
    if r['group'] != g: g = r['group']; print('##', g)
    print(f"{r['id']:24} {r['seconds']:5.1f}s peak {r['peak']:.3f} {r['db']:6.1f} dB  mp3-diff {r['miss']:6.1f}  old {r.get('old', 0):+5.1f} dB, difference {r.get('same', 'new')}")
print(len(rows), 'sounds', round(sum(f.stat().st_size for f in out.iterdir()) / 1e6, 1), 'MB')
