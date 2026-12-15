"""An example 24 x 36 (Arch D) title block as an SVG for Shop Sheets' Set up title block.

Writes examples/arch-d/titleblock.svg and a placeholder logo.png. Geometry is in PDF points
(72 per inch, y down), which is also the SVG's viewBox: a title strip down the right edge with a
revision table, client and contractor panels, a logo panel, an approval panel and the job's
information block. Change it, or draw your own in any program that writes SVG. Turned text is skipped by the
importer, and SolidCraft ignores text-anchor, so every fixed text (labels, the turned note
and approval text) is drawn as single-stroke line work in the Hershey "futural" font, like
AutoCAD's simplex. Values that change per job are horizontal <text data-field> elements; the client and
contractor panels (rotated text) and the sheet number are left empty for the plugin to fill.
"""

from HersheyFonts import HersheyFonts
from PIL import Image
import json
import math

import os
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "examples", "arch-d", "")
W, H = 2592.0, 1728.0  # 36 x 24 in
X0, X1 = 2426.84, 2534.84  # the title strip

hf = HersheyFonts()
hf.load_default_font("futural")  # single-stroke, like AutoCAD's simplex
CAP_UNITS = 21.0  # futural: cap top at y=-12, baseline at y=9 (y down)


def strokes(text):
    return list(hf.lines_for_text(text))


WIDTH = 0.75  # width factor, as AutoCAD's: futural is wider than the sheet's narrow font


def text_width(text, size, wf=WIDTH):
    """Width in page units of `text` set at font size `size` (cap height 0.73 size)."""
    pts = [p for seg in strokes(text) for p in seg]
    if not pts:
        return 0.0
    return max(p[0] for p in pts) * cap(size) / CAP_UNITS * wf


def cap(size):
    return 0.73 * size


def outline(text, size, x, y, angle=0.0, anchor="start", fit=None):
    """`text` as single-stroke lines, baseline starting at (x, y) in y-down page units,
    turned `angle` degrees counter-clockwise as seen on the page. `fit`: squeeze it to at
    most this width (the AutoCAD sheet's own width for that text)."""
    wf = WIDTH
    if fit is not None:
        wf = min(WIDTH, fit / text_width(text, size, 1.0))
    k = cap(size) / CAP_UNITS
    width = text_width(text, size, wf)
    shift = {"start": 0.0, "middle": -width / 2, "end": -width}[anchor]
    a = math.radians(angle)
    ca, sa = math.cos(a), math.sin(a)
    d = []
    for (u0, v0), (u1, v1) in strokes(text):
        pts = []
        for u, v in ((u0, v0), (u1, v1)):
            along = shift + u * k * wf  # along the baseline
            up = (9 - v) * k  # above the baseline
            pts.append((x + along * ca - up * sa, y - along * sa - up * ca))
        d.append(f"M{pts[0][0]:.2f},{pts[0][1]:.2f}L{pts[1][0]:.2f},{pts[1][1]:.2f}")
    return f'<path d="{"".join(d)}" fill="none" stroke="#000" stroke-width="0.6"/>'


out = []


def line(x0, y0, x1, y1, w):
    out.append(f'<line x1="{x0}" y1="{y0}" x2="{x1}" y2="{y1}" stroke="#000" stroke-width="{w}"/>')


def rect(x0, y0, x1, y1, w):
    out.append(
        f'<rect x="{x0}" y="{y0}" width="{x1 - x0:.2f}" height="{y1 - y0:.2f}" fill="none" stroke="#000" stroke-width="{w}"/>'
    )


def label(text, x, top, size=10.0):
    # the PDF's label words: x0 and the top of the box; baseline about 0.8 size below the top
    out.append(outline(text, size, x, top + 0.78 * size))


def field(name, text, x, baseline, size, anchor="end", italic=False):
    style = ' font-style="italic"' if italic else ""
    out.append(
        f'<text data-field="{name}" x="{x}" y="{baseline}" font-family="Liberation Sans Narrow" font-size="{size}" text-anchor="{anchor}"{style}>{text}</text>'
    )


# --- border: drawing frame and the title band along the bottom
rect(56.48, 20.84, 2417.84, 1703.12, 2.88)
line(56.48, 1673.84, 2417.84, 1673.84, 2.28)

# --- the title strip's panels
for y0, y1 in [(20.84, 252.2), (261.2, 617.0), (626.0, 981.32), (990.32, 1208.48), (1217.48, 1460.24), (1469.24, 1703.12)]:
    rect(X0, y0, X1, y1, 2.88)

# revision table
for y in [46.52, 72.2, 98.0, 123.68, 149.36, 175.16, 200.84, 226.52]:
    line(X0, y, X1, y, 1.68)
line(2502.92, 46.52, 2502.92, 252.2, 1.68)
label("REVISION DATE", 2430.6, 29.4)

# approval panel: signature lines and the turned text (reads bottom to top)
for x in [2492.0, 2510.0, 2528.0]:
    line(x, 1229.48, x, 1360.76, 1.68)
out.append(outline("NOTES:", 10.0, 2440.4, 1346.0, angle=90, anchor="middle"))
out.append(outline("APPROVED BY:  X", 10.0, 2492.0, 1429.8, angle=90, fit=57.9))
out.append(outline("X", 10.0, 2510.0, 1368.4, angle=90))
out.append(outline("DATE:", 10.0, 2528.0, 1384.2, angle=90, fit=23.1))

# information block
for y in [1496.24, 1523.24, 1550.12, 1577.12, 1604.12, 1631.12]:
    line(X0, y, X1, y, 1.68)
for text, top in [("Date", 1471.6), ("Scale", 1498.7), ("Sheet Size", 1525.7), ("Drawn", 1552.6), ("Job No.", 1579.6), ("Area", 1606.6), ("Sheet", 1633.7)]:
    label(text, 2430.8, top)
# fixed values, right aligned at the strip's inner edge
RIGHT = 2523.7
out.append(outline("AS NOTED", 11.3, RIGHT, 1520.7 - 2.3, anchor="end", fit=54.6))
out.append(outline('"D" - 24"x36"', 11.3, 2507.7, 1548.6 - 2.3, anchor="end", fit=58.7))
# per-job values: drawing fields the importer keeps live. SolidCraft sets them left aligned
# whatever text-anchor says, so they start at one column. The bottom title band is the
# plugin's (a centred note), as one field cannot hold "job no + area".
VALUES = 2462.0
field("date_of_issue", "MM/DD/YYYY", VALUES, 1488.6, 11.3, anchor="start")
field("created_by", "RM", VALUES, 1572.4, 11.3, anchor="start")
field("project", "JOB NO", VALUES, 1599.5, 11.3, anchor="start")
field("description", "AREA", VALUES, 1626.4, 11.3, anchor="start")

svg = (
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    f'<svg xmlns="http://www.w3.org/2000/svg" width="36in" height="24in" viewBox="0 0 {W:g} {H:g}">\n'
    + "\n".join(out)
    + "\n</svg>\n"
)
open(OUT + "titleblock.svg", "w").write(svg)

# a placeholder logo, turned as the strip reads (its top to the left), for logo.rect_mm in
# shop.json: replace logo.png with your own, turned the same way
from PIL import ImageDraw
logo = Image.new("RGB", (893, 401), "white")
d = ImageDraw.Draw(logo)
d.rectangle([8, 8, 884, 392], outline="black", width=8)
d.text((300, 180), "YOUR LOGO", fill="black", font_size=72)
logo.rotate(90, expand=True).save(OUT + "logo.png")
print("svg bytes", len(svg))
