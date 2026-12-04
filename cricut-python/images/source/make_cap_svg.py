import sys
from uno_svg import board, capacitor, Y_RIGHT
out_path, nano_part = sys.argv[1], sys.argv[2]
nano = open(nano_part).read().replace("</svg>", "").strip()
s = board(power_hl=("RESET", "GND")) + capacitor()
y0, y1 = Y_RIGHT["D13"] - 6, Y_RIGHT["~D10"] + 6
s.append(f'<path d="M480,{y0} h6 V{y1} h-6" fill="none" stroke="#333" stroke-width="1.2"/>')
s.append(f'<text x="491" y="{(y0+y1)/2-3}" font-size="8" fill="#333" font-weight="bold">wires to J5</text>')
s.append(f'<text x="491" y="{(y0+y1)/2+8}" font-size="8" fill="#555">(step 3)</text>')
g = Y_RIGHT["GND"]
s.append(f'<path d="M480,{g-5} h6 V{g+5} h-6" fill="none" stroke="#333" stroke-width="1.2"/>')
s.append(f'<text x="491" y="{g+3}" font-size="8" fill="#555">GND → J5 pin 6</text>')
body = "\n".join(s)
open(out_path, "w").write(f'''<svg xmlns="http://www.w3.org/2000/svg" width="1500" height="900" viewBox="0 0 1500 900" font-family="Helvetica, Arial, sans-serif">
  <rect width="1500" height="900" fill="#ffffff"/>
  <text x="750" y="44" text-anchor="middle" font-size="30" font-weight="bold" fill="#222">10 µF capacitor between RESET and GND on the Arduino</text>
  <text x="750" y="76" text-anchor="middle" font-size="19" fill="#555">Fit it only AFTER ArduinoISP is uploaded. Remove it when you want to upload other sketches again.</text>
  <defs><g id="cap">
    <rect x="-30" y="0" width="60" height="90" rx="10" fill="#1d3f9e"/><rect x="10" y="0" width="20" height="90" rx="6" fill="#c9d3ef"/>
    <text x="20" y="32" text-anchor="middle" font-size="20" font-weight="bold" fill="#1d3f9e">−</text>
    <text x="20" y="62" text-anchor="middle" font-size="20" font-weight="bold" fill="#1d3f9e">−</text></g></defs>
  <text x="380" y="125" text-anchor="middle" font-size="24" font-weight="bold" fill="#222">Arduino Uno</text>
  <g transform="translate(40 105) scale(1.4)">
{body}
  </g>
  <g font-size="17" fill="#222"><text x="40" y="870" font-weight="bold">10 µF capacitor:</text>
  <text x="200" y="870"><tspan font-weight="bold" fill="#d0342c">+</tspan> long leg → RESET  ·  <tspan font-weight="bold">−</tspan> leg on the striped side → GND</text></g>
  <line x1="870" y1="110" x2="870" y2="840" stroke="#ddd" stroke-width="2"/>
  <g transform="translate(130 0)">
  {nano}
  </g>
</svg>
''')
