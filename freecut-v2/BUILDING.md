# Building Freecut v2 (my version)

*Nederlandse versie: [BUILDING-nl.md](BUILDING-nl.md)*

This folder holds **my version of Freecut**, the open firmware for the Cricut Personal. It starts from the original in [`../freecut-v1/`](../freecut-v1/) and is where new features go; v1 stays as close to the original as possible. This file adds to Freecut's own [`README`](README), which explains what Freecut is, its commands and the J5 pinout. Here you'll find how to build, check and change it on this Mac.

## Where this comes from

- **Not my work.** Freecut was written by the Freecut authors (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) and is licensed under the **GNU GPL version 2**, see [`COPYRIGHT`](COPYRIGHT).
- **Source:** <https://github.com/Arlet/Freecut>, commit `c636141`. The fork <https://github.com/kfix/Freecut> is at exactly the same commit.
- **History:** this folder is a copy of `freecut-v1/` from 5 December 2026. The original's history is there: `git log -- freecut freecut-v1`.
- **License:** my changes are GPL v2 as well, like the rest of Freecut.

### Changes from the original

| date | files | what |
|---|---|---|
| 2026-12-04 | `timer.c`, `usb.c` | old interrupt names (`SIG_…`) replaced by the current ones (`…_vect`); otherwise it doesn't build with a modern avr-gcc. Each file has a notice at the top. |
| 2026-12-04 | `.gitignore`, `BUILDING-nl.md`, `BUILDING.md` | new: ignore build output, and this guide |
| 2026-12-05 | `stepper.c`, `stepper.h`, `main.c`, `cli.c`, `version.h` | **version 0.2.** The STOP button is reported over USB as `# stop`. After STOP, `move` and `draw` are ignored until the new command `clear` (or the load/unload keys), so lines still on their way don't start cutting again. STOP no longer sets the X position to 0, so the head keeps its place. New command `lcd <text>` shows up to 16 characters on the display (`lcd` alone clears it). Each file has a notice at the top. |

Everything else is unchanged. See the exact difference with `diff -r ../freecut-v1 .` (ignore the BUILDING files).

## What you need

`avr-gcc` with `avr-libc`, and `make`.

| system | how |
|---|---|
| **macOS with the Arduino IDE** (tested) | already included: `~/Library/Arduino15/packages/arduino/tools/avr-gcc/7.3.0-atmel3.6.1-arduino7/bin`. `make` comes with the Xcode command line tools (`xcode-select --install`). |
| macOS with Homebrew | `brew tap osx-cross/avr && brew install avr-gcc` |
| Linux (Debian/Ubuntu) | `sudo apt install gcc-avr avr-libc make` |

## Build

```bash
cd ~/Documents/Projects/cricut-project/freecut-v2
export PATH=~/Library/Arduino15/packages/arduino/tools/avr-gcc/7.3.0-atmel3.6.1-arduino7/bin:$PATH
make
```

This produces `freecut.hex` (ATmega128, 16 MHz). Clean up with `make clean`.

- The `Duplicate entry in file …: ISR` messages come from `ctags`, which the Makefile runs as a convenience. You can ignore them.
- The Makefile builds with `-Werror`: any warning stops the build. A different compiler version may produce new warnings. Preferably fix them; as a last resort, remove `-Werror` from `CFLAGS` in the `Makefile`.

## Check

As long as you haven't changed the code, the result is byte-for-byte identical to the included `freecut-v2.hex`:

```bash
cmp freecut.hex ../cricut-python/freecut-v2.hex && echo identical
avr-size freecut.elf        # about 9.0 KB of the 128 KB flash
```

Verified on 5 December 2026 with avr-gcc 7.3.0 (Arduino IDE). A different compiler version may produce a slightly different but equally valid hex.

## Flash

Follow [`../cricut-python/FLASHING-WITH-ARDUINO.md`](../cricut-python/FLASHING-WITH-ARDUINO.md). To flash your own build instead of the included one, use this in step 7:

```bash
avr -U flash:w:../freecut-v2/freecut.hex:i
```

Once your version works, copy it to `../cricut-python/freecut-v2.hex`, so that file always matches what's on the machine. For a real change, also raise the number in `version.h` (0.2, 0.3, …) and add a row to the table above, so the display and `version` show which version is installed. Freecut Studio and `cricut.py` use the new commands from 0.2 on.

## Map of the code

| file | what |
|---|---|
| `main.c` | startup, main loop, keypad keys (load, unload) |
| `cli.c` | the USB commands (`move`, `draw`, `curve`, `speed`, `press`, …) and the `N>` prompt |
| `stepper.c` | the command queue, motors, blade up/down, loading and unloading the mat |
| `timer.c` | timers: motor speed, PWM for blade pressure, beeps |
| `usb.c` | serial port (115200 baud) to the FTDI chip, with input and output buffers |
| `keypad.c`, `lcd.c`, `dial.c` | keypad, display and the dials (the dials do almost nothing) |
| `flash.c` | reading the flash chip in the cartridge slot |
| `version.h` | version number shown on the display and by `version` |

## Good to know

Things we worked out from the code while testing:

- **The blade lifts as soon as the queue is empty** (`do_next_command` in `stepper.c`). The queue holds 8 commands. If commands don't arrive fast enough, the blade goes up and down on every segment.
- **128-byte input buffer** (`usb.c`). Freecut's README says to wait for the `>` before sending the next line. `cricut.py` deliberately sends a few lines ahead (at most 96 bytes unacknowledged) so the queue doesn't run empty. If you change this, stay well under 128 bytes, or characters get lost.
- **Unload only goes 250 steps before the origin** (`MAT_EDGE` in `stepper.c`). After a restart, the origin is wherever the mat is at that moment, so unload then only rolls it out about 16 mm.
- **Speed:** `speed 100` is 250 kHz / 100 = 2.5 kHz stepping. Lower is faster; below about 60 the motors skip steps.
- **Pressure:** `press` runs from 0 (heaviest) to 1023 (lightest).
- **`curve`** draws a Bézier curve in the firmware itself. `cricut.py` doesn't use it (yet): it flattens curves into short line segments itself.
- **STOP** on the keypad aborts a cut immediately, lifts the blade and empties the queue. From 0.2 on it also prints `# stop`, and ignores `move`/`draw` until `clear`. Freecut Studio and `cricut.py` send `clear` at the start of every job.

## Updating from the original

If a new version of Freecut ever comes out, it is pulled into `freecut-v1/` (see [its BUILDING.md](../freecut-v1/BUILDING.md#updating-from-the-original)). Bring over what is useful here by hand.
