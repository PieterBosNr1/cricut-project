"""svg_paths.py - SVG inlezen, afvlakken tot lijnstukken (mm) en snijvolgorde bepalen."""
from __future__ import annotations

import math
import sys

MM_PER_PX = 25.4 / 96  # SVG user units (px) naar mm

Point = tuple[float, float]


def load_svg(path: str, tolerance_mm: float) -> list[list[Point]]:
    try:
        from svgelements import SVG, Shape, Path, Move, Close, Line, Text, Image
    except ImportError:
        sys.exit("svgelements ontbreekt: pip install svgelements pyserial")

    svg = SVG.parse(path, reify=True, ppi=96)
    polylines: list[list[Point]] = []
    warned_text = warned_image = False

    for el in svg.elements():
        if isinstance(el, Text):
            if not warned_text:
                print("Let op: tekst wordt overgeslagen. Zet tekst in Inkscape eerst om naar paden "
                      "(Pad > Object naar pad).", file=sys.stderr)
                warned_text = True
            continue
        if isinstance(el, Image):
            if not warned_image:
                print("Let op: bitmap-afbeeldingen worden overgeslagen. Gebruik in Inkscape "
                      "Pad > Bitmap overtrekken.", file=sys.stderr)
                warned_image = True
            continue
        if not isinstance(el, Shape):
            continue
        if el.values.get("visibility") in ("hidden", "collapse") or el.values.get("display") == "none":
            continue

        p = Path(el)
        current: list[Point] = []
        start: Point | None = None
        for seg in p:
            if isinstance(seg, Move):
                if len(current) > 1:
                    polylines.append(current)
                current = [(seg.end.x, seg.end.y)]
                start = current[0]
            elif isinstance(seg, Close):
                if current and start is not None:
                    current.append(start)
                    if len(current) > 1:
                        polylines.append(current)
                current = [start] if start else []
            else:
                if not current:
                    current = [(seg.start.x, seg.start.y)]
                    start = current[0]
                if isinstance(seg, Line):
                    current.append((seg.end.x, seg.end.y))
                else:
                    length_mm = seg.length(error=1e-4) * MM_PER_PX
                    n = max(2, math.ceil(length_mm / max(tolerance_mm, 0.05)))
                    for i in range(1, n + 1):
                        q = seg.point(i / n)
                        current.append((q.x, q.y))
        if len(current) > 1:
            polylines.append(current)

    # px naar mm en dubbele punten verwijderen
    out = []
    for pl in polylines:
        pts = [(x * MM_PER_PX, y * MM_PER_PX) for x, y in pl]
        clean = [pts[0]]
        for q in pts[1:]:
            if math.dist(q, clean[-1]) > 1e-4:
                clean.append(q)
        if len(clean) > 1:
            out.append(clean)
    return out


# --------------------------------------------------------------------------- #
# Plaatsen, schalen en ordenen
# --------------------------------------------------------------------------- #

def bbox(polys: list[list[Point]]):
    xs = [x for p in polys for x, _ in p]
    ys = [y for p in polys for _, y in p]
    return min(xs), min(ys), max(xs), max(ys)


def transform(polys, fn):
    return [[fn(x, y) for x, y in p] for p in polys]


def is_closed(p: list[Point]) -> bool:
    return len(p) > 2 and math.dist(p[0], p[-1]) < 0.05


def order_paths(polys: list[list[Point]]) -> list[list[Point]]:
    """Binnenste vormen eerst (gaten voor buitencontouren), daarbinnen nearest-neighbour."""
    boxes = [bbox([p]) for p in polys]

    def inside(a, b):
        return a != b and boxes[a][0] >= boxes[b][0] and boxes[a][1] >= boxes[b][1] \
            and boxes[a][2] <= boxes[b][2] and boxes[a][3] <= boxes[b][3]

    depth = [sum(1 for j in range(len(polys)) if is_closed(polys[j]) and inside(i, j))
             for i in range(len(polys))]

    result: list[list[Point]] = []
    pos: Point = (0.0, 0.0)
    for d in sorted(set(depth), reverse=True):
        todo = [polys[i] for i in range(len(polys)) if depth[i] == d]
        while todo:
            best_i, best_rev, best_dist = 0, False, float("inf")
            for i, p in enumerate(todo):
                d0 = math.dist(pos, p[0])
                if d0 < best_dist:
                    best_i, best_rev, best_dist = i, False, d0
                if not is_closed(p):
                    d1 = math.dist(pos, p[-1])
                    if d1 < best_dist:
                        best_i, best_rev, best_dist = i, True, d1
            p = todo.pop(best_i)
            if best_rev:
                p = p[::-1]
            elif is_closed(p):
                # begin een gesloten vorm op het punt dat het dichtst bij ligt
                k = min(range(len(p) - 1), key=lambda j: math.dist(pos, p[j]))
                p = p[k:-1] + p[:k + 1]
                best_dist = math.dist(pos, p[0])
            result.append(p)
            pos = p[-1]
    return result


def add_overcut(p: list[Point], overcut_mm: float) -> list[Point]:
    """Snij bij gesloten vormen een stukje door voorbij het beginpunt, zodat de vorm loskomt."""
    if overcut_mm <= 0 or not is_closed(p):
        return p
    extra, left = [], overcut_mm
    for a, b in zip(p, p[1:]):
        seg = math.dist(a, b)
        if seg >= left:
            t = left / seg
            extra.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
            break
        extra.append(b)
        left -= seg
    return p + extra
