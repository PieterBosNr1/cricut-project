#!/usr/bin/env python3
"""
cricut.py - cut SVG files on a Cricut Personal (CRV001) running the Freecut firmware.

Freecut protocol (115200 baud, 8N1, lines ended with CR):
    move <x> <y>     blade up, move
    draw <x> <y>     blade down, cut to point
    speed <n>        lower = faster (60 is about the maximum, 100 is safe)
    press <n>        0 = maximum pressure, 1023 = minimum pressure
    version / reset
    clear            (Freecut 0.2+) accept move/draw again after STOP
    lcd <text>       (Freecut 0.2+) show up to 16 characters on the display
After every line the machine replies with "<number queued>>".
Coordinates are whole steps, about 400 per inch.
  machine X = length of the mat (0..4800, 12 inch), the direction the mat rolls
  machine Y = width of the mat (0..2400, 6 inch), the direction of the blade head
The blade head parks at the top right of the mat (seen from the front of the machine): that is
(0, 0). X grows as the mat is pulled in (cuts move towards you), Y grows from right to left.
The firmware silently ignores coordinates outside the mat; this tool checks that beforehand.
Freecut 0.2 and later report the STOP button as "# stop" and ignore move/draw until "clear".
"""

from __future__ import annotations

import argparse
import math
import sys
import time
from dataclasses import dataclass, field

STEPS_PER_INCH = 400
STEPS_PER_MM = STEPS_PER_INCH / 25.4
MAX_X = 4800          # along the mat (steps)
MAX_Y = 2400          # across the mat (steps)
MAT_EDGE = 250        # negative X at which the mat rolls out
BAUD = 115200
MM_PER_PX = 25.4 / 96  # SVG user units (px) to mm

Point = tuple[float, float]


# --------------------------------------------------------------------------- #
# Read the SVG and flatten it into polylines (in mm, SVG orientation)
# --------------------------------------------------------------------------- #

def load_svg(path: str, tolerance_mm: float) -> list[list[Point]]:
    try:
        from svgelements import SVG, Shape, Path, Move, Close, Line, Text, Image
    except ImportError:
        sys.exit("svgelements is missing: pip install svgelements pyserial")

    svg = SVG.parse(path, reify=True, ppi=96)
    polylines: list[list[Point]] = []
    warned_text = warned_image = False

    for el in svg.elements():
        if isinstance(el, Text):
            if not warned_text:
                print("Note: text is skipped. Convert text to paths in Inkscape first "
                      "(Path > Object to Path).", file=sys.stderr)
                warned_text = True
            continue
        if isinstance(el, Image):
            if not warned_image:
                print("Note: bitmap images are skipped. In Inkscape, use "
                      "Path > Trace Bitmap.", file=sys.stderr)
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

    # px to mm, and remove duplicate points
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
# Placing, scaling and ordering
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
    """Innermost shapes first (holes before outer outlines), nearest neighbour within each level."""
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
                # start a closed shape at its point nearest to the blade
                k = min(range(len(p) - 1), key=lambda j: math.dist(pos, p[j]))
                p = p[k:-1] + p[:k + 1]
                best_dist = math.dist(pos, p[0])
            result.append(p)
            pos = p[-1]
    return result


def add_overcut(p: list[Point], overcut_mm: float) -> list[Point]:
    """For closed shapes, cut a little past the start point so the shape comes loose."""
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
    paths: list[list[tuple[int, int]]]       # in machine steps
    width_mm: float
    height_mm: float
    warnings: list[str] = field(default_factory=list)


