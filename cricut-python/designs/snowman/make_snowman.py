"""Generates a one-piece pop-up card: a snowman rising out of a snowdrift (a pop-up step).
No glue needed. Mat templates of 152 x 305 mm, cut with --absolute.

    ../../.venv/bin/python make_snowman.py      (needs shapely: .venv/bin/pip install shapely)

card-score.svg   : fold lines (light pressure, the blade only scores) - first
card-cut.svg     : eyes and buttons, the two step slits, the snowman (only above the middle fold)
                   and the card outline - after that
card-preview.png : cut and fold lines together (black = cut, red dashed = fold)

Card: 130 x 130 mm flat, 130 x 65 mm folded.

How it works (flat, middle fold horizontal, top half = back wall):
- Two slits from FOLD-D to FOLD+D make a step. When the card opens, the strip between them pops
  forward: FOLD-D..FOLD becomes the roof of the snowdrift, FOLD..FOLD+D its front.
- The snowman stands with his feet on FOLD+D and is attached to the front of the drift below FOLD.
  His outline is only cut above FOLD, and the fold lines skip him: he stays flat and stands
  upright on the front of the drift. A snowman-shaped window remains in the back wall.
"""
import subprocess

from shapely import affinity, ops
from shapely.geometry import LineString, Point, Polygon, box

# ---- card ----
CW, CH = 130, 130
CX0, CY0 = (152 - CW) / 2, 5          # centred across the width of the mat
FOLD = CY0 + CH / 2                   # middle fold
TAB_W, TAB_D = 52, 18                 # width and depth of the step (the snowdrift)
CX = CX0 + CW / 2
TX0, TX1 = CX - TAB_W / 2, CX + TAB_W / 2
GAP = 0.8                             # fold lines stop this far from a cut

# ---- snowman in his own units (y down), 94 tall, feet at y=70 ----
SNOWMAN_H = 55                        # mm
S = SNOWMAN_H / 94
R = dict(quad_segs=24)


def arm(sign):
    """Stick arm with two twigs; sign=+1 right, -1 left."""
    parts = [
        LineString([(10, 18), (30, 7)]).buffer(2.0, **R),       # arm
        LineString([(23, 10.9), (25, 1.5)]).buffer(1.7, **R),   # twig pointing up
        LineString([(28, 8.1), (34, 9.5)]).buffer(1.6, **R),    # little finger
    ]
    a = ops.unary_union(parts)
    return a if sign > 0 else affinity.scale(a, -1, 1, origin=(0, 0))


body = ops.unary_union([
    Point(0, 0).buffer(10, **R),                                 # head
    Point(0, 22).buffer(14, **R),                                # middle ball
    Point(0, 50).buffer(20, **R),                                # bottom ball
    box(-8, -24, 8, -9),                                         # top hat
    box(-13, -10, 13, -7),                                       # hat brim
    Polygon([(3, 0.5), (18, 2.6), (3, 4.5)]),                    # carrot nose
    box(-11.5, 7, 11.5, 11.8),                                   # scarf
    Polygon([(-11.5, 8.5), (-7, 10), (-8.5, 24),                 # scarf end with fringe
             (-10.3, 22.6), (-12, 24.6), (-13.8, 23), (-15.2, 24.2)]),
    arm(+1), arm(-1),
])
holes = [Point(x, y).buffer(r, **R) for x, y, r in
         [(-3.8, -3.3, 2.1), (3.8, -3.3, 2.1),                   # eyes
          (0, 16.5, 2.6), (0, 23, 2.6), (0, 29.5, 2.6)]]         # buttons


def to_mat(g):
    g = affinity.scale(g, S, S, origin=(0, 0))
    return affinity.translate(g, CX, FOLD + TAB_D - 70 * S)


BODY = to_mat(body)
HOLES = [to_mat(h) for h in holes]

# cut the outline only above the middle fold
cut_line = ops.linemerge(LineString(BODY.exterior.coords).intersection(box(0, 0, 152, FOLD)))
assert cut_line.geom_type == "LineString", "the outline must cross the middle fold exactly twice"


def d_line(g):
    return "M " + " L ".join(f"{x:.2f},{y:.2f}" for x, y in g.coords)


def d_ring(poly):
    c = list(poly.exterior.coords)
    return "M " + " L ".join(f"{x:.2f},{y:.2f}" for x, y in c[:-1]) + " Z"


def score(y, x0, x1, avoid=True):
    line = LineString([(x0, y), (x1, y)])
    if avoid:
        line = line.difference(BODY.buffer(GAP))
    parts = getattr(line, "geoms", [line])
    return [f'  <path d="{d_line(p)}"/>' for p in parts if p.length > 1]


def svg(body_):
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="152mm" height="305mm" viewBox="0 0 152 305">\n'
            '<g fill="none" stroke="black" stroke-width="0.3">\n' + body_ + '\n</g>\n</svg>\n')


cut = [f'  <path d="{d_ring(h)}"/>' for h in HOLES] + [
    f'  <path d="M {TX0},{FOLD - TAB_D} V {FOLD + TAB_D}"/>',
    f'  <path d="M {TX1},{FOLD - TAB_D} V {FOLD + TAB_D}"/>',
    f'  <path d="{d_line(cut_line)}"/>',
    f'  <rect x="{CX0}" y="{CY0}" width="{CW}" height="{CH}"/>',
]
scores = (score(FOLD, CX0 + 2, TX0 - GAP, False) + score(FOLD, TX1 + GAP, CX0 + CW - 2, False)  # middle fold
          + score(FOLD - TAB_D, TX0 + GAP, TX1 - GAP)        # roof to back wall
          + score(FOLD, TX0 + GAP, TX1 - GAP)                # roof to front of drift
          + score(FOLD + TAB_D, TX0 + GAP, TX1 - GAP, False))  # front of drift to base

open("card-cut.svg", "w").write(svg("\n".join(cut)))
open("card-score.svg", "w").write(svg("\n".join(scores)))

# preview: cut and fold lines together
inner = lambda s: s.split('stroke-width="0.3">', 1)[1].rsplit("</g>", 1)[0]
open("card-preview.svg", "w").write(
    f'<svg xmlns="http://www.w3.org/2000/svg" width="600" height="600" viewBox="{CX0 - 6} {CY0 - 5} {CW + 12} {CH + 12}">\n'
    f'<rect x="0" y="0" width="152" height="305" fill="#fff"/>\n'
    f'<g fill="none" stroke="#111" stroke-width="0.5">{inner(svg(chr(10).join(cut)))}</g>\n'
    f'<g fill="none" stroke="#e53935" stroke-width="0.5" stroke-dasharray="1.5 1">{inner(svg(chr(10).join(scores)))}</g>\n'
    f'</svg>\n')
try:
    subprocess.run(["rsvg-convert", "card-preview.svg", "-o", "card-preview.png"], check=True)
except (OSError, subprocess.CalledProcessError):
    print("rsvg-convert not found: only card-preview.svg written")

x0, y0, x1, y1 = BODY.bounds
print(f"card {CW}x{CH} mm (folded {CW}x{CH // 2}), snowdrift {TAB_W}x{TAB_D} mm, "
      f"snowman {x1 - x0:.0f}x{y1 - y0:.0f} mm, {FOLD - y0:.0f} mm above the drift, "
      f"{min(x0 - TX0, TX1 - x1):.0f} mm clear of the slits")
