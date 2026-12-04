import sys
from uno_svg import board, capacitor, Y_RIGHT, X_RIGHT_PIN, X_RIGHT_PILL_END, _pill
out_path = sys.argv[1]
SX, SY, K = 40, 110, 1.4
G = lambda x, y: (SX + K * x, SY + K * y)

RED, YEL, GRN, BLU, BLK = "#e53935", "#f2b705", "#2ea043", "#3b7be0", "#222"
J5X = {9: 1150, 7: 1210, 5: 1270, 3: 1330, 1: 1390, 10: 1150, 8: 1210, 6: 1270, 4: 1330, 2: 1390}
J5Y = lambda p: 440 if p % 2 else 500
# (uno pin, label, color, j5 pin, signal, route)
wires = [
    ("GND", "GND", BLK, 6, "GND", ("down", 1010, 600)),
    ("D13", "D13", YEL, 3, "SCK", ("up", 790, 330)),
    ("D12", "D12", RED, 1, "PDO", ("up", 810, 300)),
    ("~D11", "D11", GRN, 4, "PDI", ("down", 770, 640)),
    ("~D10", "D10", BLU, 5, "RESET", ("up", 830, 360)),
]
uno = board(right_pills={w[0]: (w[1], w[2]) for w in wires}, right_fade=True, no_5v=True) + capacitor()
out = []
o = out.append
for un, lab, col, jp, sig, (d, lane, turn) in wires:
    x0, y0 = G(X_RIGHT_PIN, Y_RIGHT[un])
    xp, yp = J5X[jp], J5Y(jp)
    pts = f"{x0},{y0} {lane},{y0} {lane},{turn} {xp},{turn} {xp},{yp}"
    o(f'<polyline points="{pts}" fill="none" stroke="#fff" stroke-width="10" stroke-linejoin="round"/>')
    o(f'<polyline points="{pts}" fill="none" stroke="{col}" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/>')
labels = []
for un, lab, col, jp, sig, _ in wires:
    _pill(labels.append, 424, Y_RIGHT[un], 52, lab, col, "#111" if col == YEL else "#fff")

# J5 header
j = []
a = j.append
a('<text x="1260" y="262" text-anchor="middle" font-size="24" font-weight="bold" fill="#222">Cricut J5</text>')
a('<text x="1260" y="286" text-anchor="middle" font-size="15" fill="#555">top view, board edge at the bottom</text>')
a('<path d="M1095,395 H1235 V410 H1305 V395 H1435 Q1445,395 1445,405 V545 Q1445,555 1435,555 H1095 Q1085,555 1085,545 V405 Q1085,395 1095,395 Z" fill="#1a1a1a"/>')
used = {w[3]: w[2] for w in wires}
for p in range(1, 11):
    x, y = J5X[p], J5Y(p)
    if p in used:
        a(f'<rect x="{x-14}" y="{y-14}" width="28" height="28" fill="{used[p]}" stroke="#fff" stroke-width="3"/>')
    else:
        a(f'<rect x="{x-11}" y="{y-11}" width="22" height="22" fill="#4a4a4a" stroke="#777" stroke-width="1.5"/>')
    a(f'<text x="{x+26}" y="{y+6}" text-anchor="middle" font-size="16" font-weight="bold" fill="#fff">{p}</text>')
a('<text x="1470" y="447" font-size="16" font-weight="bold" fill="#444">R80</text>')
a('<path d="M1455,440 h12" stroke="#444" stroke-width="1.5"/>')
a('<text x="1265" y="697" text-anchor="middle" font-size="14" fill="#555">▼ edge of the board ("to Cartridge &amp; STK-500")</text>')
a('<text x="1265" y="724" text-anchor="middle" font-size="15" fill="#555">pin 1 = top right, next to R80 · grey pins stay empty</text>')
# legend
for i, (un, lab, col, jp, sig, _) in enumerate(sorted(wires, key=lambda w: w[3])):
    x = 905 + i * 115
    a(f'<rect x="{x}" y="760" width="105" height="78" rx="10" fill="{col}"/>')
    fg = "#111" if col == YEL else "#fff"
    a(f'<text x="{x+52}" y="785" text-anchor="middle" font-size="15" font-weight="bold" fill="{fg}">J5 pin {jp}</text>')
    a(f'<text x="{x+52}" y="808" text-anchor="middle" font-size="18" font-weight="bold" fill="{fg}">{sig}</text>')
    a(f'<text x="{x+52}" y="829" text-anchor="middle" font-size="14" fill="{fg}">← Uno {lab}</text>')

svg = f'''<svg xmlns="http://www.w3.org/2000/svg" width="1500" height="920" viewBox="0 0 1500 920" font-family="Helvetica, Arial, sans-serif">
  <rect width="1500" height="920" fill="#ffffff"/>
  <text x="750" y="44" text-anchor="middle" font-size="30" font-weight="bold" fill="#222">Wiring: Arduino Uno (ArduinoISP) → Cricut J5</text>
  <text x="750" y="76" text-anchor="middle" font-size="19" fill="#555">Unplug both before wiring. Use loose female-to-female jumper wires, not an ISP cable.</text>
  <text x="380" y="125" text-anchor="middle" font-size="24" font-weight="bold" fill="#222">Arduino Uno</text>
  <g transform="translate({SX} {SY}) scale({K})">
{chr(10).join(uno)}
  </g>
{chr(10).join(out)}
  <g transform="translate({SX} {SY}) scale({K})">
{chr(10).join(labels)}
  </g>
{chr(10).join(j)}
  <g font-size="16" fill="#222">
    <text x="40" y="870"><tspan fill="#ff3b30" font-weight="bold">✕ 5V stays unconnected</tspan> — the Cricut runs on its own power supply.</text>
    <text x="40" y="896">The 10 µF capacitor (RESET–GND) stays on the Uno. Nano: same pin names (D10–D13, GND).</text>
  </g>
</svg>
'''
open(out_path, "w").write(svg)
