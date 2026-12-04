"""Uno top-view drawing (local coords ~480x520) shared by the capacitor and wiring diagrams."""

ORANGE, TAN, GREY, RED, BLACK = "#f28c28", "#f5b470", "#6d6e71", "#d0342c", "#111"
HL = "#ff3b30"

POWER = ["NC", "IOREF", "RESET", "+3V3", "+5V", "GND", "GND2", "VIN"]
Y_POWER = {n: 232 + i * 15.6 for i, n in enumerate(POWER)}
RIGHT_TOP = ["D19/SCL", "D18/SDA", "AREF", "GND", "D13", "D12", "~D11", "~D10", "~D9", "D8"]
RIGHT_BOT = ["D7", "~D6", "~D5", "D4", "~D3", "D2", "D1/TX", "D0/RX"]
Y_RIGHT = {n: 174 + i * 15.8 for i, n in enumerate(RIGHT_TOP)}
Y_RIGHT.update({n: 341 + i * 15.8 for i, n in enumerate(RIGHT_BOT)})
X_LEFT_PIN, X_RIGHT_PIN, X_RIGHT_PILL_END = 89, 388, 476


def _pill(a, x, y, w, text, fill, fg="#fff", stroke=None, hl=False, opacity=1):
    op = f' opacity="{opacity}"' if opacity != 1 else ""
    st = f' stroke="{stroke}" stroke-width="1"' if stroke else ""
    if hl:
        a(f'<rect x="{x-2}" y="{y-7.5}" width="{w+4}" height="15" rx="7.5" fill="none" stroke="{HL}" stroke-width="2"/>')
    a(f'<g{op}><rect x="{x}" y="{y-5.5}" width="{w}" height="11" rx="5.5" fill="{fill}"{st}/>'
      f'<text x="{x+w/2}" y="{y+3}" text-anchor="middle" font-size="7.5" font-weight="bold" fill="{fg}" '
      f'font-family="Menlo, monospace">{text}</text></g>')


def _pin(a, x, y):
    a(f'<rect x="{x-4}" y="{y-4}" width="8" height="8" fill="#2a2a2a"/>')
    a(f'<rect x="{x-2.2}" y="{y-2.2}" width="4.4" height="4.4" fill="#c9a227"/>')


