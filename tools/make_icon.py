"""Makes the icon: the pixel anvil of the sidebar on a tile of iron grey, in every size that Windows
asks for. Its light edge keeps it apart from a dark taskbar.
Each size is a small drawing made larger by a whole number, so all its pixels are sharp.

    python3 tools/make_icon.py
"""

from pathlib import Path

from PIL import Image

LOGO = Path(__file__).parent.parent / "assets/logo"
COLORS = {
    "W": "#eef2f6", "T": "#b7c1cf", "S": "#8590a8", "s": "#5b637a",  # steel, from light to dark
    "z": "#f2761f", "x": "#ffb63a", "y": "#fff0a6",  # glowing iron
    "e": "#7d8182", "g": "#343536",  # the edge and the inside of the tile
}
# One for each width. Smaller ones have fewer details.
ANVIL_12 = """
...zxyyyxz..
WTTTTTTTTTTT
.TTSSSSSSSss
...TSSSSss..
....TSSs....
....TSSs....
..TTSSSSss..
..SSS..Sss..
"""
ANVIL_14 = """
....zxyyyyxz..
WTTTTTTTTTTTTT
.TTSSSSSSSSSss
...TSSSSSSSss.
.....TSSSs....
.....TSSSs....
.....TSSSs....
....TTSSSss...
..TTTSSSSSsss.
..SSSS..SSsss.
"""
ANVIL_16 = """
....zxyyyyyyxz..
WTTTTTTTTTTTTTTT
.TTSSSSSSSSSSSss
...TTSSSSSSSSsss
.....TSSSSSSs...
......TSSSs.....
......TSSSs.....
....TTTSSSSss...
...TTSSSSSSSss..
...SSSS...SSss..
"""
ANVIL_17 = """
.....zxyyyyyyxz..
WTTTTTTTTTTTTTTTT
.TTSSSSSSSSSSSSss
...TTSSSSSSSSSsss
.....TTSSSSSSs...
......TSSSSs.....
......TSSSSs.....
......TSSSSs.....
....TTTSSSSSss...
...TTSSSSSSSSsss.
...SSSS...SSSsss.
"""
ANVIL_20 = """
.....zxxyyyyyyyxxz..
.....zxxyyyyyyyxxz..
WTTTTTTTTTTTTTTTTTTT
.TTTSSSSSSSSSSSSSSss
...TTSSSSSSSSSSSSSss
.....TTSSSSSSSSSss..
.......TSSSSSSs.....
........TSSSSs......
........TSSSSs......
........TSSSSs......
.......TTSSSSss.....
.....TTTSSSSSSsss...
....TTSSSSSSSSSsss..
....SSSSS...SSSsss..
"""
ANVIL_24 = """
.......zxxyyyyyyyyyxxz..
.......zxxyyyyyyyyyxxz..
WWTTTTTTTTTTTTTTTTTTTTTT
.WTTSSSSSSSSSSSSSSSSSSss
..TTTSSSSSSSSSSSSSSSSSss
....TTTSSSSSSSSSSSSSSSss
.......TTSSSSSSSSSsss...
.........TSSSSSSss......
..........TSSSSs........
..........TSSSSs........
..........TSSSSs........
.........TTSSSSss.......
.......TTTSSSSSSsss.....
.....TTTTSSSSSSSSssss...
.....TSSSSSSSSSSSSsss...
.....SSSSSS...SSSSsss...
"""
ANVIL_26 = """
.......zxxyyyyyyyyyyyxxz..
.......zxxyyyyyyyyyyyxxz..
WWTTTTTTTTTTTTTTTTTTTTTTTT
.WTTSSSSSSSSSSSSSSSSSSSSss
..TTTSSSSSSSSSSSSSSSSSSSss
....TTTSSSSSSSSSSSSSSSSSss
.......TTSSSSSSSSSSSsss...
.........TSSSSSSSSss......
..........TSSSSSSs........
..........TSSSSSSs........
..........TSSSSSSs........
.........TTSSSSSSss.......
.......TTTSSSSSSSSsss.....
.....TTTTSSSSSSSSSSssss...
.....TSSSSSSSSSSSSSSsss...
.....SSSSSS.....SSSSsss...
"""
# Size of the icon: size of the drawing, and its anvil. A screen at 125 % shows 20 and 30. An anvil
# must leave an even number of pixels in both directions, or it can't stand in the middle.
SIZES = {
    16: (16, ANVIL_12), 20: (20, ANVIL_16), 24: (24, ANVIL_20), 28: (28, ANVIL_24),
    30: (30, ANVIL_24), 32: (32, ANVIL_26), 36: (18, ANVIL_14), 40: (20, ANVIL_16),
    42: (21, ANVIL_17), 48: (24, ANVIL_20), 56: (28, ANVIL_24), 60: (30, ANVIL_24),
    64: (32, ANVIL_26), 72: (24, ANVIL_20), 80: (20, ANVIL_16), 96: (32, ANVIL_26),
    128: (32, ANVIL_26), 256: (32, ANVIL_26),
}


def corner(size):
    """How many pixels are missing at the ends of the first rows."""
    return [2, 1] if size < 20 else [3, 2, 1] if size < 30 else [5, 3, 2, 1, 1]


def tile(size):
    image = Image.new("RGBA", (size, size))
    cut = corner(size)

    def inside(x, y):
        x, y = min(x, size - 1 - x), min(y, size - 1 - y)
        return x >= 0 and y >= 0 and (y >= len(cut) or x >= cut[y])

    for y in range(size):
        for x in range(size):
            if inside(x, y):
                around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                image.putpixel((x, y), color("g" if all(inside(*place) for place in around) else "e"))
    return image


def color(letter):
    return tuple(int(COLORS[letter][at:at + 2], 16) for at in (1, 3, 5)) + (255,)


def draw(icon):
    size, anvil = SIZES[icon]
    image, rows = tile(size), anvil.split()
    (left, odd), (top, uneven) = divmod(size - len(rows[0]), 2), divmod(size - len(rows), 2)
    assert not odd and not uneven, f"the anvil is not in the middle at {icon}"
    for y, row in enumerate(rows):
        for x, letter in enumerate(row):
            if letter != ".":
                image.putpixel((left + x, top + y), color(letter))
    return image.resize((icon, icon), Image.NEAREST)


if __name__ == "__main__":
    images = [draw(size) for size in SIZES]
    images[-1].save(LOGO / "anvillm.ico", append_images=images[:-1], sizes=[(size, size) for size in SIZES])
    draw(48).save(LOGO / "icon-48.png", optimize=True)
