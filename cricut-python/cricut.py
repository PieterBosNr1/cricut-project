#!/usr/bin/env python3
"""
cricut.py - snij SVG-bestanden op een Cricut Personal (CRV001) met Freecut-firmware.

Freecut-protocol (115200 baud, 8N1, regels afgesloten met CR):
    move <x> <y>     mes omhoog, verplaats
    draw <x> <y>     mes omlaag, snij naar punt
    speed <n>        lager = sneller (60 is ongeveer het maximum, 100 is veilig)
    press <n>        0 = maximale druk, 1023 = minimale druk
    version / reset
Na elke regel antwoordt de machine met "<aantal in wachtrij>>".
Coordinaten zijn hele stappen, ca. 400 per inch.
  machine-X = lengte van de mat (0..4800, 12 inch), richting waarin de mat rolt
  machine-Y = breedte van de mat (0..2400, 6 inch), richting van de meskop
Coordinaten buiten de mat negeert de firmware stilletjes; deze tool controleert dat vooraf.
"""

from __future__ import annotations

import argparse
import math
import sys
import time
from dataclasses import dataclass, field

STEPS_PER_INCH = 400
STEPS_PER_MM = STEPS_PER_INCH / 25.4
MAX_X = 4800          # langs de mat (stappen)
MAX_Y = 2400          # dwars over de mat (stappen)
MAT_EDGE = 250        # negatieve X waarmee de mat naar buiten rolt
BAUD = 115200
MM_PER_PX = 25.4 / 96  # SVG user units (px) naar mm

Point = tuple[float, float]


# --------------------------------------------------------------------------- #
# SVG inlezen en afvlakken tot polylines (in mm, SVG-orientatie)
# --------------------------------------------------------------------------- #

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


@dataclass
class Job:
    paths: list[list[tuple[int, int]]]       # in machinestappen
    width_mm: float
    height_mm: float
    warnings: list[str] = field(default_factory=list)


def simplify(pts: list[tuple[int, int]], eps: float) -> list[tuple[int, int]]:
    """Ramer-Douglas-Peucker: laat punten weg die minder dan eps van de lijn afwijken.
    Minder, langere lijnstukjes betekent minder commando's en een rustiger snijlijn."""
    if eps <= 0 or len(pts) < 3:
        return pts
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    stack = [(0, len(pts) - 1)]
    while stack:
        a, b = stack.pop()
        (ax, ay), (bx, by) = pts[a], pts[b]
        dx, dy = bx - ax, by - ay
        norm = math.hypot(dx, dy)
        best, idx = -1.0, -1
        for i in range(a + 1, b):
            px, py = pts[i]
            d = (abs(dy * (px - ax) - dx * (py - ay)) / norm) if norm else math.hypot(px - ax, py - ay)
            if d > best:
                best, idx = d, i
        if idx >= 0 and best > eps:
            keep[idx] = True
            stack += [(a, idx), (idx, b)]
    return [p for p, k in zip(pts, keep) if k]


def prepare(args) -> Job:
    polys = load_svg(args.svg, args.tolerance)
    if not polys:
        sys.exit("Geen snijbare paden gevonden in de SVG.")

    # 1. schalen (in SVG-orientatie, mm)
    x0, y0, x1, y1 = bbox(polys)
    w, h = x1 - x0, y1 - y0
    s = args.scale
    if args.width:
        s = args.width / w if w else 1
    elif args.height:
        s = args.height / h if h else 1
    polys = transform(polys, lambda x, y: (x * s, y * s))

    # 2. plaatsen: tenzij --absolute, linksboven van het ontwerp naar de offset
    if not args.absolute:
        x0, y0, _, _ = bbox(polys)
        ox, oy = args.offset
        polys = transform(polys, lambda x, y: (x - x0 + ox, y - y0 + oy))

    # 3. SVG (u=rechts, v=omlaag) naar machine: X = langs de mat, Y = over de breedte
    def to_machine(u, v):
        mx, my = (u, v) if args.rotate else (v, u)
        if args.flip_x:
            mx = MAX_X / STEPS_PER_MM - mx
        if args.flip_y:
            my = MAX_Y / STEPS_PER_MM - my
        return mx, my
    polys = transform(polys, to_machine)

    polys = [add_overcut(p, args.overcut) for p in order_paths(polys)]

    bx0, by0, bx1, by1 = bbox(polys)
    job = Job([], bx1 - bx0, by1 - by0)
    if bx0 < 0 or by0 < 0 or bx1 * STEPS_PER_MM > MAX_X or by1 * STEPS_PER_MM > MAX_Y:
        sys.exit(f"Ontwerp valt buiten de mat: lengte {bx0:.1f}..{bx1:.1f} mm, breedte {by0:.1f}..{by1:.1f} mm. "
                 f"Het snijvlak is {MAX_Y / STEPS_PER_MM:.0f} mm breed en {MAX_X / STEPS_PER_MM:.0f} mm lang. "
                 f"Gebruik --width/--height/--scale, --offset of --rotate.")

    for p in polys:
        steps = []
        for x, y in p:
            q = (round(x * STEPS_PER_MM), round(y * STEPS_PER_MM))
            if not steps or q != steps[-1]:
                steps.append(q)
        steps = simplify(steps, args.simplify * STEPS_PER_MM)
        if len(steps) > 1:
            job.paths.append(steps)
    return job


