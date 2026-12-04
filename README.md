# Cricut Personal (CRV001) project

*Nederlandse versie: [README-nl.md](README-nl.md)*

A Cricut Personal that cuts SVG files from a Mac, running the open firmware **Freecut**.

| folder | what | status |
|---|---|---|
| `cricut-python/` | Freecut flashed with an Arduino Uno, the cutting tool `cricut.py`, designs | ✅ works, tested on 0.3 mm cardstock |
| `freecutstudio/` | **Freecut Studio**: Mac app (Rust) to design and cut: layers for cutting and scoring, SVG import, 100 shapes, materials library, projects | 🧪 new, not yet tested on the machine |
| `freecut/` | source of the Freecut firmware (copy with history, not my work, GPL v2) | ✅ builds, identical to the flashed version |

- Flashing and first cut: `cricut-python/FLASHING-WITH-ARDUINO.md`
- Cutting tool: `cricut-python/README.md`
- Freecut Studio (app): `freecutstudio/README.md`
- Building the firmware: `freecut/BUILDING.md`
- Test shapes: `cricut-python/test-square.svg` (square) and `test-F.svg` (asymmetric, to check mirroring and rotation)

The earlier route A (original firmware v1.34 via the libcutter protocol) is no longer needed: the original firmware has been replaced by Freecut. That code is still in the git history (commit `0440443`).

## Credits

The **Freecut** firmware is not my work: it was written by the Freecut authors (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;, <https://github.com/Arlet/Freecut>, copy in [`freecut/`](freecut/)) and is licensed under the GNU GPL version 2. I only made the things around it: the cutting tool, the guides, the images and the designs. See [cricut-python/README.md](cricut-python/README.md#credits-and-license).
