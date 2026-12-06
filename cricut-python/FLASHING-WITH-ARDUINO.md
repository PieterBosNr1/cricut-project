# Flashing Freecut with an Arduino as the programmer

*Nederlandse versie: [FLASHING-WITH-ARDUINO-nl.md](FLASHING-WITH-ARDUINO-nl.md)*

Step-by-step plan for **this** Cricut Personal: motherboard "CRICUT Version P1, 28.09.06, Cognitive Devices", chip U1 labelled "Provo Craft 4106", crystal Y2 at 16.000 MHz.

> ⚠️ Flashing erases the original firmware (v1.34) **permanently**. A backup will probably fail, because the chip is most likely read-protected.

## Status

| step | status |
|---|---|
| Machine opened, J5 found | ✅ |
| `freecut-v1.hex` and `freecut-v2.hex` built (ATmega128, 16 MHz, about 9 KB flash) | ✅ |
| Arduino as programmer | ✅ |
| Wiring | ✅ |
| Signature test (`0x1e9702`) | ✅ |
| Try a backup | ✅ protected, not usable |
| Flash | ✅ |
| `version` over USB | ✅ |

---

## 1. Where J5 is

![Where J5 is on the motherboard](images/guide-1-where-is-j5.jpg)

- **Location:** the black 10-pin header marked **J5**, below the large chip U1 and to the right of crystal Y2 (16.000). Along the edge of the board it says "to Cartridge & STK-500".
- **Cable:** the grey ribbon cable to the cartridge slot was plugged in here. Leave it unplugged while flashing.
- **Pin 1:** top row, far right, next to R80. That is also where the red wire of the ribbon cable was.

```
         J5  (top view, as in the photo)
    9    7    5    3    1      ← row away from the board edge (pin 1 next to R80)
   10    8    6    4    2      ← row along the board edge
   ==== edge of the board ====
```

![J5 pins in the photo](images/guide-2-j5-pins.jpg)

Only 5 pins are used:

