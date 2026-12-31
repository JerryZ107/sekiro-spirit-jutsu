"""Check deployed menu texture relocation against the supplied source atlas and captures."""
import argparse
import glob
import io
import xml.etree.ElementTree as ET
from pathlib import Path

import numpy as np
from PIL import Image
from soulstruct.containers import Binder, TPF
from measure_menu_uv import match


def read(folder):
    binder = Binder.from_path(folder / '01_common.sblytbnd.dcx')
    tpf = TPF.from_path(folder / '01_common.tpf.dcx')
    entries, sheets = {}, {}
    for e in binder.entries:
        root = ET.fromstring(e.data)
        stem = Path(root.get('imagePath')).stem
        for item in root:
            key = item.get('name')
            if not key.startswith("MENU_TB_"):
                key = (stem, key, len([k for k in entries if isinstance(k, tuple) and k[:2] == (stem, key)]))
            entries[key] = (stem, item.attrib)
    for texture in tpf.textures:
        sheets[texture.stem] = texture.data
    return entries, sheets


def verify(base, mod, screens):
    a, src = read(base)
    b, dst = read(mod)
    assert src.keys() == dst.keys() and a.keys() == b.keys()
    assert [k for k in src if src[k] != dst[k]] == ['SB_Boss_02']
    tabs = ['MENU_TB_' + k + '.png' for k in ['Item', 'valuable', 'Material']]
    assert {k for k in a if a[k] != b[k]} == set(tabs)
    atlas = np.asarray(Image.open(io.BytesIO(src['SB_In_Game'])))
    new = np.asarray(Image.open(io.BytesIO(dst['SB_Boss_02'])))
    old = np.asarray(Image.open(io.BytesIO(src['SB_Boss_02'])))
    delta = np.any(new != old, axis=2)
    for key in tabs:
        assert a[key][0] == 'SB_In_Game' and b[key][0] == 'SB_Boss_02'
        x, y = (int(a[key][1][k]) for k in ('x','y'))
        u, v = (int(b[key][1][k]) for k in ('x','y'))
        assert np.array_equal(atlas[y:y+142,x:x+140], new[v:v+142,u:u+140])
        delta[4:148,u-2:u+142] = False
        print(key, (x,y), '->', (u,v), 'identical RGBA')
    assert not delta.any()
    print(len(a), 'layout names,', len(src), 'textures, no unrelated pixel changes')
    for pattern in screens:
        for path in glob.glob(pattern):
            screen = np.asarray(Image.open(path))
            for i, key in enumerate(tabs):
                x,y = (int(a[key][1][k]) for k in ('x','y'))
                v = int(b[key][1]['y'])
                score, dx, dy = match(screen, atlas, x, y, i)
                assert score > .85
                print(Path(path).stem[-5:], key, dy-1, 'proportional model only:', round((dy-1)*v/y,3))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('mod', type=Path)
    p.add_argument('screens', nargs='*')
    args = p.parse_args()
    verify(args.base, args.mod, args.screens)
