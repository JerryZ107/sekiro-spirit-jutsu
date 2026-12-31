"""Measure inventory icon sampling offsets from 16:9 screenshots against a Sekiro menu atlas."""
import argparse
import glob
import io
import xml.etree.ElementTree as ET

import numpy as np
from pathlib import Path
from PIL import Image
from soulstruct.containers import Binder, TPF


def load_atlas(folder):
    layout = Binder.from_path(folder / '01_common.sblytbnd.dcx')
    entries = ET.fromstring(next(e.data for e in layout.entries if e.name == 'SB_In_Game.layout'))
    textures = TPF.from_path(folder / '01_common.tpf.dcx')
    data = next(t.data for t in textures.textures if t.stem.lower() == 'sb_in_game')
    return entries, np.asarray(Image.open(io.BytesIO(data)))


def match(image, atlas, x, y, slot):
    # Score opaque white strokes against the rendered icon, ignoring the cursor tint.
    scale = image.shape[0] / 2160
    left = round((383 + 183 * slot) * scale)
    top = round(396 * scale)
    h, w = round(140 * scale), round(138 * scale)
    observed = image[top:top+h, left:left+w, 1].astype(float)
    observed -= observed.mean()
    rows = (np.arange(h) / scale).round().astype(int) + y
    cols = (np.arange(w) / scale).round().astype(int) + x
    scores = []
    for dx in range(-5, 6):
        strip = atlas[y-65:y+220, cols+dx]
        signal = (strip[:, :, 1].astype(float)-75) * strip[:, :, 3] / 255
        for dy in range(-60, 71):
            sample = signal[rows-y+65+dy]
            sample = sample - sample.mean()
            corr = (observed*sample).mean() / max(1, observed.std()*sample.std())
            scores.append((corr, dx, dy))
    return max(scores)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('screens', nargs='+')
    args = parser.parse_args()
    entries, atlas = load_atlas(args.folder)
    for pattern in args.screens:
        for path in glob.glob(pattern):
            screen = np.asarray(Image.open(path))
            print(Path(path).name, screen.shape)
            for slot, name in enumerate(['Item', 'valuable', 'Material', 'Arm']):
                entry = next(e for e in entries if e.get('name') == 'MENU_TB_' + name + '.png')
                x, y = int(entry.get('x')), int(entry.get('y'))
                score, dx, dy = match(screen, atlas, x, y, slot)
                print(f'{name}: atlas ({x},{y}) offset ({dx},{dy}) correlation {score:.3f}')