| J5 | signal | function |
|---|---|---|
| 1 | PDO | data out of the chip (to the programmer's MISO) |
| 3 | SCK | clock |
| 4 | PDI | data into the chip (from the programmer's MOSI) |
| 5 | RESET | reset |
| 6 | GND | ground |

> 🚫 **Do not plug a standard 10-pin AVR ISP cable straight into J5**, even though it says "STK-500". The pinout is different. Use separate female-to-female jumper wires.

## 2. Set up the Arduino as a programmer

Do this with nothing connected to the Cricut yet. This plan assumes an Uno or Nano. A Mega or Leonardo uses different pins.

1. Open the Arduino IDE and choose **File → Examples → 11.ArduinoISP → ArduinoISP**.
2. Select your board and port, and upload. The status bar should say **"Done uploading."**
3. **Only after the upload**, fit a **10 µF capacitor between RESET and GND** on the Arduino, with the minus leg (the stripe) to GND. This stops the Arduino from resetting itself when avrdude connects. Remove it when you want to upload other sketches again.

![Capacitor between RESET and GND on an Uno and a Nano](images/guide-4-capacitor.png)

- **Uno:** in the short header along the bottom edge (IOREF · RESET · 3.3V · 5V · GND · GND · Vin). The long leg (+) goes into **RESET**, the short leg on the striped side (−) into **GND**.
- **Nano:** **RST** and **GND** sit next to each other, on both sides of the board.
- Do not fit it the wrong way round: the stripe (−) always goes to GND.

## 3. Wiring

Unplug both devices before wiring.

![Wiring from the Arduino to J5](images/guide-3-wiring-arduino.png)

| Arduino | J5 | signal |
|---|---|---|
| GND | 6 (bottom middle) | GND |
| D13 | 3 (top, 2nd from right) | SCK |
| D12 | 1 (top right, near R80) | PDO |
| D11 | 4 (bottom, 2nd from right) | PDI |
| D10 | 5 (top middle) | RESET |

**Do not connect the Arduino's 5V.** The Cricut is powered by its own supply.

## 4. Set up avrdude

You use the avrdude that came with the Arduino IDE. Put these lines at the top of your terminal session:

```bash
A=~/Library/Arduino15/packages/arduino/tools/avrdude/6.3.0-arduino17
ls /dev/cu.usb*                              # find the Arduino's port
PORT=/dev/cu.usbmodem831101                  # the number can change after replugging: check with ls
avr() { "$A/bin/avrdude" -C "$A/etc/avrdude.conf" -c stk500v1 -P "$PORT" -b 19200 -p m128 "$@"; }
cd ~/Documents/Projects/cricut-project/cricut-python
```

Does the folder in `A` not exist? Run `ls ~/Library/Arduino15/packages/arduino/tools/avrdude/` to see which version number is there and fill that in.

`avr` is a small function, not a variable: in zsh (the Mac's default shell) a `avr` variable with spaces in it doesn't work.

## 5. Signature test (read-only, changes nothing)

1. Plug the Arduino into your Mac.
2. Switch the Cricut on with its own power supply.
3. Run:

```bash
avr
```

✅ Good: `Device signature = 0x1e9702 (probably m128)`

| message | cause |
|---|---|
| `0x000000` or `0xffffff` | Wiring. Usually pins 1 and 4 are swapped, GND is missing, or the Cricut is off. |
| `not in sync` / `programmer is not responding` | The capacitor is missing, the port is wrong, or ArduinoISP isn't on the Arduino. |
| a different signature | Stop and ask first. It is not an ATmega128 then. |

**Do not continue until you see `0x1e9702`.**

## 6. Try a backup

```bash
cd ~/Documents/Projects/cricut-project/cricut-python
avr -U flash:r:original-v1.34.hex:i
avr -U eeprom:r:original-eeprom.hex:i
```

If the file is mostly `FF` or garbage, the chip is protected. That is normal and you can carry on.

## 7. Flash

Two versions are included:

| file | what |
|---|---|
| `freecut-v2.hex` | **my version** (0.2): STOP is reported to the app, and the job's name shows on the display. Recommended. |
| `freecut-v1.hex` | the original Freecut (0.1), only changed so it builds with a modern compiler |

```bash
avr -U flash:w:freecut-v2.hex:i
```

- Do **not** touch the fuses. There is deliberately no `-U lfuse`/`hfuse` in the command.
- At 19200 baud this takes a minute or two. Don't disconnect anything while it runs.
- avrdude checks the result itself after writing. You want to see `verified`.

## 8. Check

1. Switch the Cricut off and disconnect the Arduino. The cartridge cable can stay unplugged, because Freecut doesn't use it. Or, to flash later versions without opening the machine, bring its free end out through the cartridge slot: see [Flashing later without opening the machine](#flashing-later-without-opening-the-machine).
2. Switch the Cricut on. It should beep, and the display shows `Freecut v0.2` (`Freecut v0.1` with v1).
3. Connect the Cricut over USB and run (the first time, create a venv with pyserial):

```bash
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
source .venv/bin/activate
python3 cricut.py ports
python3 cricut.py send --port /dev/cu.usbserial-XXXX version
```

✅ Good: `Freecut version 0.2` (or `0.1` with v1)

## 9. First cut

```bash
source .venv/bin/activate
python3 cricut.py preview design.svg --width 50
python3 cricut.py cut design.svg --width 50 --pressure 150 --port /dev/cu.usbserial-XXXX
```

- **Loading the mat:** use the keypad. Bottom right is unload, the key to its left is load.
- **Settings:** the dials no longer work under Freecut. Set pressure and speed with `--pressure` and `--speed`.
- **Port:** the `/dev/cu.usbserial-…` number sometimes changes after replugging. Check with `python3 cricut.py ports`.
- **Position:** `--offset X,Y` is in mm from the top left, width first (max. 152 mm), then the length of the mat.

### Pressure and blade depth

The pressure scale runs **backwards**: a **lower number means more pressure**.

```
   0 ─────────── 250 ─────────── 500 ─────────── 1023
 heaviest                                       lightest
```

The **blade depth** is the dial on top of the blade holder: a **higher number means more blade sticking out**. It's mechanical, so it also works under Freecut.

**Measured on this machine (4 December 2026):**

| material | blade | pressure | result |
|---|---|---|---|
| printer paper | 1 | 400 → 250 | nothing |
| printer paper | 3 | 700 → 250 | scored only, deeper as the number dropped |
| cardstock 0.3 mm | 6 | 200 | not through |
| cardstock 0.3 mm | 6 | **150** | **clean cut** ✅ |

Test a new material with **nested squares**: each square 10 mm smaller and 50 lower in pressure (e.g. 40 mm at 250, 30 mm at 200, 20 mm at 150, 10 mm at 100). The first square that comes out cleanly gives you the setting. If it's just short, try `--passes 2`.

## Flashing later without opening the machine

Freecut doesn't use the cartridge slot, so its ribbon cable can serve as a programming lead instead. Do this once, with the machine open:

1. Plug the ribbon cable into **J5**, red wire on pin 1 (next to R80, see section 1).
2. Unplug the other end from the connector on the cartridge-slot board.
3. Route that free end out through the slot opening and fix it in the 3D-printed insert, with the connector's holes facing out. The print files are in [`designs/connector-mount.3mf`](designs/connector-mount.3mf) (SolidCraft source: `designs/connector-mount.sc`).
4. Close the machine.

From then on the connector in the slot **is J5**, pin for pin.

![The ribbon cable's connector in the 3D-printed insert, in the old cartridge slot](images/photo-connector-mount.jpg)

### Which hole is which

The cable carries the pins in order: the red wire is pin 1, the next wire pin 2, and so on. In the connector, pins 1 and 2 are the pair of holes at the red-wire end, 3 and 4 the next pair, and so on. Pin 1 is often marked with a small triangle; if so, its column holds the odd pins.

In the slot the connector stands upright, as in the photo: two columns of five holes, key on the right. Seen from the front, with the red wire at the top:

```
      red wire end
     ┌───────────┐
     │  1     2  │   ← pair 1: PDO and (free)
     │  3     4  │   ← pair 2: SCK and PDI
     │  5     6  ├┐  ← pair 3: RESET and GND
     │  7     8  ├┘    key
     │  9    10  │
     └───────────┘
   one column      other column
   odd pins        even pins
```

Is the red wire at the bottom? Then count the pairs from the bottom up.

Which column holds the odd pins depends on how the connector was crimped, so check it once. With the machine off, measure with the ohm meter from both holes of the **third** pair (the middle one) to the machine's ground (the metal shell of the USB connector). The one that reads 0 Ω is pin 6 (GND): that column holds the even pins, the other one the odd pins.

### Flash

Connect the Arduino as in section 3, with male jumper pins into the connector's holes:

| Arduino | slot connector | signal |
|---|---|---|
| GND | 6 | GND |
| D13 | 3 | SCK |
| D12 | 1 | PDO |
| D11 | 4 | PDI |
| D10 | 5 | RESET |

Leave pins 2 and 7–10 free, and don't connect the Arduino's 5V. Then follow sections 4, 5 and 7: signature test first (`0x1e9702`), then for example

```bash
avr -U flash:w:freecut-v2.hex:i
```

Pull the jumper wires out afterwards.

## Back to the original firmware?

Not for this machine. On 4 December 2026 step 6 only returned garbage (a counting pattern `00 00 01 01 02 02 …`). The lock byte is `0x0C`, so the chip is read-protected. Measured fuses: lfuse `0x3F`, hfuse `0xD8`, efuse `0xFF`. Leave them alone.

If you do get a usable backup on another machine, restore it like this:

```bash
avr -U flash:w:original-v1.34.hex:i
```

## Photos

| file | what |
|---|---|
| `images/photo-motherboard-overview.jpg` | the whole motherboard with the ribbon cable to the cartridge slot |
| `images/photo-motherboard-left.jpg` | the left half of the motherboard: U1, J5 and J10 |
| `images/photo-chip-u1.jpg` | chip U1 (sticker "Provo Craft 4106", crystal Y2 16.000) |
| `images/photo-j5-closeup.jpg` | close-up of J5 with the ribbon cable unplugged |
| `images/photo-connector-mount.jpg` | the ribbon cable's connector in the 3D-printed insert, in the cartridge slot |
| `images/guide-*.jpg/png` | annotated explanations (generated from the photos) |
| `images/guide-4-capacitor.png` (+ `.svg`) | where the 10 µF capacitor goes on an Uno or Nano |