def commands(job: Job, args) -> list[str]:
    cmds = [f"speed {args.speed}", f"press {args.pressure}"]
    for _ in range(args.passes):
        for p in job.paths:
            cmds.append(f"move {p[0][0]} {p[0][1]}")
            cmds.extend(f"draw {x} {y}" for x, y in p[1:])
    cmds.append(f"move {-MAT_EDGE} 0" if args.unload else "move 0 0")
    return cmds


def estimate_seconds(cmds: list[str]) -> float:
    pos, speed, total = (0, 0), 100, 0.0
    for c in cmds:
        parts = c.split()
        if parts[0] == "speed":
            speed = int(parts[1])
        elif parts[0] in ("move", "draw"):
            x, y = int(parts[1]), int(parts[2])
            total += max(abs(x - pos[0]), abs(y - pos[1])) / (250_000 / speed)
            pos = (x, y)
    return total


# --------------------------------------------------------------------------- #
# Preview
# --------------------------------------------------------------------------- #

def write_preview(job: Job, cmds: list[str], out: str):
    """SVG van de mat zoals je hem voor je ziet liggen: de mat rolt van boven naar beneden."""
    mm = 1 / STEPS_PER_MM
    W, H = MAX_Y * mm, MAX_X * mm
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W + 20}mm" height="{H + 20}mm" '
             f'viewBox="-10 -10 {W + 20} {H + 20}">',
             f'<rect x="0" y="0" width="{W}" height="{H}" fill="#f4f1ea" stroke="#999" stroke-width="0.5"/>',
             '<text x="0" y="-3" font-size="4" fill="#666">oorsprong (0,0): beginpunt mes</text>']
    pos = (0, 0)
    for c in cmds:
        k, *a = c.split()
        if k not in ("move", "draw"):
            continue
        x, y = int(a[0]), int(a[1])
        x1, y1, x2, y2 = pos[1] * mm, pos[0] * mm, y * mm, x * mm
        if k == "move":
            parts.append(f'<line x1="{x1:.2f}" y1="{y1:.2f}" x2="{x2:.2f}" y2="{y2:.2f}" '
                         f'stroke="#e33" stroke-width="0.25" stroke-dasharray="1,1"/>')
            parts.append(f'<circle cx="{x2:.2f}" cy="{y2:.2f}" r="0.6" fill="#e33"/>')
        else:
            parts.append(f'<line x1="{x1:.2f}" y1="{y1:.2f}" x2="{x2:.2f}" y2="{y2:.2f}" '
                         f'stroke="#123" stroke-width="0.3"/>')
        pos = (x, y)
    parts.append("</svg>")
    with open(out, "w") as f:
        f.write("\n".join(parts))


# --------------------------------------------------------------------------- #
# Seriele communicatie
# --------------------------------------------------------------------------- #

class FreecutError(RuntimeError):
    pass


