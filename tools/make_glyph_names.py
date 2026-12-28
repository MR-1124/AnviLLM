"""Makes data/glyph-names.txt from Adobe's list of glyph names, as fontTools has it.

    python3 tools/make_glyph_names.py

For PDF files that only name their letters (src/documents/pdf/names.rs). Asian and Arabic ones are left out: such
files say in another way which letters they have.
"""

from pathlib import Path

from fontTools.agl import LEGACY_AGL2UV

KEPT = [(0x20, 0x24F), (0x2B0, 0x3FF), (0x400, 0x4FF), (0x1E00, 0x1EFF), (0x2000, 0x22FF), (0x2300, 0x27BF), (0xFB00, 0xFB06)]
OUT = Path(__file__).resolve().parent.parent / "data" / "glyph-names.txt"

lines = []
for name, codes in sorted(LEGACY_AGL2UV.items()):
    codes = codes if isinstance(codes, (list, tuple)) else [codes]
    if len(codes) == 1 and any(first <= codes[0] <= last for first, last in KEPT) and len(name) > 1:
        lines.append(f"{name} {codes[0]:X}")
OUT.write_text("\n".join(lines) + "\n", "ascii", newline="\n")
print(f"{len(lines)} names, {OUT.stat().st_size // 1024} KB")
