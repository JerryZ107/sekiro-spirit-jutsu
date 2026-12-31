"""Read-only audit of inventory bitmap heights, atlas sampling and a minimal shop correction."""
import argparse
from collections import defaultdict
from pathlib import Path

import numpy as np
from PIL import Image

from compare_menu import num, tags
from measure_menu_uv import load_atlas, match

MAIN = "02_200_mainmenu.gfx"
SHOP = "03_001_shop.gfx"
NAMES = ["MENU_TB_" + s for s in ("Item", "valuable", "Material", "Arm")]


def images(data):
    if data[:3] != b"GFX":
        raise ValueError("expected uncompressed Scaleform data")
    pos = 12 + (12 + 4 * (data[8] >> 3)) // 8
    result = {}
    for kind, body in tags(data[pos:]):
        pos += 6 if num(data[pos:pos+2]) & 63 == 63 else 2
        if kind == 1009:
            name = body[11:11+body[10]].decode("ascii")
            if name in NAMES:
                assert name not in result
                result[name] = (num(body[6:8]), num(body[8:10]), pos+8, body[10:])
        pos += len(body)
    return result


def audit(menu, override, normal, captures):
    sources = {p.name: p for p in menu.glob("*.gfx")}
    if override:
        sources.update({p.name: p for p in override.glob("*.gfx")})
    refs = defaultdict(dict)
    for filename, path in sources.items():
        for name, info in images(path.read_bytes()).items():
            refs[name][filename] = info
    print("GFX files:", len(sources))
    layout, atlas = load_atlas(menu / "hi")
    original = sources[SHOP].read_bytes()
    candidate = bytearray(original)
    for i, name in enumerate(NAMES):
        defs = refs[name]
        print(name, {file: v[:2] for file, v in defs.items()})
        assert set(defs) == ({MAIN, SHOP} if i < 3 else {MAIN})
        w, h, _, key = defs[MAIN]
        entry = next(t for t in layout if t.get("name") == name + ".png")
        x, y, width, height = (int(entry.get(k)) for k in ("x","y","width","height"))
        assert (w, h) == (width, height)
        sw, sh, offset, other = defs.get(SHOP, defs[MAIN])
        assert sw == w and key == other
        if sh != h:
            candidate[offset:offset+2] = h.to_bytes(2, "little")
        # Test a shared vertical scale against the center of the source rectangle.
        expected = (y + h/2) * (h/sh - 1)
        print(f"  predicted shift at center: {expected:.3f} atlas px")
        if normal is not None:
            base = match(normal, atlas, x, y, i)
            for path, screen in captures:
                score, dx, dy = match(screen, atlas, x, y, i)
                print(f"  {path.stem[-5:]} delta={dy-base[2]} error={dy-base[2]-expected:+.3f} "
                      f"correlation={base[0]:.3f}/{score:.3f}")
    corrected = images(bytes(candidate))
    assert all(corrected[k][:2] == refs[k][MAIN][:2] for k in corrected)
    print("In-memory shop byte changes:", [(hex(j), a, b) for j, (a,b) in
                                            enumerate(zip(original,candidate)) if a != b])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("menu", type=Path, help="original loose menu directory with hi atlas")
    parser.add_argument("--override", type=Path, help="effective mod menu directory")
    parser.add_argument("--normal", type=Path)
    parser.add_argument("--affected", nargs="+", type=Path, default=[])
    args = parser.parse_args()
    audit(args.menu, args.override, np.asarray(Image.open(args.normal)) if args.normal else None,
          [(p, np.asarray(Image.open(p))) for p in args.affected])
