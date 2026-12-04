# Cricut Personal (CRV001) project

Een Cricut Personal die met de open firmware **Freecut** vanaf een Mac SVG-bestanden snijdt.

| map | wat | status |
|---|---|---|
| `cricut-python/` | Freecut geflasht via een Arduino Uno, snijtool `cricut.py`, ontwerpen | ✅ werkt, getest op karton 0,3 mm |
| `freecut/` | broncode van de firmware Freecut (kopie met geschiedenis, niet mijn werk, GPL v2) | ✅ bouwt, identiek aan de geflashte versie |

- Flashen en eerste snede: `cricut-python/FLASHEN-MET-ARDUINO.md` (English: `FLASHING-WITH-ARDUINO.md`)
- Snijtool: `cricut-python/README.md`
- Firmware bouwen: `freecut/BOUWEN.md` (English: `freecut/BUILDING.md`)
- Testvormen: `cricut-python/test-vierkant.svg` (vierkant) en `test-F.svg` (asymmetrisch, om spiegelen en draaien te controleren)

De eerdere route A (originele firmware v1.34 via het libcutter-protocol) is niet meer nodig: de originele firmware is vervangen door Freecut. Die code staat nog in de git-geschiedenis (commit `0440443`).

## Credits

De firmware **Freecut** is niet mijn werk: die is geschreven door de Freecut-auteurs (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;, <https://github.com/Arlet/Freecut>, kopie in [`freecut/`](freecut/)) en valt onder de GNU GPL versie 2. Ik heb alleen de spullen eromheen gemaakt: de snijtool, de handleidingen, de afbeeldingen en de ontwerpen. Zie [cricut-python/README.md](cricut-python/README.md#credits-en-licentie).

*Freecut is not my work; it is by the Freecut authors and licensed under the GNU GPL v2. I only built the tooling and documentation around it.*
