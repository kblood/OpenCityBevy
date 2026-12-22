#!/usr/bin/env python3
"""Packs the web version's spoken lines for this game.

    python tools/pack-voices.py <OpenCity>/public/audio/voices

Needs numpy and soundfile. Reads that folder's manifest.json and its Ogg Opus files (CC0-1.0, see assets/sound/PROVENANCE.md), keeps the
lines that `MEANS` gives a meaning, and writes assets/sound/voices: for each voice one strip of loud lines and one of calm ones in Ogg
Vorbis, which the game can decode, and lines.json, which says where in a strip each line stands. Nothing is played.
"""
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

OUT = Path(__file__).resolve().parent.parent / 'assets' / 'sound' / 'voices'
RATE = 24000
# Between two lines, so that the end of one is never heard before the next.
GAP = int(0.05 * RATE)
# libsndfile: 0 is the best, 1 the smallest; past this the esses start to lisp.
SMALL = 0.85
# What is quieter than this at either end of a line is cut off, but for a little air.
QUIET, AIR = 0.003, int(0.02 * RATE)

# What a line means: the names of `Cue` in crates/oc-contract, by the category of the web version. A dict names single lines instead.
MEANS = {
    'greeting': {'Move along, please.': 'MoveAlong', None: 'Hello'},
    'comment_player': {'Hey there.': 'Hello', "How's it going?": 'Hello'},
    'weather_rain': 'Rain',
    'compliment': 'Thanks',
    'insult_reply': 'Insulted',
    'threaten': {'Last warning.': 'LastWarning', None: 'Threat'},
    'trouble': 'Stare',
    'following_suspicion': 'Followed',
    'call_police': 'CallsPolice',
    'gunfire_panic': 'Panic',
    'flee': {'Help!': 'Help', 'Somebody help me!': 'Help', None: 'LeaveMe'},
    'witness_crime': 'Shocked',
    'comment_armed': 'Armed',
    'bumped': 'Bumped',
    'near_miss': {'This is a sidewalk, genius!': None, None: 'NearMiss'},
    'carjacked': 'Carjacked',
    'pain': {'Officer down!': 'OfficerDown', None: 'Pain'},
    'police_orders': {
        'Police! Stop right there!': 'Stop',
        'Stop! Police!': 'Stop',
        'Drop the weapon!': 'Drop',
        'Hands where I can see them!': 'Hands',
        'Get on the ground!': 'Ground',
    },
    'talk_police_wanted': 'Arrest',
    'talk_open': 'Yes',
    'talk_open_warm': 'Yes',
    'talk_police_open': 'Yes',
    'talk_open_wanted': 'Wanted',
    'talk_refuse': {'Move along.': 'MoveAlong', None: 'Refuses'},
    'talk_no_info': 'NoIdea',
    'talk_threat_comply': 'Surrenders',
    'talk_threat_defy': 'Defies',
    'talk_bye_warm': 'Goodbye',
    'talk_bye_curt': 'Leaves',
    'talk_clerk_open': 'ShopHello',
    'mind_your_business': {"Move along. I won't ask again.": 'MoveAlong'},
}
LOUD = {
    'Pain', 'Panic', 'Help', 'LeaveMe', 'Shocked', 'Armed', 'Bumped', 'NearMiss', 'Carjacked', 'Surrenders', 'Defies', 'Threat', 'Stop',
    'Drop', 'Hands', 'Ground', 'Arrest', 'LastWarning', 'MoveAlong', 'OfficerDown',
}
# Hours of the day at which a line makes sense, from and to; the others fit always.
HOURS = {
    'Morning.': [5, 12],
    'Morning. Anything I can help with?': [5, 12],
    'Afternoon.': [12, 18],
    'Evening.': [17, 24],
}


def meaning(category, text):
    means = MEANS.get(category)
    if isinstance(means, dict):
        return means[text] if text in means else means.get(None)
    return means


def trimmed(wave):
    heard = np.flatnonzero(np.abs(wave) > QUIET)
    return wave[max(heard[0] - AIR, 0) : heard[-1] + AIR]


def write(path, wave):
    with sf.SoundFile(path, 'w', RATE, 1, format='OGG', subtype='VORBIS', compression_level=SMALL) as f:
        # The encoder cannot take a long wave at once.
        for at in range(0, len(wave), 4096):
            f.write(wave[at : at + 4096])


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    source = Path(sys.argv[1])
    manifest = json.loads((source / 'manifest.json').read_text(encoding='utf8'))
    if not manifest['license'].startswith('CC0-1.0 audio'):
        sys.exit(f"not CC0: {manifest['license']}")
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob('*.ogg'):
        old.unlink()
    voices, size = [], 0
    for v in manifest['voices']:
        strips = []
        for kind in ('loud', 'calm'):
            waves, lines, at = [], [], 0
            for category, said in v['lines'].items():
                for line in said:
                    cue, text = meaning(category, line['text']), line['text']
                    if cue is None or (cue in LOUD) != (kind == 'loud') or any(l['text'] == text for l in lines):
                        continue
                    wave, rate = sf.read(source / v['id'] / category / line['file'], dtype='float32')
                    if rate != RATE or wave.ndim != 1:
                        sys.exit(f"{v['id']}/{category}/{line['file']}: {rate} Hz, {wave.ndim} channels")
                    wave = trimmed(wave)
                    lines.append({'cue': cue, 'text': text, 'from': at, 'frames': len(wave)})
                    if text in HOURS:
                        lines[-1]['hours'] = HOURS[text]
                    waves += [wave, np.zeros(GAP, dtype='float32')]
                    at += len(wave) + GAP
            file = f"{v['id']}_{kind}.ogg"
            write(OUT / file, np.concatenate(waves))
            size += (OUT / file).stat().st_size
            strips.append({'file': f'voices/{file}', 'lines': lines})
        voices.append({
            'id': v['id'],
            'woman': v['sex'] == 'female',
            'age': v['age'],
            'build': v['build'],
            'police': 'police' in v['tags'],
            'strips': strips,
        })
    head = json.dumps({'rate': RATE, 'voices': []}, ensure_ascii=False)
    # One line of the file for each spoken line, to be read and compared.
    parts = []
    for v in voices:
        strips = []
        for s in v['strips']:
            lines = ',\n'.join('    ' + json.dumps(l, ensure_ascii=False) for l in s['lines'])
            strips.append(f'   {{"file": {json.dumps(s["file"])}, "lines": [\n{lines}\n   ]}}')
        rest = json.dumps({k: x for k, x in v.items() if k != 'strips'}, ensure_ascii=False)[:-1]
        parts.append(f'  {rest}, "strips": [\n' + ',\n'.join(strips) + '\n  ]}')
    text = head[:-2] + '\n' + ',\n'.join(parts) + '\n]}\n'
    json.loads(text)
    (OUT / 'lines.json').write_text(text, encoding='utf8', newline='\n')
    count = sum(len(s['lines']) for v in voices for s in v['strips'])
    print(f'{count} lines, {len(voices)} voices, {size / 1e6:.2f} MB')


if __name__ == '__main__':
    main()
