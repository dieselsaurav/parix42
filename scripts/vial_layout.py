#!/usr/bin/env python3
"""Write Vial's picture of the keyboard (config/vial.json, layouts.keymap)
from config/layout.json, so Vial shows the keys where they are on the PCB.

One row per key, each with its own rotation origin, so no key's place
depends on the one before it.  Run after changing config/layout.json.
"""
import json, re, pathlib

root = pathlib.Path(__file__).resolve().parent.parent
keys = json.loads((root / 'config/layout.json').read_text())['layouts']['LAYOUT']['layout']
toml = (root / 'config/keyboard.toml').read_text()
block = re.search(r'\[layout\].*?map = """(.*?)"""', toml, re.S).group(1)
matrix = re.findall(r'\((\d+),(\d+)', block)
assert len(matrix) == len(keys), (len(matrix), len(keys))

n = lambda v: int(v) if float(v).is_integer() else round(v, 3)
rows = []
for (r, c), k in zip(matrix, keys):
    rx, ry = k.get('rx', 0), k.get('ry', 0)
    p = {'r': n(k.get('r', 0)), 'rx': n(rx), 'ry': n(ry),
         'x': n(k['x'] - rx), 'y': n(k['y'] - ry)}
    for d in ('w', 'h'):
        if k.get(d, 1) != 1:
            p[d] = n(k[d])
    rows.append([p, f'{r},{c}'])

path = root / 'config/vial.json'
vial = json.loads(path.read_text())
vial['layouts'] = {'keymap': rows}
path.write_text(json.dumps(vial, indent=4) + '\n')
print(f'{len(rows)} keys written to {path}')
