#!/usr/bin/env python3
"""Draw docs/quickstart.svg: both halves from above with numbered callouts.

    scripts/quickstart_svg.py <case repo>/output/cad

The geometry (board outline, switches, ports, screen, trackpad) is read from
the case generator's json files, so the picture is the keyboard as built.
"""
import json, sys, os

cad = sys.argv[1]
J = lambda n: json.load(open(os.path.join(cad, n)))
board, hood, pad = J('board-geometry.json'), J('hood-left.json'), J('trackpad-right.json')

S = 3.1            # px per mm
GAP = 34.0         # extra mm between the halves, for the callouts
X0, Y0 = 50.0, 34.0  # mm at the picture's left / top
INK, MUTE, FILL, ACC, DARK = '#1f2933', '#52606d', '#e6e9ee', '#c2410c', '#111827'
KEY = 17.2

def px(x, y, right=False):
    return ((x + (GAP if right else 0) - X0) * S, (y - Y0) * S)

out = []
def rect(x0, y0, x1, y1, right, **kw):
    (a, b), (c, d) = px(x0, y0, right), px(x1, y1, right)
    attr = ' '.join('%s="%s"' % (k.replace('_', '-'), v) for k, v in kw.items())
    out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" %s/>' % (a, b, c - a, d - b, attr))
def text(x, y, s, size=12, fill=INK, anchor='middle', weight='bold'):
    out.append('<text x="%.1f" y="%.1f" font-size="%d" fill="%s" text-anchor="%s" font-weight="%s">%s</text>'
               % (x, y, size, fill, anchor, weight, s))
def badge(x, y, n, r=12):
    out.append('<circle cx="%.1f" cy="%.1f" r="%d" fill="%s" stroke="#ffffff" stroke-width="2"/>' % (x, y, r, ACC))
    text(x, y + 5, n, 14, '#ffffff')

thumbs = {'left': ['Esc', 'Space', 'Tab'], 'right': ['Enter', 'Bksp', 'Del']}
thumb_at = {}
for side in ('left', 'right'):
    r = side == 'right'
    b = board[side]
    out.append('<polygon points="%s" fill="%s" stroke="%s" stroke-width="1.6" stroke-linejoin="round"/>'
               % (' '.join('%.1f,%.1f' % px(x, y, r) for x, y in b['outline']), FILL, INK))
    sw = b['switches']
    th = sorted(sorted(sw, key=lambda s: -s['y'])[:3], key=lambda s: s['x'])
    for s in sw:
        cx, cy = px(s['x'], s['y'], r)
        h = KEY * S / 2
        out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="5" fill="#ffffff" stroke="%s" '
                   'stroke-width="1.1" transform="rotate(%.1f %.1f %.1f)"/>' % (cx - h, cy - h, 2 * h, 2 * h, INK, -s['rot'], cx, cy))
    for s, name in zip(th, thumbs[side]):
        cx, cy = px(s['x'], s['y'], r)
        text(cx, cy + 4, name, 10)
    thumb_at[side] = px(sum(s['x'] for s in th) / 3, max(s['y'] for s in th), r)

# the screen (left) and the trackpad (right); the case files have y up
ox0, oy0, ox1, oy1 = hood['oled']['pcb']
rect(ox0, -oy1, ox1, -oy0, False, rx=3, fill=DARK, stroke=INK)
tx0, ty0, tx1, ty1 = pad['pocket']
hx0, hy0, hx1, hy1 = pad['outer']   # the tray it sits in, which overhangs the board
rect(hx0, -hy1, hx1, -hy0, True, rx=9, fill=FILL, stroke=INK, stroke_width=1.6)
rect(tx0, -ty1, tx1, -ty0, True, rx=8, fill=DARK, stroke=INK)

# USB sockets and slide switches, on the top edge of each half
marks = {}
for side in ('left', 'right'):
    r = side == 'right'
    p = board[side]['ports']
    m, w = p['MCU1'], p['PWR1']
    cx = (m['x0'] + m['x1']) / 2
    top = min(y for _, y in board[side]['outline'] if abs(_ - cx) < 12)
    rect(cx - 4.7, top - 3.2, cx + 4.7, top, r, rx=3, fill=INK)
    rect(w['x0'] + 1.5, w['y0'] + 0.6, w['x1'] - 1.5, w['y0'] + 3.0, r, rx=2, fill=ACC)
    marks[side] = (px(cx, top - 3.2, r), px((w['x0'] + w['x1']) / 2, w['y0'] + 1.8, r))

inward = {'left': 1, 'right': -1}
for side in ('left', 'right'):
    (ux, uy), (sx, sy) = marks[side]
    badge(ux, uy - 16, 1)
    badge(sx + inward[side] * 46, sy + 2, 2)
    out.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="%s" stroke-width="1.5"/>'
               % (sx + inward[side] * 12, sy, sx + inward[side] * 34, sy + 2, ACC))
    tx, ty = thumb_at[side]
    badge(tx, ty + 46, 4)
sx_, sy_ = px((ox0 + ox1) / 2, -(oy0 + oy1) / 2)
badge(sx_, sy_, 3)
px_, py_ = px((tx0 + tx1) / 2, -(ty0 + ty1) / 2, True)
badge(px_, py_, 5)

ys = [y for s in board for _, y in board[s]['outline']]
xs_l = [x for x, _ in board['left']['outline']]
xs_r = [x for x, _ in board['right']['outline']]
base = px(0, max(ys))[1] + 62
text(px(sum(xs_l) / len(xs_l) - 20, 0)[0], base - 22, 'LEFT', 12, MUTE)
text(px(sum(xs_r) / len(xs_r) + 20, 0, True)[0], base - 22, 'RIGHT', 12, MUTE)

legend = [
    ('Charge', 'USB-C on the top edge of each half'),
    ('Switch on', 'slide switch on the top edge under the USB socket, right half first'),
    ('Pair', 'choose "Parix 42" in Bluetooth settings; the screen shows BT1. For USB, plug in the right half'),
    ('Layers', 'hold a thumb key: Space arrows, Bksp numbers, Enter symbols, Esc media, Del F-keys, Tab mouse'),
    ('Trackpad', 'move, tap to click, two fingers to scroll, pinch to zoom'),
]
for i, (head, body) in enumerate(legend):
    y = base + 14 + i * 21
    out.append('<circle cx="60.0" cy="%.1f" r="9" fill="%s"/>' % (y, ACC))
    text(60, y + 4, str(i + 1), 11, '#ffffff')
    text(78, y + 4, head, 13, INK, 'start')
    text(160, y + 4, body, 13, MUTE, 'start', 'normal')

W = px(max(xs_r), 0, True)[0] + 30
H = base + 14 + len(legend) * 21 + 6
svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="%d" height="%d" '
       'font-family="Helvetica, Arial, sans-serif">\n<rect width="100%%" height="100%%" fill="#ffffff"/>\n%s\n</svg>\n'
       % (W, H, W, H, '\n'.join(out)))
dst = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'docs', 'quickstart.svg')
open(dst, 'w').write(svg)
print('wrote', os.path.normpath(dst), W, H)