def board(right_pills=None, right_fade=False, power_hl=(), no_5v=False):
    """Return SVG (local coords). right_pills: {name: (label, color)} overrides for right header."""
    s = []
    a = s.append
    right_pills = right_pills or {}
    a('<path d="M80,60 H398 Q403,60 403,65 V462 Q403,467 398,467 H102 L75,442 V65 Q75,60 80,60 Z" fill="#17899b"/>')
    for cx, cy in [(90, 145), (388, 152), (120, 466), (293, 466)]:
        a(f'<circle cx="{cx}" cy="{cy}" r="10" fill="#fff"/>')
    a('<rect x="95" y="50" width="56" height="80" fill="#151515"/><rect x="89" y="44" width="68" height="8" fill="#2b2b2b"/>')
    a('<rect x="275" y="20" width="72" height="95" fill="#a9abae"/>')
    for i in range(8):
        a(f'<line x1="279" y1="{26+i*11}" x2="343" y2="{26+i*11}" stroke="#c4c6c8" stroke-width="3"/>')
    a('<rect x="362" y="72" width="38" height="38" rx="3" fill="#b8b8b8"/><circle cx="381" cy="91" r="11" fill="#e2e2e2"/>')
    a('<rect x="162" y="95" width="40" height="28" fill="#151515"/><rect x="170" y="86" width="24" height="10" fill="#555"/>')
    a('<rect x="215" y="74" width="44" height="18" fill="#cfcfcf"/><rect x="229" y="74" width="16" height="18" fill="#151515"/>')
    for cy in (172, 215):
        a(f'<circle cx="129" cy="{cy}" r="17" fill="#c9c9c9"/><circle cx="129" cy="{cy}" r="8" fill="#e6e6e6"/>')
    a('<rect x="82" y="175" width="16" height="36" fill="#151515"/><rect x="190" y="166" width="22" height="30" fill="#151515"/>')
    a('<rect x="222" y="148" width="28" height="68" rx="14" fill="#c8cdd0"/><rect x="270" y="165" width="36" height="34" fill="#151515"/>')
    for cx in (316, 332):
        for cy in (172, 188):
            a(f'<circle cx="{cx}" cy="{cy}" r="5" fill="#a9b4b8"/>')
    a('<rect x="343" y="150" width="30" height="46" rx="4" fill="#151515"/>')
    for cx in (351, 365):
        for cy in (158, 173, 188):
            a(f'<circle cx="{cx}" cy="{cy}" r="4" fill="#333"/>')
    for x, y, w, h in [(256, 128, 8, 14), (290, 128, 20, 10), (320, 128, 8, 14), (345, 130, 22, 12), (212, 225, 22, 10),
                       (256, 225, 8, 14), (318, 225, 20, 10), (163, 186, 10, 8), (163, 210, 10, 8), (224, 305, 12, 18),
                       (232, 420, 26, 12), (268, 413, 18, 10)]:
        a(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#151515"/>')
    a('<rect x="150" y="234" width="50" height="222" fill="#151515"/>')
    for i in range(14):
        y = 240 + i * 15.7
        a(f'<rect x="144" y="{y}" width="6" height="5" fill="#9a9a9a"/><rect x="200" y="{y}" width="6" height="5" fill="#9a9a9a"/>')
    a('<rect x="143" y="338" width="64" height="13" rx="6.5" fill="#f3cf3a"/>')
    a('<text x="175" y="347.5" text-anchor="middle" font-size="7.5" font-weight="bold" fill="#111" font-family="Menlo, monospace">ATMEGA328P</text>')
    a('<rect x="223" y="444" width="46" height="32" rx="4" fill="#151515"/>')
    for cx in (232, 246, 260):
        for cy in (452, 467):
            a(f'<circle cx="{cx}" cy="{cy}" r="4" fill="#333"/>')
    a('<rect x="83" y="225" width="13" height="124" fill="#1b1b1b"/><rect x="83" y="364" width="13" height="94" fill="#1b1b1b"/>')
    a('<rect x="381" y="166" width="13" height="158" fill="#1b1b1b"/><rect x="381" y="333" width="13" height="126" fill="#1b1b1b"/>')

    style = {"NC": ("#fff", GREY, GREY), "IOREF": (GREY, "#fff", None), "RESET": (GREY, "#fff", None),
             "GND": (BLACK, "#fff", None), "GND2": (BLACK, "#fff", None)}
    for n in POWER:
        y = Y_POWER[n]
        a(f'<line x1="56" y1="{y}" x2="89" y2="{y}" stroke="#9aa" stroke-width="0.8"/>')
        if n in ("+3V3", "+5V", "VIN"):
            _pill(a, 4, y, 32, n, RED)
            badge = "IN" if n == "VIN" else "OUT"
            a(f'<rect x="37" y="{y-5}" width="18" height="10" rx="5" fill="#fff" stroke="{RED}" stroke-width="1"/>')
            a(f'<text x="46" y="{y+2.6}" text-anchor="middle" font-size="6" font-weight="bold" fill="{RED}" font-family="Menlo, monospace">{badge}</text>')
        else:
            fill, fg, stroke = style[n]
            _pill(a, 4, y, 51, n.replace("2", ""), fill, fg, stroke, hl=n in power_hl)
        _pin(a, X_LEFT_PIN, y)
    if no_5v:
        y = Y_POWER["+5V"]
        a(f'<path d="M-14,{y-6} l12,12 M-2,{y-6} l-12,12" stroke="{HL}" stroke-width="2.5"/>')
    for i in range(6):
        y = 372 + i * 15.8
        a(f'<line x1="56" y1="{y}" x2="89" y2="{y}" stroke="#9aa" stroke-width="0.8"/>')
        _pill(a, 4, y, 20, f"A{i}", TAN, "#5a3410")
        _pill(a, 26, y, 29, f"D{14+i}", ORANGE)
        _pin(a, X_LEFT_PIN, y)
    for n, y in Y_RIGHT.items():
        if n in right_pills:
            label, color = right_pills[n]
            _pin(a, X_RIGHT_PIN, y)
            continue  # wire + label drawn by caller
        a(f'<line x1="388" y1="{y}" x2="424" y2="{y}" stroke="#9aa" stroke-width="0.8"/>')
        fill = BLACK if n == "GND" else GREY if n == "AREF" else ORANGE
        _pill(a, 424, y, 52, n, fill, opacity=0.3 if right_fade else 1)
        _pin(a, X_RIGHT_PIN, y)
    a('<text x="240" y="512" text-anchor="middle" font-size="9" font-weight="bold" fill="#333" font-family="Menlo, monospace">TOP VIEW</text>')
    return s


def capacitor(labels=True):
    """10uF cap on RESET + first GND, local coords."""
    s = []
    a = s.append
    yr, yg = Y_POWER["RESET"], Y_POWER["GND"]
    for y in (yr, yg):
        a(f'<circle cx="89" cy="{y}" r="6.5" fill="none" stroke="{HL}" stroke-width="2"/>')
    a(f'<polyline points="89,{yr} 106,{yr} 106,272 116,272" fill="none" stroke="#b5b5b5" stroke-width="2.2" stroke-linejoin="round"/>')
    a(f'<polyline points="89,{yg} 106,{yg} 106,288 116,288" fill="none" stroke="#b5b5b5" stroke-width="2.2" stroke-linejoin="round"/>')
    a('<rect x="116" y="263" width="27" height="34" rx="5" fill="#1d3f9e" stroke="#0d235f" stroke-width="0.8"/>')
    a('<rect x="116" y="285" width="27" height="12" rx="4" fill="#c9d3ef"/>')
    a('<text x="124" y="294" text-anchor="middle" font-size="9" font-weight="bold" fill="#1d3f9e">−</text>')
    a('<text x="136" y="294" text-anchor="middle" font-size="9" font-weight="bold" fill="#1d3f9e">−</text>')
    a('<text x="129.5" y="279" text-anchor="middle" font-size="7" fill="#fff" font-weight="bold">10µF</text>')
    if labels:
        # +/- badges on the legs, right where they leave the header
        a(f'<circle cx="106" cy="{(yr+272)/2}" r="5" fill="#fff" stroke="{RED}" stroke-width="1.2"/>'
          f'<text x="106" y="{(yr+272)/2+3.3}" text-anchor="middle" font-size="9" font-weight="bold" fill="{RED}">+</text>')
        a(f'<circle cx="106" cy="{(yg+288)/2}" r="5" fill="#fff" stroke="#111" stroke-width="1.2"/>'
          f'<text x="106" y="{(yg+288)/2+3.3}" text-anchor="middle" font-size="9" font-weight="bold" fill="#111">−</text>')
    return s
