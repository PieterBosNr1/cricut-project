# Cricut Personal (CRV001) project

*English version: [README.md](README.md)*

Een Cricut Personal die met de open firmware **Freecut** vanaf een Mac SVG-bestanden snijdt.

| map | wat | status |
|---|---|---|
| `cricut-python/` | Freecut geflasht via een Arduino Uno, snijtool `cricut.py`, ontwerpen | ✅ werkt, getest op karton 0,3 mm |
| `freecutstudio/` | **Freecut Studio**: Mac-app (Rust) om te ontwerpen en te snijden: lagen voor snijden en rillen, SVG-import, 100 vormen, materialenbibliotheek, projecten | 🧪 nieuw, nog niet op de machine getest |
| `freecut-v1/` | broncode van de originele firmware Freecut 0.1 (kopie met geschiedenis, niet mijn werk, GPL v2), zo dicht mogelijk bij het origineel | ✅ bouwt, identiek aan `freecut-v1.hex` |
| `freecut-v2/` | mijn versie van Freecut, waar nieuwe functies bij komen: STOP gemeld via USB, tekst op het display (0.2) | ✅ bouwt, identiek aan `freecut-v2.hex` |

- Flashen en eerste snede: `cricut-python/FLASHING-WITH-ARDUINO-nl.md`
- Snijtool: `cricut-python/README-nl.md`
- Firmware bouwen: `freecut-v1/BUILDING-nl.md` (origineel), `freecut-v2/BUILDING-nl.md` (mijn versie)
- Testvormen: `cricut-python/test-square.svg` (vierkant) en `test-F.svg` (asymmetrisch, om spiegelen en draaien te controleren)

De eerdere route A (originele firmware v1.34 via het libcutter-protocol) is niet meer nodig: de originele firmware is vervangen door Freecut. Die code staat nog in de git-geschiedenis (commit `0440443`).

## Credits

De firmware **Freecut** is niet mijn werk: die is geschreven door de Freecut-auteurs (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;, <https://github.com/Arlet/Freecut>, kopie in [`freecut-v1/`](freecut-v1/)) en valt onder de GNU GPL versie 2. Mijn wijzigingen daarin staan in [`freecut-v2/`](freecut-v2/), onder dezelfde licentie. Verder heb ik de spullen eromheen gemaakt: de snijtool, de handleidingen, de afbeeldingen en de ontwerpen. Zie [cricut-python/README-nl.md](cricut-python/README-nl.md#credits-en-licentie).