class Freecut:
    ERRORS = ("expected", "unknown command", "unrecognized")

    def __init__(self, port: str, verbose: bool = False):
        try:
            import serial
        except ImportError:
            sys.exit("pyserial ontbreekt: pip install pyserial")
        self.ser = serial.Serial(port, BAUD, bytesize=8, parity="N", stopbits=1, timeout=0.1)
        self.verbose = verbose
        time.sleep(0.3)
        self.ser.reset_input_buffer()

    def _read_prompt(self, timeout: float) -> tuple[str, int]:
        buf, end = b"", time.monotonic() + timeout
        while time.monotonic() < end:
            chunk = self.ser.read(64)
            if chunk:
                buf += chunk
                if buf.rstrip().endswith(b">"):
                    text = buf.decode(errors="replace")
                    tail = text.rstrip()[:-1].rsplit("\n", 1)[-1].strip()
                    queued = int(tail) if tail.lstrip("-").isdigit() else -1
                    return text, queued
        raise FreecutError(f"Geen antwoord van de cutter (ontvangen: {buf!r}). "
                           "Staat hij aan en draait Freecut?")

    def send(self, line: str, timeout: float = 120) -> tuple[str, int]:
        if self.verbose:
            print(">>", line)
        self.ser.write((line + "\r").encode())
        text, queued = self._read_prompt(timeout)
        if any(e in text for e in self.ERRORS):
            raise FreecutError(f"Cutter weigerde '{line}': {text.strip()}")
        return text, queued

    def stream(self, cmds: list[str], progress=None, max_lines: int = 4, max_bytes: int = 96):
        """Stuur commando's vooruit zonder op elk antwoord te wachten.

        Freecut tilt het mes op zodra zijn wachtrij (8 commando's) leeg is. Wacht je na elk kort
        lijnstukje op het antwoord, dan loopt die wachtrij steeds leeg door de USB-vertraging en
        gaat het mes bij elk stukje op en neer. Daarom houden we steeds een paar regels 'onderweg'.
        Grens: de invoerbuffer van Freecut is 128 bytes, dus nooit meer dan max_bytes onbevestigd.
        """
        from collections import deque
        inflight: deque[tuple[str, int]] = deque()
        buf = b""

        def pump(timeout: float):
            nonlocal buf
            end = time.monotonic() + timeout
            while time.monotonic() < end:
                chunk = self.ser.read(max(1, self.ser.in_waiting))
                if not chunk:
                    continue
                buf += chunk
                while b">" in buf:
                    reply, buf = buf.split(b">", 1)
                    text = reply.decode(errors="replace")
                    line, _ = inflight.popleft() if inflight else ("?", 0)
                    if any(e in text for e in self.ERRORS):
                        raise FreecutError(f"Cutter weigerde '{line}': {text.strip()}")
                return True
            raise FreecutError(f"Geen antwoord van de cutter (nog {len(inflight)} regels onderweg).")

        for i, c in enumerate(cmds, 1):
            data = (c + "\r").encode()
            while inflight and (len(inflight) >= max_lines
                                or sum(n for _, n in inflight) + len(data) > max_bytes):
                pump(120)
            if self.verbose:
                print(">>", c)
            self.ser.write(data)
            inflight.append((c, len(data)))
            if progress:
                progress(i, len(cmds))
        while inflight:
            pump(120)

    def sync(self) -> str:
        self.ser.write(b"\r")
        self._read_prompt(3)
        text, _ = self.send("version", 3)
        return text.strip().splitlines()[0] if text.strip() else "?"

    def wait_idle(self, timeout: float = 600):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            _, queued = self.send("", 5)
            if queued == 0:
                time.sleep(0.5)  # laatste commando is uit de wachtrij, maar mogelijk nog bezig
                return
            time.sleep(0.3)

    def close(self):
        self.ser.close()


def run_commands(port: str, cmds: list[str], verbose: bool):
    dev = Freecut(port, verbose)
    print("Verbonden:", dev.sync())
    total = len(cmds)
    try:
        def progress(i, total):
            if not verbose and (i % 25 == 0 or i == total):
                print(f"\r{i}/{total} commando's ({100 * i // total}%)", end="", flush=True)
        dev.stream(cmds, progress)
        print()
        dev.wait_idle()
        print("Klaar.")
    except KeyboardInterrupt:
        print("\nAfgebroken. Mes omhoog en terug naar de oorsprong...")
        try:
            dev.send("move 0 0", 10)
        except Exception:
            print("Lukt niet; druk op STOP op de machine.")
    finally:
        dev.close()


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #

def parse_offset(s: str) -> tuple[float, float]:
    try:
        a, b = s.split(",")
        return float(a), float(b)
    except ValueError:
        raise argparse.ArgumentTypeError("gebruik X,Y in mm, bijv. 10,10")


