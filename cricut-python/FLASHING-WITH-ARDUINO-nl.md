# Freecut flashen met een Arduino als programmer

*English version: [FLASHING-WITH-ARDUINO.md](FLASHING-WITH-ARDUINO.md)*

Stappenplan voor **deze** Cricut Personal: moederbord "CRICUT Version P1, 28.09.06, Cognitive Devices", chip U1 met het label "Provo Craft 4106", kristal Y2 van 16.000 MHz.

> ⚠️ Flashen wist de originele firmware (v1.34) **permanent**. Een back-up lukt waarschijnlijk niet, omdat de chip vermoedelijk tegen uitlezen beveiligd is.

## Status

| stap | status |
|---|---|
| Machine open, J5 gevonden | ✅ |
| `freecut-v1.hex` en `freecut-v2.hex` gebouwd (ATmega128, 16 MHz, ca. 9 KB flash) | ✅ |
| Arduino als programmer | ✅ |
| Bedrading | ✅ |
| Signature-test (`0x1e9702`) | ✅ |
| Back-up proberen | ✅ beveiligd, niet bruikbaar |
| Flashen | ✅ |
| `version` via USB | ✅ |

---

## 1. Waar zit J5

![Waar zit J5 op het moederbord](images/guide-1-where-is-j5.jpg)

- **Plek:** de zwarte 10-pins header met het opschrift **J5**, onder de grote chip U1 en rechts van het kristal Y2 (16.000). Langs de rand van de print staat "to Cartridge & STK-500".
- **Kabel:** de grijze lintkabel naar de cartridgesleuf zat hierop. Die blijft tijdens het flashen los.
- **Pin 1:** bovenste rij, helemaal rechts, naast R80. Daar zat ook de rode draad van de lintkabel.

```
         J5  (bovenaanzicht, zoals op de foto)
    9    7    5    3    1      ← rij van de chip af (pin 1 naast R80)
   10    8    6    4    2      ← rij langs de rand van de print
   ==== rand van de print ====
```

![J5-pinnen op de foto](images/guide-2-j5-pins.jpg)

Er worden maar 5 pinnen gebruikt:

| J5 | signaal | functie |
|---|---|---|
| 1 | PDO | data uit de chip (naar MISO van de programmer) |
| 3 | SCK | klok |
| 4 | PDI | data naar de chip (van MOSI van de programmer) |
| 5 | RESET | reset |
| 6 | GND | massa |

> 🚫 **Steek geen standaard 10-pins AVR-ISP-kabel direct in J5**, ook al staat er "STK-500" bij. De pinnen zitten anders. Gebruik losse female-female jumperdraadjes.

## 2. Arduino als programmer instellen

Doe dit met nog niets aangesloten op de Cricut. Dit plan gaat uit van een Uno of Nano. Een Mega of Leonardo gebruikt andere pinnen.

1. Open de Arduino IDE en kies **File → Examples → 11.ArduinoISP → ArduinoISP**.
2. Kies je board en poort, en upload.
3. Zet **pas na de upload** een **condensator van 10 µF tussen RESET en GND** op de Arduino, met het minpootje (de streep) aan GND. Zo reset de Arduino zichzelf niet als avrdude verbinding maakt. Haal hem weg als je later weer sketches wilt uploaden.

![Condensator tussen RESET en GND op een Uno en een Nano](images/guide-4-capacitor.png)

- **Uno:** in de korte header langs de onderrand (IOREF · RESET · 3.3V · 5V · GND · GND · Vin). Het lange pootje (+) gaat in **RESET**, het korte pootje aan de kant van de streep (−) in **GND**.
- **Nano:** **RST** en **GND** zitten naast elkaar, aan beide kanten van het board.
- Zet hem niet omgekeerd: de streep (−) moet altijd aan GND.

## 3. Bedrading

Haal bij allebei de stekker eruit voordat je bedraadt.

![Bedrading Arduino naar J5](images/guide-3-wiring-arduino.png)

| Arduino | J5 | signaal |
|---|---|---|
| GND | 6 (onder midden) | GND |
| D13 | 3 (boven, 2e van rechts) | SCK |
| D12 | 1 (boven rechts, bij R80) | PDO |
| D11 | 4 (onder, 2e van rechts) | PDI |
| D10 | 5 (boven midden) | RESET |

**Sluit de 5V van de Arduino niet aan.** De Cricut krijgt stroom van zijn eigen voeding.

## 4. avrdude klaarzetten

Je gebruikt de avrdude die met de Arduino IDE is meegekomen. Zet deze regels bovenaan in je terminalsessie:

```bash
A=~/Library/Arduino15/packages/arduino/tools/avrdude/6.3.0-arduino17
ls /dev/cu.usb*                              # poort van de Arduino zoeken
PORT=/dev/cu.usbmodem831101                  # nummer verandert soms na opnieuw insteken: check met ls
avr() { "$A/bin/avrdude" -C "$A/etc/avrdude.conf" -c stk500v1 -P "$PORT" -b 19200 -p m128 "$@"; }
cd ~/Documents/Projects/cricut-project/cricut-python
```

