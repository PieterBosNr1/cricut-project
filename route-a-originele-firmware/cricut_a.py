#!/usr/bin/env python3
"""
cricut_a.py - snij SVG-bestanden op een Cricut Personal met ORIGINELE firmware (v1.31/v1.34).

Spreekt hetzelfde protocol als libcutter (https://github.com/vangdfang/libcutter):
  - seriele poort 200000 baud, 8N2, geen flow control
  - start = 04 21 00 00 00, stop = 04 22 00 00 00
  - per punt een pakket van 14 bytes: 0D 40 + 12 bytes versleuteld (XXTEA/btea) met
    [padding, y, x] als little-endian uint32, en de MOVE- of LINE-sleutel
  - antwoord per punt: 5 bytes, eerste byte 04
  - eenheden: 404 per inch; x = over de breedte (0..6"), y = langs de mat (0..12")

De sleutels worden NIET meegeleverd. Geef je eigen sleutelbestand mee met --keys.
Snelheid en druk stel je in met de draaiknoppen op de machine.
"""
from __future__ import annotations

import argparse
import math
import struct
import sys
import time

from svg_paths import load_svg, bbox, transform, order_paths, add_overcut

UNITS_PER_INCH = 404.0
UNITS_PER_MM = UNITS_PER_INCH / 25.4
MAT_W_MM = 6 * 25.4             # breedte (x)
MAT_L_MM = 12 * 25.4            # lengte (y)
Y_MARGIN_MM = 0.5 * 25.4        # libcutter schuift alles 0,5" op zodat de mat niet uitvalt
BAUD = 200000
PADDING = 12345                 # zelfde vaste "random" waarde als libcutter
KEY_NAMES = [f"{kind}_KEY_{i}" for kind in ("MOVE", "LINE", "CURVE") for i in range(4)]


# --------------------------------------------------------------------------- #
# Sleutels en versleuteling
# --------------------------------------------------------------------------- #

def load_keys(path: str, need_curve: bool = False) -> dict[str, list[int]]:
    found: dict[str, int] = {}
    with open(path) as f:
        for line in f:
            parts = line.split()
            if parts and parts[0] == "#define":   # ook C-header-formaat: #define NAAM 0x...ul
                parts = parts[1:]
            if len(parts) >= 2 and parts[0] in KEY_NAMES:
                found[parts[0]] = int(parts[1].rstrip("uUlL"), 0) & 0xFFFFFFFF
    missing = [k for k in KEY_NAMES if k not in found]
    # CURVE-sleutels gebruiken we niet (curves worden lijnstukjes), dus die mogen ontbreken
    if not need_curve:
        missing = [k for k in missing if not k.startswith("CURVE")]
    if missing:
        sys.exit(f"Sleutelbestand mist: {', '.join(missing)}\n"
                 "Formaat per regel:  MOVE_KEY_0  0x0123abcd  (MOVE_KEY_0..3 en LINE_KEY_0..3)")
    kinds = ("MOVE", "LINE", "CURVE") if need_curve else ("MOVE", "LINE")
    return {kind: [found[f"{kind}_KEY_{i}"] for i in range(4)] for kind in kinds}


