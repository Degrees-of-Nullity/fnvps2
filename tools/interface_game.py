"""What the player's own copy of the game holds for an interface: archives, pictures, letters, names of pictures.
Reads the install only, writes nothing. Historical helper; the engine and the converter do not use it."""
import io
import struct
import zlib
from pathlib import Path

import numpy as np
from PIL import Image

ARCHIVES = ["Fallout - Misc.bsa", "Fallout - Textures.bsa", "Fallout - Textures2.bsa", "Update.bsa"]


class Archive:
    def __init__(self, path):
        self.file = open(path, "rb")
        magic, _, at, self.flags, folders, files, _, names, _ = struct.unpack("<4s8I", self.file.read(36))
        assert magic == b"BSA\0"
        self.file.seek(at)
        counts = [struct.unpack("<QII", self.file.read(16))[1] for _ in range(folders)]
        places, folder_of = [], []
        for n in counts:
            folder = self.file.read(self.file.read(1)[0])[:-1].decode("cp1252").lower()
            for _ in range(n):
                _, size, offset = struct.unpack("<QII", self.file.read(16))
                places.append((offset, size))
                folder_of.append(folder)
        listed = self.file.read(names).split(b"\0")[:files]
        self.at = {f"{d}\\{n.decode('cp1252').lower()}": p for d, n, p in zip(folder_of, listed, places)}

    def read(self, name):
        offset, size = self.at[name]
        packed = bool(self.flags & 4) != bool(size & 1 << 30)
        size &= (1 << 30) - 1
        self.file.seek(offset)
        data = self.file.read(size)
        if self.flags & 0x100:
            data = data[1 + data[0]:]
        return zlib.decompress(data[4:]) if packed else data


class Game:
    def __init__(self, install):
        self.data = Path(install) / "Data"
        self.archives = [Archive(self.data / a) for a in ARCHIVES if (self.data / a).exists()]

    def read(self, name):
        name = name.lower().replace("/", "\\")
        for a in reversed(self.archives):
            if name in a.at:
                return a.read(name)
        raise KeyError(name)

    def picture(self, name):
        """RGBA of a picture under textures\\, as numbers from 0 to 1."""
        image = Image.open(io.BytesIO(self.read("textures\\" + name))).convert("RGBA")
        return np.asarray(image, np.float32) / 255

    def letters(self, name):
        """{code: (how much of each texel is covered, left, over the line, pen's step)}, and the file's height."""
        f, t = self.read(f"textures\\fonts\\{name}.fnt"), self.read(f"textures\\fonts\\{name}_0_lod_a.tex")
        width, height = struct.unpack_from("<II", t)
        sheet = np.frombuffer(t, np.uint8, width * height * 4, 8).reshape(height, width, 4)[:, :, 3] / 255.0
        out = {}
        for code in range(256):
            g = struct.unpack_from("<14f", f, 296 + code * 56)
            out[code] = g
        return struct.unpack_from("<f", f)[0], sheet, out


def records(game, kinds):
    """{form number: (kind, {field: bytes})} of the master file, the first of each field."""
    data = (game.data / "FalloutNV.esm").read_bytes()
    out = {}

    def fields(b):
        p, long, found = 0, 0, {}
        while p + 6 <= len(b):
            tag, n = b[p:p + 4], struct.unpack_from("<H", b, p + 4)[0]
            if tag == b"XXXX":
                long, p = struct.unpack_from("<I", b, p + 6)[0], p + 10
                continue
            n, long = long or n, 0
            found.setdefault(tag.decode("latin1"), b[p + 6:p + 6 + n])
            p += 6 + n
        return found

    p = 0
    while p < len(data):
        tag, n, flags, form = struct.unpack_from("<4sIII", data, p)
        if tag == b"GRUP":
            p += 24 if data[p + 8:p + 12].decode("latin1") in kinds else n
            continue
        body = data[p + 24:p + 24 + n]
        if tag.decode("latin1") in kinds:
            out[form] = (tag.decode("latin1"), fields(zlib.decompress(body[4:]) if flags & 0x40000 else body))
        p += 24 + n
    return out
