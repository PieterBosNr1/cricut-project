# Cricut snijden met Python (Freecut)

Command-line tool om SVG-bestanden te snijden op een **Cricut Personal (CRV001)** met de open firmware **Freecut** van de Freecut-auteurs (GPL v2, zie [Credits en licentie](#credits-en-licentie)).

> ⚠️ Freecut flashen wist de originele firmware **permanent**. Cartridges werken daarna niet meer. Er is geen weg terug.

## 1. Freecut flashen (eenmalig)

Je hebt nodig:
- een AVR-programmer (USBasp, AVRISP mkII, of een Arduino met de sketch *ArduinoISP*)
- `avr-gcc`, `avr-libc` en `avrdude`

**Firmware bouwen**

```bash
# Linux:  sudo apt install gcc-avr avr-libc avrdude
# macOS:  brew tap osx-cross/avr && brew install avr-gcc avrdude
git clone https://github.com/kfix/Freecut   # fork van github.com/Arlet/Freecut (GPL v2)
cd freecut
make            # levert freecut.hex op (ATmega128, 16 MHz)
```

**Al gebouwd:** `freecut.hex` in deze map is gebouwd met avr-gcc 7.3 en de patch `freecut-avr-gcc-fix.patch`. Die patch zet de oude interruptnamen (`SIG_…`) om naar de huidige (`…_vect`), anders bouwt Freecut niet met een moderne compiler. Zelf bouwen: kloon Freecut, `git apply ../freecut-avr-gcc-fix.patch`, dan `make`.

**Alleen flashen?** Dan hoef je niets te installeren: `freecut.hex` staat al klaar en de Arduino IDE heeft zijn eigen avrdude. Zie [FLASHEN-MET-ARDUINO.md](FLASHEN-MET-ARDUINO.md) (English: [FLASHING-WITH-ARDUINO.md](FLASHING-WITH-ARDUINO.md)).

**macOS zonder Homebrew-tap, zelf bouwen:** installeer de AVR-compiler en avrdude via PlatformIO (`pio pkg install -g --tool platformio/toolchain-atmelavr --tool platformio/tool-avrdude`) en zet ze in je PATH voor `make` en `avrdude`:

```bash
export PATH=~/.platformio/packages/toolchain-atmelavr/bin:~/.platformio/packages/tool-avrdude:$PATH
```

Lukt `make` niet vanwege `-Werror` op een nieuwe compiler? Haal `-Werror` dan weg uit de `Makefile`.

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
avrdude -c usbasp -p m128 -U flash:w:freecut.hex:i
```

Daarna piept de machine en staat er `Freecut v0.1` op het scherm.

## 2. Tool installeren

```bash
python3 -m venv .venv               # eenmalig
source .venv/bin/activate           # elke nieuwe terminal
pip install -r requirements.txt     # svgelements + pyserial
python3 cricut.py ports             # zoek de poort van de Cricut
```

- Linux: meestal `/dev/ttyUSB0`. Zet jezelf in de groep `dialout`: `sudo usermod -aG dialout $USER`
- macOS: `/dev/tty.usbserial-…`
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

**Belangrijke opties**

| optie | betekenis |
|---|---|
| `--width` / `--height` / `--scale` | schalen (mm of factor) |
| `--offset X,Y` | positie op de mat in mm (standaard `5,5`) |
| `--absolute` | SVG-coördinaten 1-op-1 gebruiken. Maak in Inkscape een pagina van 152 × 305 mm als mat-sjabloon |
| `--rotate`, `--flip-x`, `--flip-y` | draaien en spiegelen |
| `--pressure` | 0 = maximaal, 1023 = minimaal. Standaard 400 |
| `--speed` | lager = sneller. 100 is veilig, onder 60 gaan de motoren stappen missen |
| `--passes N` | N keer snijden, voor dik materiaal |
| `--overcut mm` | een stukje doorsnijden bij gesloten vormen, zodat ze echt loskomen |
| `--unload` | mat uitrollen na afloop |

Ctrl-C tijdens het snijden tilt het mes op en stuurt de kop terug naar de oorsprong. De **STOP**-knop op de machine werkt ook.

## Tips

- **Tekst** in Inkscape eerst omzetten met *Pad → Object naar pad*.
- **Plaatjes (AI, PNG)** omzetten met *Pad → Bitmap overtrekken*. Kies een zwart-wit silhouet.
- De tool snijdt binnenvormen (gaten) eerst en buitencontouren als laatste, zodat het werkstuk niet verschuift.
- Kalibreren: snij een vierkant van 50 mm en meet het na. Wijkt het af, pas dan `STEPS_PER_INCH` aan bovenin `cricut.py`. Staat het gespiegeld, gebruik dan `--flip-x` of `--flip-y`.
- Begin met lage druk (bijv. `--pressure 700`) op printpapier en verhoog geleidelijk.

## Hoe het werkt

SVG → (svgelements: transforms, units, alle vormen) → polylines in mm → schalen/plaatsen → ordenen → stappen (400/inch) → `move`/`draw`-regels. Na elke regel wacht de tool op de `>`-prompt van Freecut, zodat de wachtrij van 8 commando's niet overloopt. Coördinaten buiten het snijvlak (2400 × 4800 stappen) worden vooraf afgevangen, want de firmware negeert ze zonder foutmelding.

## Credits en licentie

**Freecut is niet mijn werk.** De firmware Freecut is geschreven door de Freecut-auteurs (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) en valt onder de **GNU General Public License versie 2**.

- Origineel: <https://github.com/Arlet/Freecut>
- Gebruikte fork: <https://github.com/kfix/Freecut>
- Licentietekst: [`FREECUT-COPYRIGHT.txt`](FREECUT-COPYRIGHT.txt) (ongewijzigde kopie van hun `COPYRIGHT`)

Wat in deze map van Freecut afgeleid is, valt ook onder GPL v2:

| bestand | wat |
|---|---|
| `freecut.hex` | Freecut, gebouwd uit de bron hierboven met `freecut-avr-gcc-fix.patch` |
| `freecut-avr-gcc-fix.patch` | kleine wijziging aan Freecut zodat het met een moderne avr-gcc bouwt (datum en uitleg staan bovenin) |

De broncode van `freecut.hex` is de Freecut-bron hierboven plus deze patch.

Alles daaromheen heb ik zelf gemaakt: `cricut.py`, de handleidingen, de afbeeldingen en de ontwerpen. `cricut.py` praat alleen via USB met de firmware en bevat geen Freecut-code.

*Cricut is een handelsmerk van Provo Craft. Dit project heeft niets met Provo Craft te maken.*

### Credits and license (English)

**Freecut is not my work.** It was written by the Freecut authors (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) and is licensed under the **GNU GPL version 2**: original <https://github.com/Arlet/Freecut>, fork used <https://github.com/kfix/Freecut>, license text in [`FREECUT-COPYRIGHT.txt`](FREECUT-COPYRIGHT.txt). `freecut.hex` and `freecut-avr-gcc-fix.patch` are derived from Freecut and are GPL v2 as well; the source of `freecut.hex` is the Freecut source plus that patch. Everything else in this folder (`cricut.py`, the guides, images and designs) is my own work around it.