def btea_encode(v: list[int], k: list[int]) -> list[int]:
    """XXTEA-encryptie, identiek aan libcutter's btea() met n > 1."""
    M = 0xFFFFFFFF
    n = len(v)
    v = [x & M for x in v]
    delta = 0x9E3779B9
    z, s = v[n - 1], 0
    for _ in range(6 + 52 // n):
        s = (s + delta) & M
        e = (s >> 2) & 3
        for p in range(n):
            y = v[(p + 1) % n]
            mx = ((((z >> 5) ^ (y << 2) & M) + ((y >> 3) ^ (z << 4) & M)) & M) ^ \
                 (((s ^ y) + (k[(p & 3) ^ e] ^ z)) & M)
            v[p] = (v[p] + mx) & M
            z = v[p]
    return v


def point_packet(x_units: int, y_units: int, key: list[int]) -> bytes:
    enc = btea_encode([PADDING, y_units, x_units], key)
    return bytes([13, 0x40]) + struct.pack("<3I", *enc)


# --------------------------------------------------------------------------- #
# Job voorbereiden
# --------------------------------------------------------------------------- #

def prepare(a):
    polys = load_svg(a.svg, a.tolerance)
    if not polys:
        sys.exit("Geen snijbare paden gevonden in de SVG.")

    x0, y0, x1, y1 = bbox(polys)
    w, h = x1 - x0, y1 - y0
    s = a.scale
    if a.width:
        s = a.width / w if w else 1
    elif a.height:
        s = a.height / h if h else 1
    polys = transform(polys, lambda x, y: (x * s, y * s))

    if not a.absolute:
        x0, y0, _, _ = bbox(polys)
        ox, oy = a.offset
        polys = transform(polys, lambda x, y: (x - x0 + ox, y - y0 + oy))

    def to_mat(u, v):
        x, y = (v, u) if a.rotate else (u, v)
        if a.flip_x:
            x = MAT_W_MM - x
        if a.flip_y:
            y = MAT_L_MM - Y_MARGIN_MM - y
        return x, y
    polys = transform(polys, to_mat)
    polys = [add_overcut(p, a.overcut) for p in order_paths(polys)]

    bx0, by0, bx1, by1 = bbox(polys)
    if bx0 < 0 or by0 < 0 or bx1 > MAT_W_MM or by1 > MAT_L_MM - Y_MARGIN_MM:
        sys.exit(f"Ontwerp valt buiten de mat: breedte {bx0:.1f}..{bx1:.1f} mm, lengte {by0:.1f}..{by1:.1f} mm. "
                 f"Bruikbaar is {MAT_W_MM:.0f} mm breed en {MAT_L_MM - Y_MARGIN_MM:.0f} mm lang. "
                 "Gebruik --width/--height/--scale, --offset of --rotate.")

    # mm naar machine-eenheden (+0,5" marge in y, zoals libcutter)
    paths = []
    for p in polys:
        pts = []
        for x, y in p:
            q = (round(x * UNITS_PER_MM), round((y + Y_MARGIN_MM) * UNITS_PER_MM))
            if not pts or q != pts[-1]:
                pts.append(q)
        if len(pts) > 1:
            paths.append(pts)
    return paths, (bx1 - bx0, by1 - by0)


def steps(paths, passes):
    """Lijst van ('MOVE'|'LINE', x, y) in machine-eenheden."""
    out = []
    for _ in range(passes):
        for p in paths:
            out.append(("MOVE", *p[0]))
            out.extend(("LINE", x, y) for x, y in p[1:])
    out.append(("MOVE", 0, round(Y_MARGIN_MM * UNITS_PER_MM)))
    return out


# --------------------------------------------------------------------------- #
# Preview
# --------------------------------------------------------------------------- #

def write_preview(st, out):
    mm = 1 / UNITS_PER_MM
    W, H = MAT_W_MM, MAT_L_MM
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W + 20}mm" height="{H + 20}mm" '
             f'viewBox="-10 -10 {W + 20} {H + 20}">',
             f'<rect x="0" y="0" width="{W}" height="{H}" fill="#f4f1ea" stroke="#999" stroke-width="0.5"/>',
             f'<line x1="0" y1="{Y_MARGIN_MM}" x2="{W}" y2="{Y_MARGIN_MM}" stroke="#bbb" '
             'stroke-width="0.3" stroke-dasharray="2,2"/>',
             '<text x="0" y="-3" font-size="4" fill="#666">voorkant mat (gaat eerst de machine in)</text>']
    px, py = 0, round(Y_MARGIN_MM * UNITS_PER_MM)
    for kind, x, y in st:
        x1, y1, x2, y2 = px * mm, py * mm, x * mm, y * mm
        if kind == "MOVE":
            parts.append(f'<line x1="{x1:.2f}" y1="{y1:.2f}" x2="{x2:.2f}" y2="{y2:.2f}" '
                         'stroke="#e33" stroke-width="0.25" stroke-dasharray="1,1"/>')
        else:
            parts.append(f'<line x1="{x1:.2f}" y1="{y1:.2f}" x2="{x2:.2f}" y2="{y2:.2f}" '
                         'stroke="#123" stroke-width="0.3"/>')
        px, py = x, y
    parts.append("</svg>")
    with open(out, "w") as f:
        f.write("\n".join(parts))


# --------------------------------------------------------------------------- #
# Seriele communicatie
# --------------------------------------------------------------------------- #

