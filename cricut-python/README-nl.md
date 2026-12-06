# Cricut snijden met Python (Freecut)

*English version: [README.md](README.md)*

Command-line tool om SVG-bestanden te snijden op een **Cricut Personal (CRV001)** met de open firmware **Freecut** van de Freecut-auteurs (GPL v2, zie [Credits en licentie](#credits-en-licentie)).

> ⚠️ Freecut flashen wist de originele firmware **permanent**. Cartridges werken daarna niet meer. Er is geen weg terug.

## 1. Freecut flashen (eenmalig)

Je hebt nodig:
- een AVR-programmer (USBasp, AVRISP mkII, of een Arduino met de sketch *ArduinoISP*)
- `avr-gcc`, `avr-libc` en `avrdude`

**Firmware bouwen:** er zijn twee versies. [`../freecut-v1/`](../freecut-v1/) is het originele Freecut en levert `freecut-v1.hex` op; [`../freecut-v2/`](../freecut-v2/) is mijn versie met nieuwe functies en levert `freecut-v2.hex` op. In elke map staat een `BUILDING-nl.md`.

**Alleen flashen?** Dan hoef je niets te installeren: `freecut-v2.hex` (aanbevolen) en `freecut-v1.hex` staan al klaar en de Arduino IDE heeft zijn eigen avrdude. Zie [FLASHING-WITH-ARDUINO-nl.md](FLASHING-WITH-ARDUINO-nl.md) (English: [FLASHING-WITH-ARDUINO.md](FLASHING-WITH-ARDUINO.md)).

**Aansluiten.** Open de machine en zoek connector **J5** (de cartridgeconnector) op het moederbord.

| J5 | AVR-programmer |
|----|-----|
| 1  | PDO (→ MISO) |
| 3  | SCK |
| 4  | PDI (→ MOSI) |
| 5  | RESET |
| 6  | GND |

Let op: de ATmega128 programmeert via de PDI/PDO-pinnen, niet via MOSI/MISO. Daarom gaat PDO naar MISO en PDI naar MOSI van je programmer. De Cricut moet tijdens het flashen aan staan, met zijn eigen voeding.

**Flashen** (voorbeeld met USBasp):

```bash
avrdude -c usbasp -p m128 -U flash:w:freecut-v2.hex:i
```

Daarna piept de machine en staat er `Freecut v0.2` op het scherm.

## 2. Tool installeren

```bash
python3 -m venv .venv               # eenmalig
source .venv/bin/activate           # elke nieuwe terminal
pip install -r requirements.txt     # svgelements + pyserial (+ shapely voor de ontwerpscripts)
python3 cricut.py ports             # zoek de poort van de Cricut
```

- Linux: meestal `/dev/ttyUSB0`. Zet jezelf in de groep `dialout`: `sudo usermod -aG dialout $USER`
- macOS: `/dev/cu.usbserial-…`
- Windows: `COM3` of vergelijkbaar

## 3. Gebruik

```bash
python3 cricut.py info    ontwerp.svg --width 80          # formaat, aantal paden, geschatte tijd
python3 cricut.py preview ontwerp.svg --width 80          # schrijft preview.svg van de mat
python3 cricut.py cut     ontwerp.svg --width 80 --port /dev/ttyUSB0
python3 cricut.py cut     ontwerp.svg --dry-run job.txt   # alleen commando's wegschrijven
python3 cricut.py run     job.txt --port /dev/ttyUSB0     # commandobestand uitvoeren
python3 cricut.py shell   --port /dev/ttyUSB0             # handmatig: move 400 400, draw 800 400, ...
python3 cricut.py send    --port /dev/ttyUSB0 "move 0 0"
```

Laad de mat met de keypad (de toets rechtsonder is unload, die links ervan is load).

Posities gelden op de mat zoals die vóór de machine ligt: `--offset` meet vanaf de linker- en bovenrand van de mat, en het ontwerp wordt gesneden zoals het er in de SVG uitziet. De meskop begint rechtsboven op de mat.

**Belangrijke opties**

| optie | betekenis |
|---|---|
| `--width` / `--height` / `--scale` | schalen (mm of factor) |
| `--offset X,Y` | positie op de mat in mm (standaard `5,5`) |
| `--absolute` | SVG-coördinaten 1-op-1 gebruiken. Maak in Inkscape een pagina van 152 × 305 mm als mat-sjabloon |
| `--rotate`, `--flip-x`, `--flip-y` | een kwartslag met de klok mee draaien, en spiegelen |
| `--pressure` | 0 = maximaal, 1023 = minimaal. Standaard 400 |
| `--speed` | lager = sneller. 100 is veilig, onder 60 gaan de motoren stappen missen |
| `--passes N` | N keer snijden, voor dik materiaal |
| `--overcut mm` | een stukje doorsnijden bij gesloten vormen, zodat ze echt loskomen |
| `--simplify mm` | punten weglaten die minder dan zoveel mm afwijken, voor een rustige snijlijn (standaard 0.05) |
| `--unload` | mat uitrollen na afloop |

Ctrl-C tijdens het snijden tilt het mes op en stuurt de kop terug naar de oorsprong. De **STOP**-knop op de machine werkt ook: die tilt het mes meteen op, en vanaf Freecut 0.2 hoort de tool dat en stuurt hij de rest niet meer.

## Tips

- **Tekst** in Inkscape eerst omzetten met *Pad → Object naar pad*.
- **Plaatjes (AI, PNG)** omzetten met *Pad → Bitmap overtrekken*. Kies een zwart-wit silhouet.
- De tool snijdt binnenvormen (gaten) eerst en buitencontouren als laatste, zodat het werkstuk niet verschuift.
- Kalibreren: snij een vierkant van 50 mm en meet het na. Wijkt het af, pas dan `STEPS_PER_INCH` aan bovenin `cricut.py`. Staat het gespiegeld, gebruik dan `--flip-x` of `--flip-y`.
- Begin met lage druk (bijv. `--pressure 700`) op printpapier en verhoog geleidelijk.

## Hoe het werkt

SVG → (svgelements: transforms, units, alle vormen) → polylines in mm → schalen/plaatsen → ordenen → stappen (400/inch) → `move`/`draw`-regels. De tool houdt steeds een paar regels onderweg (maximaal 96 bytes, onder Freecuts invoerbuffer van 128 bytes). Freecut tilt het mes namelijk op zodra zijn wachtrij van 8 commando's leeg is; zo blijft het mes langs een lijn omlaag. Coördinaten buiten het snijvlak (2400 × 4800 stappen) worden vooraf afgevangen, want de firmware negeert ze zonder foutmelding.

## Credits en licentie

**Freecut is niet mijn werk.** De firmware Freecut is geschreven door de Freecut-auteurs (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) en valt onder de **GNU General Public License versie 2**.

- Origineel: <https://github.com/Arlet/Freecut> (de fork <https://github.com/kfix/Freecut> is identiek)
- Kopie met volledige geschiedenis in dit project: [`../freecut-v1/`](../freecut-v1/); mijn versie: [`../freecut-v2/`](../freecut-v2/)
- Licentietekst: [`FREECUT-COPYRIGHT.txt`](FREECUT-COPYRIGHT.txt) (ongewijzigde kopie van hun `COPYRIGHT`)

Wat in deze map van Freecut afgeleid is, valt ook onder GPL v2:

| bestand | wat |
|---|---|
| `freecut-v1.hex` | het originele Freecut, gebouwd uit [`../freecut-v1/`](../freecut-v1/) (met een kleine aanpassing zodat het met een moderne avr-gcc bouwt, zie [`../freecut-v1/BUILDING-nl.md`](../freecut-v1/BUILDING-nl.md)) |
| `freecut-v2.hex` | mijn versie van Freecut, gebouwd uit [`../freecut-v2/`](../freecut-v2/) (wijzigingen in [`../freecut-v2/BUILDING-nl.md`](../freecut-v2/BUILDING-nl.md)) |

Alles daaromheen heb ik zelf gemaakt: `cricut.py`, de handleidingen, de afbeeldingen en de ontwerpen. `cricut.py` praat alleen via USB met de firmware en bevat geen Freecut-code.

*Cricut is een handelsmerk van Provo Craft. Dit project heeft niets met Provo Craft te maken.*

