# Building Freecut v1 (the original)

*Nederlandse versie: [BUILDING-nl.md](BUILDING-nl.md)*

This folder holds the source of **Freecut** as published by its authors (version 0.1), the open firmware for the Cricut Personal. It stays as close to the original as possible: the only change is the one needed to build it with a modern compiler. My own version, with new features, is in [`../freecut-v2/`](../freecut-v2/). This file adds to Freecut's own [`README`](README), which explains what Freecut is, its commands and the J5 pinout. Here you'll find how to build, check and change it on this Mac.

## Where this comes from

- **Not my work.** Freecut was written by the Freecut authors (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) and is licensed under the **GNU GPL version 2**, see [`COPYRIGHT`](COPYRIGHT).
- **Source:** <https://github.com/Arlet/Freecut>, commit `c636141`. The fork <https://github.com/kfix/Freecut> is at exactly the same commit.
- **Why it's here:** so the source stays available if the original ever goes offline. It was added with `git subtree`, including the original's full history: `git log -- freecut freecut-v1` shows their commits and authors too (the folder was called `freecut/` until 5 December 2026).

### Changes from the original

| date | files | what |
|---|---|---|
| 2026-12-04 | `timer.c`, `usb.c` | old interrupt names (`SIG_…`) replaced by the current ones (`…_vect`); otherwise it doesn't build with a modern avr-gcc. Each file has a notice at the top. |
| 2026-12-04 | `.gitignore`, `BUILDING-nl.md`, `BUILDING.md` | new: ignore build output, and this guide |

Everything else is unchanged. See the exact difference with `git log -p -- freecut freecut-v1`.

## What you need

`avr-gcc` with `avr-libc`, and `make`.

| system | how |
|---|---|
| **macOS with the Arduino IDE** (tested) | already included: `~/Library/Arduino15/packages/arduino/tools/avr-gcc/7.3.0-atmel3.6.1-arduino7/bin`. `make` comes with the Xcode command line tools (`xcode-select --install`). |
| macOS with Homebrew | `brew tap osx-cross/avr && brew install avr-gcc` |
| Linux (Debian/Ubuntu) | `sudo apt install gcc-avr avr-libc make` |

## Build

```bash
cd ~/Documents/Projects/cricut-project/freecut-v1
export PATH=~/Library/Arduino15/packages/arduino/tools/avr-gcc/7.3.0-atmel3.6.1-arduino7/bin:$PATH
make
```

This produces `freecut.hex` (ATmega128, 16 MHz). Clean up with `make clean`.

- The `Duplicate entry in file …: ISR` messages come from `ctags`, which the Makefile runs as a convenience. You can ignore them.
- The Makefile builds with `-Werror`: any warning stops the build. A different compiler version may produce new warnings. Preferably fix them; as a last resort, remove `-Werror` from `CFLAGS` in the `Makefile`.

## Check

The result is byte-for-byte identical to the included `freecut-v1.hex`, the firmware first flashed on the machine:

```bash
cmp freecut.hex ../cricut-python/freecut-v1.hex && echo identical
avr-size freecut.elf        # about 8.8 KB of the 128 KB flash
```

Verified on 4 December 2026 with avr-gcc 7.3.0 (Arduino IDE). A different compiler version may produce a slightly different but equally valid hex.

## Flash

Follow [`../cricut-python/FLASHING-WITH-ARDUINO.md`](../cricut-python/FLASHING-WITH-ARDUINO.md). In step 7 use `freecut-v1.hex` to put the original back.

Want to change something? Do it in [`../freecut-v2/`](../freecut-v2/), not here.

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
- **STOP** on the keypad aborts a cut immediately and empties the queue.

## Updating from the original

If a new version of Freecut ever comes out:

```bash
cd ~/Documents/Projects/cricut-project
git subtree pull --prefix=freecut-v1 https://github.com/Arlet/Freecut master
```

If that touches the same lines as our change in `timer.c` or `usb.c`, you'll get a normal merge conflict to resolve. Then bring the update over to `freecut-v2/` by hand if it's useful there.
