"""Takes the icons for a Linux menu out of the .ico file: python3 -I linux/icons.py <.ico file> <new folder>"""

import struct
import sys
from pathlib import Path

SIZES = {16, 24, 32, 48, 64, 128, 256}

data, folder = Path(sys.argv[1]).read_bytes(), Path(sys.argv[2])
for at in range(struct.unpack_from("<H", data, 4)[0]):
    width, *_, length, start = struct.unpack_from("<BBBBHHII", data, 6 + 16 * at)
    size = width or 256
    if size in SIZES:
        place = folder / f"{size}x{size}" / "apps"
        place.mkdir(parents=True)
        (place / "anvillm.png").write_bytes(data[start : start + length])
        SIZES.remove(size)
assert not SIZES, f"these are missing: {SIZES}"