Bestaat de map van `A` niet? Kijk dan met `ls ~/Library/Arduino15/packages/arduino/tools/avrdude/` welk versienummer er staat en vul dat in.

`avr` is een kleine functie en geen variabele: in zsh (de standaard-shell op de Mac) werkt `avr` met spaties erin niet.

## 5. Signature-test (leest alleen, verandert niets)

1. Steek de Arduino in je Mac.
2. Zet de Cricut aan met zijn eigen voeding.
3. Draai:

```bash
avr
```

✅ Goed: `Device signature = 0x1e9702 (probably m128)`

| melding | oorzaak |
|---|---|
| `0x000000` of `0xffffff` | Bedrading. Meestal zijn pin 1 en 4 omgewisseld, mist GND of staat de Cricut uit. |
| `not in sync` / `programmer is not responding` | De condensator ontbreekt, de poort is fout of ArduinoISP staat er niet op. |
| een andere signature | Stop en vraag het eerst na. Dan is het geen ATmega128. |

**Ga niet verder voordat je `0x1e9702` ziet.**

## 6. Back-up proberen

```bash
cd ~/Documents/Projects/cricut-project/cricut-python
avr -U flash:r:original-v1.34.hex:i
avr -U eeprom:r:original-eeprom.hex:i
```

Bestaat het bestand vooral uit `FF` of onzin, dan is de chip beveiligd. Dat is normaal en je kunt gewoon door.

## 7. Flashen

Er zitten twee versies bij:

| bestand | wat |
|---|---|
| `freecut-v2.hex` | **mijn versie** (0.2): STOP wordt aan de app gemeld en de naam van de opdracht staat op het display. Aanbevolen. |
| `freecut-v1.hex` | het originele Freecut (0.1), alleen aangepast zodat het met een moderne compiler bouwt |

```bash
avr -U flash:w:freecut-v2.hex:i
```

- Raak de fuses **niet** aan. Er staat bewust geen `-U lfuse`/`hfuse` in het commando.
- Bij 19200 baud duurt dit een minuut of twee. Haal niets los zolang hij bezig is.
- avrdude controleert na het schrijven zelf of alles goed staat. Je wilt `verified` zien.

## 8. Controleren