def simplify(pts: list[tuple[int, int]], eps: float) -> list[tuple[int, int]]:
    """Ramer-Douglas-Peucker: drop points that deviate less than eps from the line.
    Fewer, longer segments mean fewer commands and a smoother cutting line."""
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
        sys.exit("No cuttable paths found in the SVG.")

    # 0. rotate a quarter turn clockwise (y points down, so (x, y) -> (-y, x))
    if args.rotate:
        polys = transform(polys, lambda x, y: (-y, x))

    # 1. scale (in SVG orientation, mm)
    x0, y0, x1, y1 = bbox(polys)
    w, h = x1 - x0, y1 - y0
    s = args.scale
    if args.width:
        s = args.width / w if w else 1
    elif args.height:
        s = args.height / h if h else 1
    polys = transform(polys, lambda x, y: (x * s, y * s))

    # 2. place: unless --absolute, move the design's top left to the offset
    if not args.absolute:
        x0, y0, _, _ = bbox(polys)
        ox, oy = args.offset
        polys = transform(polys, lambda x, y: (x - x0 + ox, y - y0 + oy))

    # 3. mat as it lies in front of you (u = from the left edge, v = from the top) to machine:
    #    X = along the mat, Y = across it from the right edge, where the blade head parks
    def to_machine(u, v):
        mx, my = v, MAX_Y / STEPS_PER_MM - u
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
        sys.exit(f"Design falls outside the mat: length {bx0:.1f}..{bx1:.1f} mm, width {by0:.1f}..{by1:.1f} mm. "
                 f"The cutting area is {MAX_Y / STEPS_PER_MM:.0f} mm wide and {MAX_X / STEPS_PER_MM:.0f} mm long. "
                 f"Use --width/--height/--scale, --offset or --rotate.")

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
    """SVG of the mat as it lies in front of you: the mat rolls from top to bottom."""
    mm = 1 / STEPS_PER_MM
    W, H = MAX_Y * mm, MAX_X * mm
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W + 20}mm" height="{H + 20}mm" '
             f'viewBox="-10 -10 {W + 20} {H + 20}">',
             f'<rect x="0" y="0" width="{W}" height="{H}" fill="#f4f1ea" stroke="#999" stroke-width="0.5"/>',
             f'<text x="{W}" y="-3" font-size="4" fill="#666" text-anchor="end">'
             'blade start point (0,0)</text>',
             f'<circle cx="{W}" cy="0" r="1.2" fill="#e33"/>']
    pos = (0, 0)
    for c in cmds:
        k, *a = c.split()
        if k not in ("move", "draw"):
            continue
        x, y = int(a[0]), int(a[1])
        # machine Y runs from the right edge, X downwards
        x1, y1, x2, y2 = W - pos[1] * mm, pos[0] * mm, W - y * mm, x * mm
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
# Serial communication
# --------------------------------------------------------------------------- #

class FreecutError(RuntimeError):
    pass


class FreecutStopped(FreecutError):
    """STOP was pressed on the machine (reported by Freecut 0.2 and later)."""


def firmware_version(text: str) -> tuple[int, int] | None:
    """(major, minor) from 'Freecut version 0.2' or 'Freecut v0.1'."""
    try:
        major, minor = text.split()[-1].lstrip("v").split(".")[:2]
        return int(major), int(minor)
    except (IndexError, ValueError):
        return None


def stop_heard(text: str) -> bool:
    return any(line.strip() == "# stop" for line in text.splitlines())


