# python build.py <list.json> <page folder> [listen.exe] : the listening page of a list of sounds. Writes files, plays nothing.
# Without the last argument it calls `cargo run` for the example `listen`. Run it in this folder; needs numpy and soundfile.
import base64, io, json, pathlib, re, subprocess, sys, tempfile
import numpy as np, soundfile as sf
here = pathlib.Path(__file__).parent; root = here.parents[2]
rows = json.loads((here / sys.argv[1]).read_text('utf-8')); out = pathlib.Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
tool = sys.argv[3:4] or ['cargo', 'run', '-q', '--release', '-j', '4', '-p', 'oc-sound', '--example', 'listen', '--']
with tempfile.TemporaryDirectory() as t:
    tmp = pathlib.Path(t)
    # The recordings that a shot also needs, first take of each.
    for name, file in re.findall(r'"(\w+)", Files\("(guns/[^"]+)"', (here.parent / 'src/table.rs').read_text('utf-8')):
        x, rate = sf.read(root / 'assets/sound' / file.replace('#', '1'), always_2d=True)
        sf.write(tmp / f'{name}.wav', x.mean(axis=1), rate, 'PCM_16')
    subprocess.run([*tool, str(here / sys.argv[1]), str(tmp), str(tmp / 'out')], check=True, cwd=root)
    loops = {}
    for r in rows:
        x, rate = sf.read(tmp / 'out' / f"{r['id']}.wav", dtype='float32')
        db = lambda a: 10 * np.log10(max(1e-12, float((a ** 2).mean())))
        assert rate == 48000 and np.isfinite(x).all() and abs(x).max() > 0.004, r['id']
        text = f"{r['id']:16} {len(x) / rate:5.2f} s  peak {abs(x).max():.3f}  {db(x):6.1f} dB"
        (out / f"{r['id']}.wav").write_bytes((tmp / 'out' / f"{r['id']}.wav").read_bytes())
        one = tmp / 'out' / f"{r['id']}-loop.wav"
        if one.exists():
            y, _ = sf.read(one, dtype='int16')
            # In a script beside the page: a page opened from a folder may not read other files, and a player leaves a gap.
            f = io.BytesIO(); sf.write(f, y, rate, format='FLAC', subtype='PCM_16')
            loops[r['id']] = base64.b64encode(f.getvalue()).decode()
            z = y.astype(np.float64) / 32768
            step = abs(np.diff(z)); text += f"  one round {len(y) / rate:.2f} s, seam {abs(z[0] - z[-1]):.4f} (steps within: 99.9 % under {np.quantile(step, .999):.4f})"
        print(text)
(out / 'loops.js').write_text('const LOOPS = ' + json.dumps(loops) + ';\n', 'utf-8', newline='\n')
data = [dict({k: r[k] for k in ('id', 'group', 'title', 'note', 'ask') if k in r}, file=r['id'] + '.wav', loop=r['id'] in loops, far=r.get('far', 0)) for r in rows]
page = (here / 'page.html').read_text('utf-8')
assert page.count('/*SOUNDS*/') == 1
(out / 'index.html').write_text(page.replace('/*SOUNDS*/', json.dumps(data, ensure_ascii=False, indent=0)), 'utf-8', newline='\n')
print(len(rows), 'sounds', round(sum(f.stat().st_size for f in out.iterdir()) / 1e6, 1), 'MB')
