# Cricut Personal (CRV001) project

Een Cricut Personal die met de open firmware **Freecut** vanaf een Mac SVG-bestanden snijdt.

| map | wat | status |
|---|---|---|
| `route-b-freecut/` | Freecut geflasht via een Arduino Uno, snijtool `cricut.py` | ✅ werkt, getest op karton 0,3 mm |

- Flashen en eerste snede: `route-b-freecut/FLASHEN-MET-ARDUINO.md` (English: `FLASHING-WITH-ARDUINO.md`)
- Snijtool en firmware bouwen: `route-b-freecut/README.md`
- Testvormen: `route-b-freecut/test-vierkant.svg` (vierkant) en `test-F.svg` (asymmetrisch, om spiegelen en draaien te controleren)

De eerdere route A (originele firmware v1.34 via het libcutter-protocol) is niet meer nodig: de originele firmware is vervangen door Freecut. Die code staat nog in de git-geschiedenis (commit `0440443`).

## Credits

De firmware **Freecut** is niet mijn werk: die is geschreven door de Freecut-auteurs (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;, <https://github.com/Arlet/Freecut>, fork <https://github.com/kfix/Freecut>) en valt onder de GNU GPL versie 2. Ik heb alleen de spullen eromheen gemaakt: de snijtool, de handleidingen, de afbeeldingen en de ontwerpen. Zie [route-b-freecut/README.md](route-b-freecut/README.md#credits-en-licentie).

*Freecut is not my work; it is by the Freecut authors and licensed under the GNU GPL v2. I only built the tooling and documentation around it.*
