# Puts the GPUI capture and the React screenshot side by side for docs/gpui-foundation/.
#   python3 scripts/compose.py ../out ../../../docs/gpui-foundation   (needs Pillow)
# Both are drawn at 2x; the docs keep 1x to stay small.
import sys
from pathlib import Path

from PIL import Image, ImageDraw

src, dst = Path(sys.argv[1]), Path(sys.argv[2])
dst.mkdir(parents=True, exist_ok=True)
GAP = 16

def half(path):
    im = Image.open(path).convert("RGB")
    return im.resize((im.width // 2, im.height // 2), Image.LANCZOS)

for scheme in ["lievre", "slate"]:
    for mode in ["paper", "ink"]:
        gpui = half(src / f"components-{scheme}-{mode}.png")
        react = half(src / f"react-components-{scheme}-{mode}.png")
        h = max(gpui.height, react.height)
        bg = gpui.getpixel((4, 4))
        out = Image.new("RGB", (gpui.width + GAP + react.width, h), bg)
        out.paste(gpui, (0, 0))
        out.paste(react, (gpui.width + GAP, 0))
        ImageDraw.Draw(out).rectangle([gpui.width, 0, gpui.width + GAP - 1, h], fill=(128, 128, 128))
        out.save(dst / f"components-{scheme}-{mode}.png", optimize=True)
        half(src / f"diff-{scheme}-{mode}.png").save(dst / f"diff-{scheme}-{mode}.png", optimize=True)
        half(src / f"code-{scheme}-{mode}.png").save(dst / f"code-{scheme}-{mode}.png", optimize=True)
        half(src / f"unified-{scheme}-{mode}.png").save(dst / f"unified-{scheme}-{mode}.png", optimize=True)
        half(src / f"split-{scheme}-{mode}.png").save(dst / f"split-{scheme}-{mode}.png", optimize=True)
print(f"wrote {dst}")
