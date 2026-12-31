"""Read-only size and duplication audit for Spirit Jutsu installers."""
import argparse
import collections
import hashlib
import io
import pathlib
import struct
import zipfile
import zlib


def bundle(data):
    # .NET single-file bundle v6, BinaryWriter length-prefixed strings
    stream = io.BytesIO(data)
    def read(fmt):
        return struct.unpack(fmt, stream.read(struct.calcsize(fmt)))
    def string():
        length = shift = 0
        while True:
            byte, = read("B")
            length |= (byte & 127) << shift
            if byte < 128:
                return stream.read(length).decode()
            shift += 7
            if shift > 28:
                raise ValueError("Invalid string length")
    marker = data.index(bytes.fromhex("8b1202b96a612038"))
    stream.seek(struct.unpack_from("<Q", data, marker - 8)[0])
    major, minor, count = read("<III")
    print("Bundle", major, minor, count)
    if major != 6:
        raise ValueError("Unsupported bundle version")
    string()
    read("<5Q")
    for _ in range(count):
        offset, size, compressed, kind = read("<QQQB")
        name = string()
        raw = data[offset:offset + (compressed or size)]
        content = zlib.decompress(raw, -15) if compressed else raw
        if len(content) != size:
            raise ValueError(name)
        yield name, len(raw), content


def check_imports(name, data):
    """Optional developer check. pefile is never shipped to players."""
    if not data.startswith(b"MZ"):
        return
    import pefile
    with pefile.PE(data=data, fast_load=True) as pe:
        pe.parse_data_directories(directories=[1, 13])
        for table in ("DIRECTORY_ENTRY_IMPORT", "DIRECTORY_ENTRY_DELAY_IMPORT"):
            for entry in getattr(pe, table, []):
                if entry.dll.lower().startswith((b"vcruntime", b"msvcp", b"python", b"pwsh")):
                    raise ValueError(f"{name} imports {entry.dll!r}")


def audit(path, standalone=False):
    sizes = collections.Counter()
    seen = {}
    with zipfile.ZipFile(path) as archive:
        entries = archive.infolist()
        print(path, path.stat().st_size, "entries", len(entries),
              "duplicate paths", len(entries)-len(set(archive.namelist())))
        for entry in entries:
            name = entry.filename
            key = name.split('/')[0] if '/' in name or name == "AshinaStep.exe" else "other"
            sizes[key] += entry.compress_size
            data = archive.read(entry)
            if standalone:
                if name.startswith("shell/") or (name.endswith(".ps1") and name != "auto_alt_tab.ps1"):
                    raise ValueError(f"Unexpected installer dependency: {name}")
                check_imports(name, data)
            digest = hashlib.sha256(data).digest()
            if digest in seen:
                sizes["duplicate bytes (outer ZIP)"] += entry.compress_size
            seen[digest] = name
        matches = collections.Counter()
        inner = set()
        for name, packed, content in bundle(archive.read("AshinaStep.exe")):
            shell = "shell/" + name
            if shell in archive.NameToInfo:
                group = "identical" if archive.read(shell) == content else "same name only"
                matches[group] += 1
                sizes["inner stored bytes: " + group] += packed
            inner.add(name)
            if standalone:
                check_imports(name, content)
        if standalone:
            missing = {"System.Private.CoreLib.dll", "AshinaStep.dll", "SoulsFormats.dll"} - inner
            if missing:
                raise ValueError(f"Missing bundled assemblies: {missing}")
            print("Standalone payload and import checks passed")
        print(matches)
        for key, size in sizes.items():
            print(key, size, round(size / 2**20, 3), "MiB")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=pathlib.Path, nargs="?", default="dist/SpiritJutsu-Setup.exe")
    parser.add_argument("--standalone", action="store_true", help="Check bundled dependencies (requires pefile)")
    args = parser.parse_args()
    audit(args.path, args.standalone)
