# Cricut Personal (CRV001) project

Een Cricut Personal die met de open firmware **Freecut** vanaf een Mac SVG-bestanden snijdt.

| map | wat | status |
|---|---|---|
| `route-b-freecut/` | Freecut geflasht via een Arduino Uno, snijtool `cricut.py` | ✅ werkt, getest op karton 0,3 mm |

- Flashen en eerste snede: `route-b-freecut/FLASHEN-MET-ARDUINO.md` (English: `FLASHING-WITH-ARDUINO.md`)
- Snijtool en firmware bouwen: `route-b-freecut/README.md`
- Testvormen: `route-b-freecut/test-vierkant.svg` (vierkant) en `test-F.svg` (asymmetrisch, om spiegelen en draaien te controleren)

De eerdere route A (originele firmware v1.34 via het libcutter-protocol) is niet meer nodig: de originele firmware is vervangen door Freecut. Die code staat nog in de git-geschiedenis (commit `0440443`).
