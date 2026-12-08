#!/usr/bin/env python3
"""Generate src-tauri/icons/tray.png: the leng menu-bar template icon.

The plain L monogram (2026-12-08 design, confirmed by the operator: no
badge — just the letter, as on the leng-old branch but redrawn to fill the
icon box, with rounded stroke ends). Black + alpha only, antialiased:
macOS recolors template images from the alpha channel alone
(see platform::tray::tray_icon()).

Geometry on the 44x44 canvas (4.4 pt stroke on the 22 pt grid = 8.8 px):
  stem centerline: (16.8, 11.6) .. (16.8, 34.8), cap round
  foot centerline: (16.8, 34.8) .. (33.2, 34.8), cap round, elbow round
  glyph extents: x 12.4..37.6, y 7.2..39.2 (same box as the rect version)
Drawn on a 4x supersampled canvas and downscaled with BOX (area average,
no ringing).
"""

S = 4  # supersampling factor

from PIL import Image, ImageDraw

W = H = 44
STROKE = 8.8  # px on the 44 canvas
STEM_TOP = (16.8, 11.6)  # stem cap center
ELBOW = (16.8, 34.8)
FOOT_END = (33.2, 34.8)

big = Image.new("L", (W * S, H * S), 0)
d = ImageDraw.Draw(big)
path = [(x * S, y * S) for x, y in (STEM_TOP, ELBOW, FOOT_END)]
d.line(path, fill=255, width=round(STROKE * S), joint="curve")
r = STROKE * S / 2
for p in (path[0], path[-1]):  # round the line caps too
    d.ellipse((p[0] - r, p[1] - r, p[0] + r, p[1] + r), fill=255)

mask = big.resize((W, H), Image.BOX)

import os

out = os.path.join(os.path.dirname(__file__), "tray.png")
icon = Image.new("RGBA", (W, H), (0, 0, 0, 0))
icon.paste((0, 0, 0, 255), (0, 0), mask)
icon.save(out)
print(f"wrote {out} ({W}x{H})")