class Freecut:
    ERRORS = ("expected", "unknown command", "unrecognized")

    def __init__(self, port: str, verbose: bool = False):
        try:
            import serial
        except ImportError:
            sys.exit("pyserial is missing: pip install pyserial")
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
        raise FreecutError(f"No reply from the cutter (received: {buf!r}). "
                           "Is it switched on and running Freecut?")

    def send(self, line: str, timeout: float = 120) -> tuple[str, int]:
        if self.verbose:
            print(">>", line)
        self.ser.write((line + "\r").encode())
        text, queued = self._read_prompt(timeout)
        if stop_heard(text):
            raise FreecutStopped("STOP pressed on the machine.")
        if any(e in text for e in self.ERRORS):
            raise FreecutError(f"Cutter rejected '{line}': {text.strip()}")
        return text, queued

    def stream(self, cmds: list[str], progress=None, max_lines: int = 4, max_bytes: int = 96):
        """Send commands ahead without waiting for each reply.

        Freecut lifts the blade as soon as its queue (8 commands) is empty. If you wait for the
        reply after every short segment, the USB delay keeps draining that queue and the blade goes
        up and down on every segment. So we always keep a few lines 'in transit'.
        Limit: Freecut's input buffer is 128 bytes, so never more than max_bytes unacknowledged.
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
                    if stop_heard(text):
                        raise FreecutStopped("STOP pressed on the machine.")
                    if any(e in text for e in self.ERRORS):
                        raise FreecutError(f"Cutter rejected '{line}': {text.strip()}")
                return True
            raise FreecutError(f"No reply from the cutter ({len(inflight)} lines still in transit).")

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
        version = text.strip().splitlines()[0] if text.strip() else "?"
        if (firmware_version(version) or (0, 0)) >= (0, 2):
            # a STOP pressed earlier still blocks move/draw; a new run clears it
            self.send("clear", 3)
        return version

    def wait_idle(self, timeout: float = 600):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            _, queued = self.send("", 5)
            if queued == 0:
                time.sleep(0.5)  # last command has left the queue, but may still be running
                return
            time.sleep(0.3)

    def close(self):
        self.ser.close()


def run_commands(port: str, cmds: list[str], verbose: bool):
    dev = Freecut(port, verbose)
    print("Connected:", dev.sync())
    total = len(cmds)
    try:
        def progress(i, total):
            if not verbose and (i % 25 == 0 or i == total):
                print(f"\r{i}/{total} commands ({100 * i // total}%)", end="", flush=True)
        dev.stream(cmds, progress)
        print()
        dev.wait_idle()
        print("Done.")
    except FreecutStopped:
        print("\nSTOP pressed on the machine: blade up, cut stopped.")
    except KeyboardInterrupt:
        print("\nAborted. Blade up and back to the origin...")
        try:
            dev.send("move 0 0", 10)
        except Exception:
            print("That failed; press STOP on the machine.")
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
        raise argparse.ArgumentTypeError("use X,Y in mm, e.g. 10,10")


def add_job_args(p: argparse.ArgumentParser):
    p.add_argument("svg", help="SVG file")
    g = p.add_mutually_exclusive_group()
    g.add_argument("--width", type=float, help="scale the design to this width (mm)")
    g.add_argument("--height", type=float, help="scale the design to this height (mm)")
    g.add_argument("--scale", type=float, default=1.0, help="scale factor (default 1)")
    p.add_argument("--offset", type=parse_offset, default=(5.0, 5.0),
                   help="position of the design's top left on the mat, X,Y in mm, width first (default 5,5)")
    p.add_argument("--absolute", action="store_true",
                   help="use the SVG coordinates as they are (handy with a 152x305 mm "
                        "Inkscape page as a mat template)")
    p.add_argument("--rotate", action="store_true", help="rotate the design a quarter turn clockwise")
    p.add_argument("--flip-x", action="store_true", help="mirror along the length of the mat")
    p.add_argument("--flip-y", action="store_true", help="mirror across the width of the mat")
    p.add_argument("--speed", type=int, default=100, help="lower = faster, 60..250 (default 100)")
    p.add_argument("--pressure", type=int, default=400,
                   help="0 = maximum, 1023 = minimum (default 400, test first!)")
    p.add_argument("--passes", type=int, default=1, help="number of times to cut (thick material)")
    p.add_argument("--overcut", type=float, default=1.0,
                   help="mm to cut past the start of closed shapes (default 1)")
    p.add_argument("--tolerance", type=float, default=0.25,
                   help="max. length of segments on curves, mm (default 0.25)")
    p.add_argument("--simplify", type=float, default=0.05,
                   help="drop points that deviate less than this many mm from the line (default 0.05, 0 = off)")
    p.add_argument("--unload", action="store_true", help="roll the mat out afterwards")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="cricut",
                                 description="Cut SVG files on a Cricut Personal running the Freecut firmware.")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_info = sub.add_parser("info", help="show size, number of paths and estimated time")
    add_job_args(p_info)

    p_prev = sub.add_parser("preview", help="write a preview SVG of the mat")
    add_job_args(p_prev)
    p_prev.add_argument("-o", "--out", default="preview.svg")

    p_cut = sub.add_parser("cut", help="cut the design")
    add_job_args(p_cut)
    p_cut.add_argument("--port", help="serial port, e.g. /dev/cu.usbserial-1234, /dev/ttyUSB0 or COM3")
    p_cut.add_argument("--dry-run", metavar="FILE",
                       help="write the commands to a file instead of cutting")
    p_cut.add_argument("-y", "--yes", action="store_true", help="don't ask for confirmation")
    p_cut.add_argument("-v", "--verbose", action="store_true")

    p_send = sub.add_parser("send", help="send single commands, e.g.: cricut send --port X 'move 400 400'")
    p_send.add_argument("--port", required=True)
    p_send.add_argument("commands", nargs="+")

    p_file = sub.add_parser("run", help="run a command file (e.g. from --dry-run)")
    p_file.add_argument("file")
    p_file.add_argument("--port", required=True)
    p_file.add_argument("-v", "--verbose", action="store_true")

    p_sh = sub.add_parser("shell", help="interactive terminal with the cutter")
    p_sh.add_argument("--port", required=True)

    sub.add_parser("ports", help="list available serial ports")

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
        print("Connected:", dev.sync())
        try:
            if a.cmd == "send":
                for c in a.commands:
                    print(dev.send(c)[0].strip().rstrip(">").rstrip("0123456789").strip() or "ok")
            else:
                print("Type commands (move/draw/speed/press/version). Ctrl-D to quit.")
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
    summary = (f"{len(job.paths)} paths, {job.height_mm:.1f} x {job.width_mm:.1f} mm "
               f"(width x length on the mat), {len(cmds)} commands, about "
               + (f"{secs:.0f} s" if secs < 90 else f"{secs / 60:.1f} min"))

    if a.cmd == "info":
        print(summary)
    elif a.cmd == "preview":
        write_preview(job, cmds, a.out)
        print(summary)
        print(f"Preview written to {a.out} (red dashed = move with the blade up)")
    elif a.cmd == "cut":
        print(summary)
        if a.dry_run:
            with open(a.dry_run, "w") as f:
                f.write(f"# {summary}\n" + "\n".join(cmds) + "\n")
            print(f"Commands written to {a.dry_run}")
            return
        if not a.port:
            sys.exit("Give --port (see 'cricut ports'), or use --dry-run.")
        if not a.yes and input("Mat loaded and blade at the right depth? [y/N] ").lower() not in ("y", "j"):
            return
        run_commands(a.port, cmds, a.verbose)


if __name__ == "__main__":
    try:
        main()
    except FreecutError as e:
        sys.exit(str(e))