class Cutter:
    def __init__(self, port: str, verbose=False):
        try:
            import serial
        except ImportError:
            sys.exit("pyserial ontbreekt: pip3 install pyserial")
        self.ser = serial.Serial(port, BAUD, bytesize=8, parity="N", stopbits=2, timeout=5,
                                 xonxoff=False, rtscts=False)
        self.verbose = verbose
        time.sleep(0.3)
        self.ser.reset_input_buffer()

    def _response(self) -> bytes:
        head = self.ser.read(1)
        if not head:
            return b""
        return head + self.ser.read(head[0])

    def identify(self):
        # De eerste vraag na het openen van de poort gaat vaak verloren (de machine
        # raakt de tel kwijt door een stoorbyte bij het openen), dus vaker proberen.
        old_timeout = self.ser.timeout
        self.ser.timeout = 1.5
        try:
            for _ in range(6):
                self.ser.reset_input_buffer()
                self.ser.write(bytes([4, 0x12, 0, 0, 0]))
                r = self._response()
                if len(r) == 7 and r[0] == 6:
                    # Een eerdere poging kan alsnog laat beantwoord worden: even
                    # wachten en die late antwoorden weggooien.
                    time.sleep(0.5)
                    self.ser.reset_input_buffer()
                    return r[2], r[4], r[6]
        finally:
            self.ser.timeout = old_timeout
        raise RuntimeError("Geen (geldig) antwoord op de versievraag. Staat de Cricut aan?")

    def _cmd32(self, c):
        time.sleep(0.25)
        self.ser.write(bytes([4, c, 0, 0, 0]))

    def start(self):
        self._cmd32(0x21)

    def stop(self):
        self._cmd32(0x22)

    def point(self, kind, x, y, keys):
        pkt = point_packet(x, y, keys[kind])
        if self.verbose:
            print(f"{kind:4} {x:5} {y:5}  {pkt.hex(' ')}")
        self.ser.write(pkt)
        r = self._response()
        while len(r) == 7 and r[0] == 6:    # laat antwoord op de versievraag overslaan
            r = self._response()
        if self.verbose:
            print(f"     antwoord: {r.hex(' ') or 'niets'}")
        if len(r) != 5 or r[0] != 4:
            raise RuntimeError(f"Onverwacht antwoord op {kind} {x},{y}: {r.hex(' ') or 'niets'}")

    def close(self):
        self.ser.close()


def connect(port, verbose):
    dev = Cutter(port, verbose)
    model, major, minor = dev.identify()
    print(f"Verbonden: model 0x{model:02x}, firmware v{major}.{minor:02d}")
    if model != 0x0A:
        print("Let op: dit is geen Cricut Personal; afmetingen kloppen mogelijk niet.")
    return dev


def run(port, st, keys, verbose):
    dev = connect(port, verbose)
    dev.stop()
    dev.start()
    try:
        for i, (kind, x, y) in enumerate(st, 1):
            dev.point(kind, x, y, keys)
            if not verbose and (i % 25 == 0 or i == len(st)):
                print(f"\r{i}/{len(st)} punten ({100 * i // len(st)}%)", end="", flush=True)
        print()
        time.sleep(1)
        print("Klaar.")
    except KeyboardInterrupt:
        print("\nAfgebroken.")
    finally:
        try:
            dev.stop()
        finally:
            dev.close()


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #

def test_square(a):
    """Vierkant van 1 inch, linksboven op 1",1" (plus de marge), om de sleutels los te testen."""
    keys = load_keys(a.keys, need_curve=(a.via == "curve"))
    u = round(UNITS_PER_INCH)
    m = round(Y_MARGIN_MM * UNITS_PER_MM)
    corners = [(u, u + m), (2 * u, u + m), (2 * u, 2 * u + m), (u, 2 * u + m), (u, u + m)]
    home = (0, m)
    dev = connect(a.port, a.verbose)
    dev.stop()
    dev.start()
    try:
        dev.point("MOVE", *corners[0], keys)
        # Geen pauzes: de machine reageert niet meer als er even niets binnenkomt.
        for p0, p3 in zip(corners, corners[1:]):
            if a.via == "move":
                dev.point("MOVE", *p3, keys)
            elif a.via == "line":
                dev.point("LINE", *p3, keys)
            else:   # recht stuk als bezier: begin, 1/3, 2/3, eind (zoals libcutter curve_to)
                for t in (0, 1 / 3, 2 / 3, 1):
                    dev.point("CURVE", round(p0[0] + t * (p3[0] - p0[0])),
                              round(p0[1] + t * (p3[1] - p0[1])), keys)
        dev.point("MOVE", *home, keys)
        time.sleep(1)
        print("Klaar.")
    except KeyboardInterrupt:
        print("\nAfgebroken.")
    finally:
        try:
            dev.stop()
        finally:
            dev.close()


