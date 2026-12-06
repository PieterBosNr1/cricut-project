# Cricut Personal (CRV001) project

*Nederlandse versie: [README-nl.md](README-nl.md)*

A Cricut Personal that cuts SVG files from a Mac, running the open firmware **Freecut**.

| folder | what | status |
|---|---|---|
| `cricut-python/` | Freecut flashed with an Arduino Uno, the cutting tool `cricut.py`, designs | ✅ works, tested on 0.3 mm cardstock |
| `freecutstudio/` | **Freecut Studio**: Mac app (Rust) to design and cut: layers for cutting and scoring, SVG import, 100 shapes, materials library, projects | 🧪 new, not yet tested on the machine |
| `freecut-v1/` | source of the original Freecut firmware 0.1 (copy with history, not my work, GPL v2), kept as close to the original as possible | ✅ builds, identical to `freecut-v1.hex` |
| `freecut-v2/` | my version of Freecut, where new features go: STOP reported over USB, text on the display (0.2) | ✅ builds, identical to `freecut-v2.hex` |

- Flashing and first cut: `cricut-python/FLASHING-WITH-ARDUINO.md`
- Cutting tool: `cricut-python/README.md`
- Freecut Studio (app): `freecutstudio/README.md`
- Building the firmware: `freecut-v1/BUILDING.md` (original), `freecut-v2/BUILDING.md` (my version)
- Test shapes: `cricut-python/test-square.svg` (square) and `test-F.svg` (asymmetric, to check mirroring and rotation)

The earlier route A (original firmware v1.34 via the libcutter protocol) is no longer needed: the original firmware has been replaced by Freecut. That code is still in the git history (commit `0440443`).

## Credits

The **Freecut** firmware is not my work: it was written by the Freecut authors (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;, <https://github.com/Arlet/Freecut>, copy in [`freecut-v1/`](freecut-v1/)) and is licensed under the GNU GPL version 2. My changes to it are in [`freecut-v2/`](freecut-v2/), under the same license. Besides that I made the things around it: the cutting tool, the guides, the images and the designs. See [cricut-python/README.md](cricut-python/README.md#credits-and-license).
