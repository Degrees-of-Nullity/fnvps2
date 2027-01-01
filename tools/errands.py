#!/usr/bin/env python3
"""Gives a disc other errands for its player of code (runtime/play/bot.h), without making the disc again. It must have ERRANDS.DAT already.

  errands.py <playcheck.exe> <image.iso> <errands.txt> <out.iso>
"""
import shutil, struct, subprocess, sys
from pathlib import Path

SECTOR = 2048
NAME = b"ERRANDS.DAT;1"


def put(playcheck, image, errands, out):
    data = Path(out).with_suffix(".dat")
    subprocess.run([playcheck, "errands", errands, data], check=True)
    new = data.read_bytes()
    data.unlink()
    shutil.copyfile(image, out)
    with open(out, "r+b") as f:
        f.seek(16 * SECTOR)
        root = f.read(SECTOR)[156:190]
        at, size = struct.unpack_from("<I", root, 2)[0] * SECTOR, struct.unpack_from("<I", root, 10)[0]
        f.seek(at)
        records = f.read(size)
        i = records.find(bytes([len(NAME)]) + NAME) - 32
        if i < 0: sys.exit("no ERRANDS.DAT on this disc")
        start, old = struct.unpack_from("<I", records, i + 2)[0], struct.unpack_from("<I", records, i + 10)[0]
        if len(new) > -(-old // SECTOR) * SECTOR: sys.exit("too many errands for the place that they have on this disc")
        f.seek(start * SECTOR)
        f.write(new.ljust(-(-old // SECTOR) * SECTOR, b"\0"))
        f.seek(at + i + 10)
        f.write(struct.pack("<I", len(new)) + struct.pack(">I", len(new)))


if __name__ == "__main__":
    if len(sys.argv) != 5: sys.exit(__doc__)
    put(*sys.argv[1:])
