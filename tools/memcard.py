#!/usr/bin/env python3
"""Memory cards of the test emulator, as files of 8,650,752 bytes: makes an empty formatted one and shows what is on one. It knows the
file system from its public description (Ross Ridge, "PlayStation 2 Memory Card File System") and shares no code with the engine or with the
driver that writes the card, so it checks both.

  memcard.py format <card.ps2> [KiB]       writes an empty card over the file; with so much room, the rest is taken
  memcard.py list <card.ps2>               folders and files, free KiB; says what is wrong with the card
  memcard.py read <card.ps2> <folder/file> <to>
"""
import struct, sys

PAGE, SPARE, PAGES, PER_CLUSTER, CLUSTERS = 512, 16, 16384, 2, 8192
MAGIC = b"Sony PS2 Memory Card Format "
FIRST_FAT, FIRST, LAST = 9, 41, 8135  # the table of the table is at 8; FIRST: of files; LAST: how many clusters those have
FREE, END, USED = 0x7FFFFFFF, 0xFFFFFFFF, 0x80000000
EXISTS, FOLDER = 0x8000, 0x20

ODD = [bin(b).count("1") & 1 for b in range(256)]
COLUMNS = [sum(ODD[b & m] << i for i, m in enumerate((0x55, 0x33, 0x0F, 0x00, 0xAA, 0xCC, 0xF0))) for b in range(256)]


def spare(page):
    """The numbers from which the console mends one wrong bit in each 128 bytes."""
    out = b""
    for at in range(0, PAGE, 128):
        column, even, odd = 0x77, 0x7F, 0x7F
        for i, b in enumerate(page[at:at + 128]):
            column ^= COLUMNS[b]
            if ODD[b]: even ^= ~i & 0xFF; odd ^= i
        out += bytes((column, even & 0x7F, odd))
    return out + bytes(4)


def entry(mode, length, name):
    when = struct.pack("<BBBBBBH", 0, 0, 0, 0, 1, 1, 2026)
    return struct.pack("<HHI8sII8sI28x32s448x", mode, 0, length, when, 0, 0, when, 0, name)[:PAGE]


def empty(room=LAST - 1):
    pages = {}
    def put(cluster, data):
        for i in range(PER_CLUSTER): pages[cluster * PER_CLUSTER + i] = data[i * PAGE:(i + 1) * PAGE]
    head = struct.pack("<28s12sHHHHIIIIII8x32I32i", MAGIC, b"1.2.0.0", PAGE, PER_CLUSTER, 16, 0xFF00, CLUSTERS, FIRST, LAST, 0, 1023, 1022, *[8] + [0] * 31, *[-1] * 32)
    pages[0] = (head + bytes((2, 0x2B))).ljust(PAGE, b"\0")
    put(8, struct.pack("<256I", *[FIRST_FAT + i if i < 32 else END for i in range(256)]))
    table = [END] + [FREE] * room + [END] * (CLUSTERS - 1 - room)
    for i in range(32): put(FIRST_FAT + i, struct.pack("<256I", *table[i * 256:(i + 1) * 256]))
    put(FIRST, entry(0x8427, 2, b".") + entry(0xA426, 0, b".."))
    return b"".join(pages[p] + spare(pages[p]) if p in pages else b"\xff" * (PAGE + SPARE) for p in range(PAGES))


class Card:
    def __init__(self, path):
        self.raw, self.wrong = open(path, "rb").read(), []
        if len(self.raw) != PAGES * (PAGE + SPARE): sys.exit("not a card of 8 MB")
        head = self.page(0)
        self.formatted = head.startswith(MAGIC)
        if not self.formatted: return
        self.first, self.last, self.root = struct.unpack_from("<3I", head, 0x34)
        tables = struct.unpack("<256I", self.cluster(struct.unpack_from("<I", head, 0x50)[0]))[:32]
        self.table = [v for t in tables for v in struct.unpack("<256I", self.cluster(t))]
        self.owner = {}

    def page(self, n):
        at = n * (PAGE + SPARE)
        page = self.raw[at:at + PAGE]
        if page != b"\xff" * PAGE and spare(page)[:12] != self.raw[at + PAGE:at + PAGE + 12]: self.wrong.append(f"page {n} does not fit its check numbers")
        return page

    def cluster(self, n): return b"".join(self.page(n * PER_CLUSTER + i) for i in range(PER_CLUSTER))

    def chain(self, start, name):
        out, at = b"", start
        while at != END and at & FREE != FREE:
            at &= FREE
            if at in self.owner: self.wrong.append(f"cluster {at} belongs to {name} and to {self.owner[at]}"); break
            self.owner[at] = name
            out += self.cluster(at + self.first)
            at = self.table[at]
            if not at & USED: self.wrong.append(f"{name} goes on in a free cluster"); break
        return out

    def entries(self, start, count, name):
        data = self.chain(start, name)
        for i in range(count):
            mode, length = struct.unpack_from("<HxxI", data, i * PAGE)
            if mode & EXISTS and i > 1: yield data[i * PAGE + 64:i * PAGE + 96].split(b"\0")[0].decode("latin-1"), mode, length, struct.unpack_from("<I", data, i * PAGE + 16)[0]

    def files(self):
        """Every file as folder/name and its bytes."""
        count = struct.unpack_from("<I", self.cluster(self.root + self.first), 4)[0]
        for folder, mode, length, at in list(self.entries(self.root, count, "/")):
            if not mode & FOLDER: yield folder, self.chain(at, folder)[:length] if length else b""; continue
            for name, _, size, first in list(self.entries(at, length, folder)):
                yield f"{folder}/{name}", self.chain(first, f"{folder}/{name}")[:size] if size else b""

    def room(self):
        """Free KiB, and clusters that are in use without belonging to anything."""
        return sum(not v & USED for v in self.table[:self.last]), [i for i, v in enumerate(self.table[:self.last]) if v & USED and i not in self.owner]


def main(what, path, *more):
    if what == "format":
        open(path, "wb").write(empty(*map(int, more)))
        return
    card = Card(path)
    if not card.formatted: sys.exit("not formatted")
    files = dict(card.files())
    if what == "read":
        open(more[1], "wb").write(files[more[0]])
        return
    for name, data in files.items(): print(f"{len(data):8} {name}")
    free, lost = card.room()
    print(f"{free} KiB free, {len(lost)} lost")
    for w in card.wrong: print("WRONG: " + w)
    sys.exit(bool(card.wrong))


if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[1] not in ("format", "list", "read"): sys.exit(__doc__)
    main(*sys.argv[1:])
