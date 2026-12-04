"""Genereert een pop-upkaart uit één stuk: een sneeuwpop die uit een sneeuwbult (pop-up-trapje) omhoog komt.
Geen lijm nodig. Mat-sjablonen van 152 x 305 mm, snijden met --absolute.

    ../../.venv/bin/python maak_sneeuwpop.py      (heeft shapely nodig: .venv/bin/pip install shapely)

kaart-rillen.svg  : vouwlijnen (lichte druk, het mes kerft alleen) - eerst
kaart-snijden.svg : ogen en knopen, twee trapjessneden, de sneeuwpop (alleen boven de middenvouw)
                    en de kaartomtrek - daarna
voorbeeld.png     : snij- en vouwlijnen samen (zwart = snijden, rood gestippeld = vouwen)

Kaart: 130 x 130 mm plat, gevouwen 130 x 65 mm.

Hoe het werkt (plat, middenvouw horizontaal, bovenste helft = achterwand):
- Twee sneden van FOLD-D tot FOLD+D maken een trapje. Bij openen klapt de strook ertussen naar voren:
  het stuk FOLD-D..FOLD wordt het dak van de sneeuwbult, FOLD..FOLD+D de voorkant.
- De sneeuwpop staat met zijn voeten op FOLD+D en zit beneden FOLD vast aan de voorkant van de bult.
  Zijn omtrek wordt alleen boven FOLD gesneden, en de vouwlijnen slaan hem over: hij blijft plat
  en staat rechtop op de voorkant van de bult. In de achterwand blijft een sneeuwpopvormig venster.
"""
import subprocess

from shapely import affinity, ops
from shapely.geometry import LineString, Point, Polygon, box

# ---- kaart ----
CW, CH = 130, 130
CX0, CY0 = (152 - CW) / 2, 5          # gecentreerd over de breedte van de mat
FOLD = CY0 + CH / 2                   # middenvouw
TAB_W, TAB_D = 52, 18                 # breedte en diepte van het trapje (de sneeuwbult)
CX = CX0 + CW / 2
TX0, TX1 = CX - TAB_W / 2, CX + TAB_W / 2
GAP = 0.8                             # vouwlijnen stoppen zo ver voor een snede

# ---- sneeuwpop in eigen eenheden (y omlaag), 94 hoog, voeten op y=70 ----
SNOWMAN_H = 55                        # mm
S = SNOWMAN_H / 94
R = dict(quad_segs=24)


def arm(sign):
    """Takarm met twee twijgjes; sign=+1 rechts, -1 links."""
    parts = [
        LineString([(10, 18), (30, 7)]).buffer(2.0, **R),       # arm
        LineString([(23, 10.9), (25, 1.5)]).buffer(1.7, **R),   # twijg omhoog
        LineString([(28, 8.1), (34, 9.5)]).buffer(1.6, **R),    # vingertje
    ]
    a = ops.unary_union(parts)
    return a if sign > 0 else affinity.scale(a, -1, 1, origin=(0, 0))


body = ops.unary_union([
    Point(0, 0).buffer(10, **R),                                 # hoofd
    Point(0, 22).buffer(14, **R),                                # middelste bal
    Point(0, 50).buffer(20, **R),                                # onderste bal
    box(-8, -24, 8, -9),                                         # hoge hoed
    box(-13, -10, 13, -7),                                       # hoedrand
    Polygon([(3, 0.5), (18, 2.6), (3, 4.5)]),                    # wortelneus
    box(-11.5, 7, 11.5, 11.8),                                   # sjaal
    Polygon([(-11.5, 8.5), (-7, 10), (-8.5, 24),                 # sjaalslip met franje
             (-10.3, 22.6), (-12, 24.6), (-13.8, 23), (-15.2, 24.2)]),
    arm(+1), arm(-1),
])
holes = [Point(x, y).buffer(r, **R) for x, y, r in
         [(-3.8, -3.3, 2.1), (3.8, -3.3, 2.1),                   # ogen
          (0, 16.5, 2.6), (0, 23, 2.6), (0, 29.5, 2.6)]]         # knopen


def to_mat(g):
    g = affinity.scale(g, S, S, origin=(0, 0))
    return affinity.translate(g, CX, FOLD + TAB_D - 70 * S)


BODY = to_mat(body)
HOLES = [to_mat(h) for h in holes]

# omtrek alleen boven de middenvouw snijden
cut_line = ops.linemerge(LineString(BODY.exterior.coords).intersection(box(0, 0, 152, FOLD)))
assert cut_line.geom_type == "LineString", "de omtrek moet de middenvouw precies twee keer kruisen"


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
scores = (score(FOLD, CX0 + 2, TX0 - GAP, False) + score(FOLD, TX1 + GAP, CX0 + CW - 2, False)  # middenvouw
          + score(FOLD - TAB_D, TX0 + GAP, TX1 - GAP)        # dak aan achterwand
          + score(FOLD, TX0 + GAP, TX1 - GAP)                # dak aan voorkant bult
          + score(FOLD + TAB_D, TX0 + GAP, TX1 - GAP, False))  # voorkant bult aan bodem

open("kaart-snijden.svg", "w").write(svg("\n".join(cut)))
open("kaart-rillen.svg", "w").write(svg("\n".join(scores)))

# voorbeeld: snij- en vouwlijnen samen
inner = lambda s: s.split('stroke-width="0.3">', 1)[1].rsplit("</g>", 1)[0]
open("voorbeeld.svg", "w").write(
    f'<svg xmlns="http://www.w3.org/2000/svg" width="600" height="600" viewBox="{CX0 - 6} {CY0 - 5} {CW + 12} {CH + 12}">\n'
    f'<rect x="0" y="0" width="152" height="305" fill="#fff"/>\n'
    f'<g fill="none" stroke="#111" stroke-width="0.5">{inner(svg(chr(10).join(cut)))}</g>\n'
    f'<g fill="none" stroke="#e53935" stroke-width="0.5" stroke-dasharray="1.5 1">{inner(svg(chr(10).join(scores)))}</g>\n'
    f'</svg>\n')
try:
    subprocess.run(["rsvg-convert", "voorbeeld.svg", "-o", "voorbeeld.png"], check=True)
except (OSError, subprocess.CalledProcessError):
    print("rsvg-convert niet gevonden: alleen voorbeeld.svg geschreven")

x0, y0, x1, y1 = BODY.bounds
print(f"kaart {CW}x{CH} mm (gevouwen {CW}x{CH // 2}), sneeuwbult {TAB_W}x{TAB_D} mm, "
      f"sneeuwpop {x1 - x0:.0f}x{y1 - y0:.0f} mm, {FOLD - y0:.0f} mm boven de bult, "
      f"{min(x0 - TX0, TX1 - x1):.0f} mm vrij tot de sneden")
