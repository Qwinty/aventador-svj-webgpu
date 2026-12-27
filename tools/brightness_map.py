"""python tools/brightness_map.py CAPTURE OUT.jpg [cam,cam]: where real time is brighter or darker than the path tracer.

CAPTURE is a folder of tools/capture.py with both modes, not a draft. Prints per camera the mean difference and the six
places that differ most (x,y: real time/path traced, levels of 255). OUT: real time, path traced, and the difference
after a blur that removes noise and edges (red: real time brighter, blue: darker, full colour at 40 levels)."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

src, out = Path(sys.argv[1]), Path(sys.argv[2])
cams = sys.argv[3].split(',') if len(sys.argv) > 3 else sorted(p.name.split('.')[0] for p in src.glob('*.pathtrace.png'))
W, H, K = 640, 360, 24
rows = []
for cam in cams:
    pics = [Image.open(src / f'{cam}.{m}.png').convert('RGB') for m in ('realtime', 'pathtrace')]
    lum = [np.asarray(p, dtype=np.float32) @ np.float32([0.2126, 0.7152, 0.0722]) for p in pics]
    cells = [a[:1080 // K * K, :1920 // K * K].reshape(1080 // K, K, 1920 // K, K).mean((1, 3)) for a in lum]
    d = cells[0] - cells[1]
    lit = np.maximum(*cells) > 4
    order = np.argsort(-np.abs(d).ravel())
    spots, used = [], []
    for i in order:
        y, x = divmod(int(i), d.shape[1])
        if all(abs(x - u) + abs(y - v) > 5 for u, v in used):
            used.append((x, y))
            spots.append(f'{x * K + K // 2},{y * K + K // 2}: {cells[0][y, x]:.0f}/{cells[1][y, x]:.0f}')
        if len(spots) == 6:
            break
    print(f'{cam:14} mean of lit cells {d[lit].mean():+5.1f}  typical |d| {np.abs(d[lit]).mean():4.1f}  over 10 levels {100 * (np.abs(d[lit]) > 10).mean():4.1f} %   ' + '  '.join(spots))
    soft = [np.asarray(Image.fromarray(a).resize((W // 4, H // 4), Image.BOX).resize((W, H), Image.BICUBIC)) for a in lum]
    e = np.clip((soft[0] - soft[1]) / 40, -1, 1)
    base = soft[1] * 0.25
    m = np.stack([base + 230 * np.maximum(e, 0), base, base + 230 * np.maximum(-e, 0)], -1).clip(0, 255).astype(np.uint8)
    row = Image.new('RGB', (3 * W, H))
    for k, p in enumerate([*(q.resize((W, H), Image.LANCZOS) for q in pics), Image.fromarray(m)]):
        row.paste(p, (k * W, 0))
    ImageDraw.Draw(row).text((8, 6), cam + '   real time | path traced | red: real time brighter, blue: darker', fill='yellow')
    rows.append(row)
sheet = Image.new('RGB', (3 * W, H * len(rows)))
for i, r in enumerate(rows):
    sheet.paste(r, (0, i * H))
sheet.save(out, quality=92)
