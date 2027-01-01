"""Read-only inspection of the local 1.06 .text snapshot and variable names."""
import argparse
import struct
import re
from pathlib import Path

import capstone
import pefile

BASE = 0x140000000


def inspect(exe, snapshot):
    image = pefile.PE(str(exe), fast_load=True)
    assert image.OPTIONAL_HEADER.ImageBase == BASE
    code = snapshot.read_bytes()
    rust = (Path(__file__).resolve().parents[1] / "src/features/facing_probe/action_reference.rs").read_text(encoding="utf8")
    entry = re.search(r"const CALCULATE: usize = (0x\w+);", rust)[1]
    guards = re.findall(r"\(\s*(CALCULATE|0x\w+),\s*&\[([\s,0-9a-fx]+)\]", rust)
    assert len(guards) == 6
    for label, raw in guards:
        address = int(entry if label == "CALCULATE" else label, 16)
        prefix = bytes(int(n, 0) for n in raw.split(",") if n.strip())
        start = address - BASE - 0x1000
        assert code[start:start+len(prefix)] == prefix, label
    print("Verified reference hook signatures:", len(guards))
    dis = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)

    def name(rva):
        address, = struct.unpack("<Q", image.get_data(rva, 8))
        return image.get_data(address - BASE, 128).decode("utf-16le", errors="replace").split("\0")[0]

    for mode in range(3):
        print(mode, name(0x3b09410 + 24 * mode))
    for index, addr in [(29, 0x140b4b479), (31, 0x140b4b4c3), (33, 0x140b4b50d), (35, 0x140b4b557)]:
        at = addr - BASE - 0x1000
        assert code[at] == 0xe8 and addr + 5 + struct.unpack_from("<i", code, at + 1)[0] == 0x140b4bbb0
        assert struct.unpack_from("<I", code, at - 9)[0] == index
        print(hex(addr), hex(index), name(0x3b08e30 + index * 16))
    for start, end in [(0x140b4aff6, 0x140b4b01c), (0x140b4bda6, 0x140b4bdb8),
                       (0x140b4be24, 0x140b4be3d), (0x140b4bef3, 0x140b4bf82),
                       (0x140b4bff2, 0x140b4c030), (0x140b4c354, 0x140b4c36b)]:
        for i in dis.disasm(code[start-BASE-0x1000:end-BASE-0x1000], start):
            if start == 0x140b4bef3 and not ("[rdi" in i.op_str or "[rbx" in i.op_str):
                continue
            print(hex(i.address), i.mnemonic, i.op_str)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("snapshot", type=Path)
    args = parser.parse_args()
    inspect(args.exe, args.snapshot)
