"""Compare uncompressed Sekiro main menu sprites, following named PlaceObject2 links."""
import argparse
import re
from pathlib import Path


def num(data):
    return int.from_bytes(data, 'little')


def tags(data):
    while data:
        head = num(data[:2])
        size = head & 63
        data = data[2:]
        if size == 63:
            size, data = num(data[:4]), data[4:]
        if size > len(data):
            raise ValueError("truncated tag")
        yield head >> 6, data[:size]
        data = data[size:]
        if not head:
            break


def read(path):
    data = Path(path).read_bytes()
    if data[:3] not in (b'GFX', b'FWS'):
        raise ValueError("expected uncompressed menu")
    top = list(tags(data[12 + (12 + 4 * (data[8] >> 3)) // 8:]))
    sprites = {num(b[:2]): b for k, b in top if k == 39}
    sprites[0] = data[12 + (12 + 4 * (data[8] >> 3)) // 8:]
    print(path, re.findall(rb'BI_SkillPage_v\d+', data))
    return sprites


def links(sprites, key):
    for k, b in tags(sprites[key][4:] if key else sprites[key]):
        if k != 26 or b[0] != 38 or b[5] >> 6:
            continue
        n = (b[5] >> 1) & 31
        end = 5 + (14 + 2*n)//8
        bits = ''.join(f'{x:08b}' for x in b[5:end])
        def coord(i):
            return (int(bits[i:i+n], 2) - (int(bits[i]) << n))/20 if n else 0
        yield b[end:-1].decode('ascii', 'replace'), num(b[3:5]), coord(7), coord(7+n)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base')
    p.add_argument('mod')
    p.add_argument('paths', nargs='*', default=['State_1'])
    args = p.parse_args()
    a, b = read(args.base), read(args.mod)
    print('Changed original sprite IDs:', [i for i in a if i and a[i] != b.get(i)])
    for path in args.paths:
        previous = None
        for s in (a, b):
            key = 0
            for part in path.split('/'):
                key = next(i for name, i, x, y in links(s, key) if name == part)
            if previous != s[key]:
                print(path, key, list(links(s, key)))
            previous = s[key]