def parse_offset(s):
    try:
        a, b = s.split(",")
        return float(a), float(b)
    except ValueError:
        raise argparse.ArgumentTypeError("gebruik X,Y in mm, bijv. 10,10")


def job_args(p):
    p.add_argument("svg")
    g = p.add_mutually_exclusive_group()
    g.add_argument("--width", type=float, help="schaal naar deze breedte (mm)")
    g.add_argument("--height", type=float, help="schaal naar deze hoogte (mm)")
    g.add_argument("--scale", type=float, default=1.0)
    p.add_argument("--offset", type=parse_offset, default=(5.0, 5.0),
                   help="positie linksboven op de mat, X,Y in mm (standaard 5,5)")
    p.add_argument("--absolute", action="store_true", help="SVG-coordinaten 1-op-1 gebruiken")
    p.add_argument("--rotate", action="store_true", help="90 graden draaien")
    p.add_argument("--flip-x", action="store_true", help="spiegelen over de breedte")
    p.add_argument("--flip-y", action="store_true", help="spiegelen over de lengte")
    p.add_argument("--passes", type=int, default=1)
    p.add_argument("--overcut", type=float, default=1.0, help="mm doorsnijden bij gesloten vormen")
    p.add_argument("--tolerance", type=float, default=0.25, help="lengte lijnstukjes bij curves (mm)")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="cricut_a",
                                 description="SVG snijden op een Cricut Personal met originele firmware.")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("info", help="formaat en aantal punten tonen")
    job_args(p)
    p = sub.add_parser("preview", help="preview-SVG van de mat schrijven")
    job_args(p)
    p.add_argument("-o", "--out", default="preview.svg")
    p = sub.add_parser("cut", help="snijden")
    job_args(p)
    p.add_argument("--port", required=True)
    p.add_argument("--keys", required=True, help="jouw sleutelbestand")
    p.add_argument("-y", "--yes", action="store_true")
    p.add_argument("-v", "--verbose", action="store_true")
    p = sub.add_parser("test-move", help="sleutels testen: mes omhoog naar 1\",1\" en terug, niets snijden")
    p.add_argument("--port", required=True)
    p.add_argument("--keys", required=True)
    p.add_argument("-v", "--verbose", action="store_true")
    p = sub.add_parser("test-square", help="vierkant van 1 inch via MOVE-, LINE- of CURVE-sleutel")
    p.add_argument("--via", choices=("move", "line", "curve"), required=True)
    p.add_argument("--port", required=True)
    p.add_argument("--keys", required=True)
    p.add_argument("-v", "--verbose", action="store_true")
    p = sub.add_parser("probe", help="alleen model en firmware opvragen")
    p.add_argument("--port", required=True)

    a = ap.parse_args(argv)

    if a.cmd == "probe":
        connect(a.port, False).close()
        return

    if a.cmd == "test-move":
        keys = load_keys(a.keys)
        print("Het mes blijft omhoog. Houd je hand bij de aan/uit-knop: met verkeerde sleutels "
              "kan de kop een onverwachte kant op gaan.")
        if input("Mat geladen? Doorgaan? [j/N] ").lower() not in ("j", "y"):
            return
        u = round(UNITS_PER_INCH)
        run(a.port, [("MOVE", u, u + round(Y_MARGIN_MM * UNITS_PER_MM)),
                     ("MOVE", 0, round(Y_MARGIN_MM * UNITS_PER_MM))], keys, a.verbose)
        print("Ging de kop 1 inch opzij en 1 inch de mat in, en weer terug? Dan kloppen je MOVE-sleutels.")
        return

    if a.cmd == "test-square":
        test_square(a)
        return

    paths, (w, h) = prepare(a)
    st = steps(paths, a.passes)
    summary = f"{len(paths)} paden, {w:.1f} x {h:.1f} mm (breedte x lengte), {len(st)} punten"

    if a.cmd == "info":
        print(summary)
    elif a.cmd == "preview":
        write_preview(st, a.out)
        print(summary)
        print(f"Preview geschreven naar {a.out} (rood gestippeld = mes omhoog)")
    elif a.cmd == "cut":
        keys = load_keys(a.keys)
        print(summary)
        print("Snelheid en druk stel je in met de draaiknoppen op de machine.")
        if not a.yes and input("Mat geladen en mes goed ingesteld? [j/N] ").lower() not in ("j", "y"):
            return
        run(a.port, st, keys, a.verbose)


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as e:
        sys.exit(str(e))