1. Zet de Cricut uit en haal de Arduino los. De cartridgekabel mag los blijven, want Freecut gebruikt hem niet. Of, om latere versies te flashen zonder de machine open te maken, leid je zijn losse eind naar buiten door de cartridgesleuf: zie [Later flashen zonder de machine open te maken](#later-flashen-zonder-de-machine-open-te-maken).
2. Zet de Cricut aan. Hij hoort te piepen, en op het display staat `Freecut v0.2` (`Freecut v0.1` bij v1).
3. Verbind de Cricut met USB en draai (de eerste keer maak je een venv met pyserial):

```bash
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
source .venv/bin/activate
python3 cricut.py ports
python3 cricut.py send --port /dev/cu.usbserial-XXXX version
```

✅ Goed: `Freecut version 0.2` (of `0.1` bij v1)

## 9. Eerste snede

```bash
source .venv/bin/activate
python3 cricut.py preview ontwerp.svg --width 50
python3 cricut.py cut ontwerp.svg --width 50 --pressure 150 --port /dev/cu.usbserial-XXXX
```

- **Mat laden:** met het keypad. Rechtsonder is unload, de toets links daarvan is load.
- **Instellen:** de draaiknoppen werken niet meer onder Freecut. Druk en snelheid stel je in met `--pressure` en `--speed`.
- **Poort:** het nummer van `/dev/cu.usbserial-…` verandert soms na opnieuw insteken. Check met `python3 cricut.py ports`.
- **Positie:** `--offset X,Y` is in mm vanaf linksboven, eerst de breedte (max. 152 mm), dan de lengte van de mat.

### Druk en mesdiepte

De drukschaal loopt **omgekeerd**: een **lager getal is meer druk**.

```
   0 ─────────── 250 ─────────── 500 ─────────── 1023
 zwaarst                                         lichtst
```

De **mesdiepte** stel je in met het draaiknopje bovenop de meshouder: een **hoger getal is meer mes eruit**. Die werkt mechanisch, dus ook onder Freecut.

**Gemeten op deze machine (4 december 2026):**

| materiaal | mes | druk | resultaat |
|---|---|---|---|
| printpapier | 1 | 400 → 250 | niets |
| printpapier | 3 | 700 → 250 | alleen gekrast, dieper naarmate het getal daalde |
| karton 0,3 mm | 6 | 200 | niet door |
| karton 0,3 mm | 6 | **150** | **schoon door** ✅ |

Test een nieuw materiaal met **geneste vierkanten**: elk vierkant 10 mm kleiner en 50 lager in druk (bijv. 40 mm op 250, 30 mm op 200, 20 mm op 150, 10 mm op 100). Het eerste vierkant dat er schoon uit komt, geeft je instelling. Is het net niet genoeg, probeer dan `--passes 2`.

## Later flashen zonder de machine open te maken

Freecut gebruikt de cartridgesleuf niet, dus de lintkabel kan dienen als programmeerkabel. Doe dit één keer, met de machine open:

1. Steek de lintkabel in **J5**, rode draad op pin 1 (naast R80, zie stap 1).
2. Haal het andere eind los van de connector op het printje van de cartridgesleuf.
3. Leid dat losse eind naar buiten door de opening van de sleuf en zet het vast in het 3D-geprinte inzetstuk, met de gaatjes van de connector naar buiten. De printbestanden staan in [`designs/connector-mount.3mf`](designs/connector-mount.3mf) (SolidCraft-bron: `designs/connector-mount.sc`).
4. Maak de machine dicht.

Vanaf dan **is** de connector in de sleuf J5, pin voor pin.

![De connector van de lintkabel in het 3D-geprinte inzetstuk, in de oude cartridgesleuf](images/photo-connector-mount.jpg)

### Welk gaatje is welk

De kabel voert de pinnen op volgorde: de rode draad is pin 1, de draad ernaast pin 2, enzovoort. In de connector zijn pin 1 en 2 het paar gaatjes aan de kant van de rode draad, 3 en 4 het volgende paar, enzovoort. Pin 1 is vaak gemarkeerd met een klein driehoekje; dan zitten in die kolom de oneven pinnen.

In de sleuf staat de connector rechtop, zoals op de foto: twee kolommen van vijf gaatjes, nok rechts. Van voren gezien, met de rode draad boven:

```
     kant rode draad
     ┌───────────┐
     │  1     2  │   ← paar 1: PDO en (vrij)
     │  3     4  │   ← paar 2: SCK en PDI
     │  5     6  ├┐  ← paar 3: RESET en GND
     │  7     8  ├┘    nok
     │  9    10  │
     └───────────┘
   ene kolom       andere kolom
   oneven pinnen   even pinnen
```

Zit de rode draad onder? Tel de paren dan van onder naar boven.

Welke kolom de oneven pinnen heeft, hangt af van hoe de connector is geperst, dus controleer dat één keer. Meet met de machine uit met de ohmmeter van beide gaatjes van het **derde** paar (het middelste) naar de massa van de machine (de metalen rand van de USB-aansluiting). Het gaatje dat 0 Ω geeft is pin 6 (GND): in die kolom zitten de even pinnen, in de andere de oneven.

### Flashen

Sluit de Arduino aan zoals in stap 3, met mannelijke jumperpinnen in de gaatjes van de connector:

| Arduino | sleufconnector | signaal |
|---|---|---|
| GND | 6 | GND |
| D13 | 3 | SCK |
| D12 | 1 | PDO |
| D11 | 4 | PDI |
| D10 | 5 | RESET |

Laat pin 2 en 7–10 vrij en sluit de 5V van de Arduino niet aan. Volg daarna stap 4, 5 en 7: eerst de signature-test (`0x1e9702`), dan bijvoorbeeld

```bash
avr -U flash:w:freecut-v2.hex:i
```

Trek de jumperdraden er daarna weer uit.

## Terug naar de originele firmware?

Niet voor deze machine. Op 4 december 2026 gaf stap 6 alleen onzin terug (een oplopend patroon `00 00 01 01 02 02 …`). De lock-byte is `0x0C`, dus de chip is tegen uitlezen beveiligd. Gemeten fuses: lfuse `0x3F`, hfuse `0xD8`, efuse `0xFF`. Raak die niet aan.

Heb je bij een andere machine wél een bruikbare back-up, dan zet je die zo terug:

```bash
avr -U flash:w:original-v1.34.hex:i
```

## Foto's

| bestand | wat |
|---|---|
| `images/photo-motherboard-overview.jpg` | het hele moederbord met de lintkabel naar de cartridgesleuf |
| `images/photo-motherboard-left.jpg` | de linkerhelft van het moederbord: U1, J5 en J10 |
| `images/photo-chip-u1.jpg` | de chip U1 (sticker "Provo Craft 4106", kristal Y2 16.000) |
| `images/photo-j5-closeup.jpg` | close-up van J5 met de lintkabel los |
| `images/photo-connector-mount.jpg` | de connector van de lintkabel in het 3D-geprinte inzetstuk, in de cartridgesleuf |
| `images/guide-*.jpg/png` | geannoteerde uitleg (gegenereerd uit de foto's) |
| `images/guide-4-capacitor.png` (+ `.svg`) | waar de 10 µF-condensator op een Uno of Nano komt |
