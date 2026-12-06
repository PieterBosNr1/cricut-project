# Cutting with a Cricut from Python (Freecut)

*Nederlandse versie: [README-nl.md](README-nl.md)*

Command-line tool to cut SVG files on a **Cricut Personal (CRV001)** running the open firmware **Freecut** by the Freecut authors (GPL v2, see [Credits and license](#credits-and-license)).

> ⚠️ Flashing Freecut erases the original firmware **permanently**. Cartridges no longer work afterwards. There is no way back.

## 1. Flash Freecut (once)

You need:
- an AVR programmer (USBasp, AVRISP mkII, or an Arduino running the *ArduinoISP* sketch)
- `avr-gcc`, `avr-libc` and `avrdude`

**Building the firmware:** there are two versions. [`../freecut-v1/`](../freecut-v1/) is the original Freecut and builds `freecut-v1.hex`; [`../freecut-v2/`](../freecut-v2/) is my version with new features and builds `freecut-v2.hex`. Each folder has a `BUILDING.md`.

**Only flashing?** Then you don't need to install anything: `freecut-v2.hex` (recommended) and `freecut-v1.hex` are ready, and the Arduino IDE has its own avrdude. See [FLASHING-WITH-ARDUINO.md](FLASHING-WITH-ARDUINO.md).

**Connecting.** Open the machine and find connector **J5** (the cartridge connector) on the motherboard.

| J5 | AVR programmer |
|----|-----|
| 1  | PDO (→ MISO) |
| 3  | SCK |
| 4  | PDI (→ MOSI) |
| 5  | RESET |
| 6  | GND |

Note: the ATmega128 is programmed through its PDI/PDO pins, not MOSI/MISO. That's why PDO goes to the programmer's MISO and PDI to its MOSI. The Cricut must be switched on during flashing, on its own power supply.

**Flashing** (example with a USBasp):

```bash
avrdude -c usbasp -p m128 -U flash:w:freecut-v2.hex:i
```

Afterwards the machine beeps and the display shows `Freecut v0.2`.

## 2. Install the tool

```bash
python3 -m venv .venv               # once
source .venv/bin/activate           # every new terminal
pip install -r requirements.txt     # svgelements + pyserial (+ shapely for the design scripts)
python3 cricut.py ports             # find the Cricut's port
```

- Linux: usually `/dev/ttyUSB0`. Add yourself to the `dialout` group: `sudo usermod -aG dialout $USER`
- macOS: `/dev/cu.usbserial-…`
- Windows: `COM3` or similar

## 3. Usage

```bash
python3 cricut.py info    design.svg --width 80          # size, number of paths, estimated time
python3 cricut.py preview design.svg --width 80          # writes preview.svg of the mat
python3 cricut.py cut     design.svg --width 80 --port /dev/ttyUSB0
python3 cricut.py cut     design.svg --dry-run job.txt   # only write the commands to a file
python3 cricut.py run     job.txt --port /dev/ttyUSB0    # run a command file
python3 cricut.py shell   --port /dev/ttyUSB0            # manual: move 400 400, draw 800 400, ...
python3 cricut.py send    --port /dev/ttyUSB0 "move 0 0"
```

Load the mat with the keypad (the bottom-right key is unload, the one to its left is load).

Positions are on the mat as it lies in front of the machine: `--offset` is measured from the mat's left and top edges, and the design is cut the way it looks in the SVG. The blade head starts at the top right of the mat.

**Important options**

| option | meaning |
|---|---|
| `--width` / `--height` / `--scale` | scale (mm or factor) |
| `--offset X,Y` | position on the mat in mm (default `5,5`), width first |
| `--absolute` | use the SVG coordinates as they are. In Inkscape, make a 152 × 305 mm page as a mat template |
| `--rotate`, `--flip-x`, `--flip-y` | rotate a quarter turn clockwise, and mirror |
| `--pressure` | 0 = maximum, 1023 = minimum. Default 400 |
| `--speed` | lower = faster. 100 is safe; below 60 the motors start skipping steps |
| `--passes N` | cut N times, for thick material |
| `--overcut mm` | cut a little past the start of closed shapes, so they really come loose |
| `--simplify mm` | drop points that deviate less than this many mm, for a smooth cutting line (default 0.05) |
| `--unload` | roll the mat out afterwards |

Ctrl-C while cutting lifts the blade and sends the head back to the origin. The **STOP** key on the machine works too: it lifts the blade at once, and from Freecut 0.2 on the tool hears it and stops sending the rest.

## Tips

- **Text** in Inkscape: convert it first with *Path → Object to Path*.
- **Images (AI, PNG)**: convert them with *Path → Trace Bitmap*. Choose a black-and-white silhouette.
- The tool cuts inner shapes (holes) first and outer outlines last, so the work doesn't shift.
- Calibrating: cut a 50 mm square and measure it. If it's off, adjust `STEPS_PER_INCH` at the top of `cricut.py`. If it's mirrored, use `--flip-x` or `--flip-y`.
- Start with light pressure (e.g. `--pressure 700`) on printer paper and increase gradually. Settings measured on this machine are in step 9 of [FLASHING-WITH-ARDUINO.md](FLASHING-WITH-ARDUINO.md).

## How it works

SVG → (svgelements: transforms, units, all shapes) → polylines in mm → scale/place → order → steps (400/inch) → `move`/`draw` lines. The tool keeps a few lines in transit (at most 96 bytes, under Freecut's 128-byte input buffer). Freecut lifts the blade as soon as its 8-command queue is empty, so this keeps the blade down along a line. Coordinates outside the cutting area (2400 × 4800 steps) are caught beforehand, because the firmware ignores them without an error.

## Credits and license

**Freecut is not my work.** The Freecut firmware was written by the Freecut authors (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) and is licensed under the **GNU General Public License version 2**.

- Original: <https://github.com/Arlet/Freecut> (the fork <https://github.com/kfix/Freecut> is identical)
- Copy with full history in this project: [`../freecut-v1/`](../freecut-v1/); my version: [`../freecut-v2/`](../freecut-v2/)
- License text: [`FREECUT-COPYRIGHT.txt`](FREECUT-COPYRIGHT.txt) (unchanged copy of their `COPYRIGHT`)

What in this folder is derived from Freecut is GPL v2 as well:

| file | what |
|---|---|
| `freecut-v1.hex` | the original Freecut, built from [`../freecut-v1/`](../freecut-v1/) (with a small change so it builds with a modern avr-gcc, see [`../freecut-v1/BUILDING.md`](../freecut-v1/BUILDING.md)) |
| `freecut-v2.hex` | my version of Freecut, built from [`../freecut-v2/`](../freecut-v2/) (changes listed in [`../freecut-v2/BUILDING.md`](../freecut-v2/BUILDING.md)) |

Everything around it is my own work: `cricut.py`, the guides, the images and the designs. `cricut.py` only talks to the firmware over USB and contains no Freecut code.

*Cricut is a trademark of Provo Craft. This project has nothing to do with Provo Craft.*