def add_job_args(p: argparse.ArgumentParser):
    p.add_argument("svg", help="SVG-bestand")
    g = p.add_mutually_exclusive_group()
    g.add_argument("--width", type=float, help="schaal ontwerp naar deze breedte (mm)")
    g.add_argument("--height", type=float, help="schaal ontwerp naar deze hoogte (mm)")
    g.add_argument("--scale", type=float, default=1.0, help="schaalfactor (standaard 1)")
    p.add_argument("--offset", type=parse_offset, default=(5.0, 5.0),
                   help="positie linksboven van het ontwerp op de mat, X,Y in mm (standaard 5,5)")
    p.add_argument("--absolute", action="store_true",
                   help="gebruik de SVG-coordinaten zoals ze zijn (handig met een 152x305 mm "
                        "Inkscape-pagina als mat-sjabloon)")
    p.add_argument("--rotate", action="store_true", help="draai het ontwerp 90 graden")
    p.add_argument("--flip-x", action="store_true", help="spiegel langs de lengte van de mat")
    p.add_argument("--flip-y", action="store_true", help="spiegel over de breedte van de mat")
    p.add_argument("--speed", type=int, default=100, help="lager = sneller, 60..250 (standaard 100)")
    p.add_argument("--pressure", type=int, default=400,
                   help="0 = maximaal, 1023 = minimaal (standaard 400, test eerst!)")
    p.add_argument("--passes", type=int, default=1, help="aantal keer snijden (dik materiaal)")
    p.add_argument("--overcut", type=float, default=1.0,
                   help="mm doorsnijden voorbij het begin van gesloten vormen (standaard 1)")
    p.add_argument("--tolerance", type=float, default=0.25,
                   help="max. lengte van lijnstukjes bij curves, mm (standaard 0.25)")
    p.add_argument("--simplify", type=float, default=0.05,
                   help="laat punten weg die minder dan dit aantal mm van de lijn afwijken (standaard 0.05, 0 = uit)")
    p.add_argument("--unload", action="store_true", help="mat uitrollen na afloop")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="cricut",
                                 description="SVG snijden op een Cricut Personal met Freecut-firmware.")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_info = sub.add_parser("info", help="toon formaat, aantal paden en geschatte tijd")
    add_job_args(p_info)

    p_prev = sub.add_parser("preview", help="schrijf een preview-SVG van de mat")
    add_job_args(p_prev)
    p_prev.add_argument("-o", "--out", default="preview.svg")

    p_cut = sub.add_parser("cut", help="snij het ontwerp")
    add_job_args(p_cut)
    p_cut.add_argument("--port", help="seriele poort, bijv. /dev/ttyUSB0 of COM3")
    p_cut.add_argument("--dry-run", metavar="BESTAND",
                       help="schrijf de commando's naar een bestand in plaats van te snijden")
    p_cut.add_argument("-y", "--yes", action="store_true", help="niet om bevestiging vragen")
    p_cut.add_argument("-v", "--verbose", action="store_true")

    p_send = sub.add_parser("send", help="stuur losse commando's, bijv: cricut send --port X 'move 400 400'")
    p_send.add_argument("--port", required=True)
    p_send.add_argument("commands", nargs="+")

    p_file = sub.add_parser("run", help="voer een commandobestand uit (bijv. van --dry-run)")
    p_file.add_argument("file")
    p_file.add_argument("--port", required=True)
    p_file.add_argument("-v", "--verbose", action="store_true")

    p_sh = sub.add_parser("shell", help="interactieve terminal met de cutter")
    p_sh.add_argument("--port", required=True)

    sub.add_parser("ports", help="toon beschikbare seriele poorten")

    a = ap.parse_args(argv)

    if a.cmd == "ports":
        from serial.tools import list_ports
        for p in list_ports.comports():
            print(f"{p.device:20} {p.description}")
        return

    if a.cmd in ("send", "shell", "run"):
        if a.cmd == "run":
            with open(a.file) as f:
                cmds = [l.strip() for l in f if l.strip() and not l.startswith("#")]
            run_commands(a.port, cmds, a.verbose)
            return
        dev = Freecut(a.port)
        print("Verbonden:", dev.sync())
        try:
            if a.cmd == "send":
                for c in a.commands:
                    print(dev.send(c)[0].strip().rstrip(">").rstrip("0123456789").strip() or "ok")
            else:
                print("Typ commando's (move/draw/speed/press/version). Ctrl-D om te stoppen.")
                while True:
                    try:
                        line = input("freecut> ")
                    except EOFError:
                        break
                    try:
                        print(dev.send(line.strip())[0].strip().rstrip(">").rstrip("0123456789").strip() or "ok")
                    except FreecutError as e:
                        print(e)
        finally:
            dev.close()
        return

    job = prepare(a)
    cmds = commands(job, a)
    secs = estimate_seconds(cmds)
    summary = (f"{len(job.paths)} paden, {job.height_mm:.1f} x {job.width_mm:.1f} mm "
               f"(breedte x lengte op de mat), {len(cmds)} commando's, ca. "
               + (f"{secs:.0f} s" if secs < 90 else f"{secs / 60:.1f} min"))

    if a.cmd == "info":
        print(summary)
    elif a.cmd == "preview":
        write_preview(job, cmds, a.out)
        print(summary)
        print(f"Preview geschreven naar {a.out} (rood gestippeld = verplaatsing met mes omhoog)")
    elif a.cmd == "cut":
        print(summary)
        if a.dry_run:
            with open(a.dry_run, "w") as f:
                f.write(f"# {summary}\n" + "\n".join(cmds) + "\n")
            print(f"Commando's geschreven naar {a.dry_run}")
            return
        if not a.port:
            sys.exit("Geef --port op (zie 'cricut ports'), of gebruik --dry-run.")
        if not a.yes and input("Mat geladen en mes op de juiste diepte? [j/N] ").lower() not in ("j", "y"):
            return
        run_commands(a.port, cmds, a.verbose)


if __name__ == "__main__":
    try:
        main()
    except FreecutError as e:
        sys.exit(str(e))
