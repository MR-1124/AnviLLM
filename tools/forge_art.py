"""Makes the small pictures in src/forge/art from sheets with full colors.

Usage: python3 tools/forge_art.py <folder with morning.png, day.png, evening.png and night.png>

The sheets are drawn by anvillm-art/source/forge_empty.py in the project's shared folder. Before that, set
BG in cosy.py to the color of the window (src/palette.rs), because the soft edge fades into it.
night.png comes from sleeping_cat.py in the same folder, which draws the cat asleep."""
import sys
from pathlib import Path
from PIL import Image

for name in ["morning", "day", "evening", "night"]:
    sheet = Image.open(Path(sys.argv[1]) / f"{name}.png").convert("RGBA")
    pixels = [pixel if pixel[3] else (0, 0, 0, 0) for pixel in sheet.getdata()]
    # Nothing at all sorts first.
    colors = sorted({(0, 0, 0, 0), *pixels})
    assert len(colors) <= 256 and all(color[3] == 255 for color in colors[1:])
    small = Image.new("P", sheet.size)
    small.putpalette([value for color in colors for value in color[:3]])
    small.putdata([colors.index(pixel) for pixel in pixels])
    small.save(Path(__file__).parent.parent / "src/forge/art" / f"{name}.png", optimize=True, transparency=0)
