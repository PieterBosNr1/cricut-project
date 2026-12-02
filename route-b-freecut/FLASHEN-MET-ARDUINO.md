# Freecut flashen met een Arduino als programmer

Stappenplan voor **deze** Cricut Personal: moederbord "CRICUT Version P1, 28.09.06, Cognitive Devices", chip U1 met het label "Provo Craft 4106", kristal Y2 van 16.000 MHz.

> ⚠️ Flashen wist de originele firmware (v1.34) **permanent**. Een back-up lukt waarschijnlijk niet, omdat de chip vermoedelijk tegen uitlezen beveiligd is.

## Status

| stap | status |
|---|---|
| Machine open, J5 gevonden | ✅ |
| `freecut/freecut.hex` gebouwd (ATmega128, 16 MHz, ca. 9 KB flash) | ✅ |
| Arduino als programmer | ⬜ |
| Bedrading | ⬜ |
| Signature-test (`0x1e9702`) | ⬜ |
| Back-up proberen | ⬜ |
| Flashen | ⬜ |
| `version` via USB | ⬜ |

---

## 1. Waar zit J5

![Waar zit J5 op het moederbord](afbeeldingen/uitleg-1-waar-zit-j5.jpg)

- **Plek:** de zwarte 10-pins header met het opschrift **J5**, onder de grote chip U1 en rechts van het kristal Y2 (16.000). Langs de rand van de print staat "to Cartridge & STK-500".
- **Kabel:** de grijze lintkabel naar de cartridgesleuf zat hierop. Die blijft tijdens het flashen los.
- **Pin 1:** bovenste rij, helemaal rechts, naast R80. Daar zat ook de rode draad van de lintkabel.

```
         J5  (bovenaanzicht, zoals op de foto)
    9    7    5    3    1      ← rij van de chip af (pin 1 naast R80)
   10    8    6    4    2      ← rij langs de rand van de print
   ==== rand van de print ====
```

![J5-pinnen op de foto](afbeeldingen/uitleg-2-j5-pinnen.jpg)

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

## 3. Bedrading

Haal bij allebei de stekker eruit voordat je bedraadt.

![Bedrading Arduino naar J5](afbeeldingen/uitleg-3-bedrading-arduino.png)

| Arduino | J5 | signaal |
|---|---|---|
| D12 | 1 (boven rechts, bij R80) | PDO |
| D13 | 3 (boven, 2e van rechts) | SCK |
| D11 | 4 (onder, 2e van rechts) | PDI |
| D10 | 5 (boven midden) | RESET |
| GND | 6 (onder midden) | GND |

**Sluit de 5V van de Arduino niet aan.** De Cricut krijgt stroom van zijn eigen voeding.

## 4. avrdude klaarzetten

Je gebruikt de avrdude van PlatformIO (zie `README.md`). Zet deze regels bovenaan in je terminalsessie:

```bash
export PATH=~/.platformio/packages/toolchain-atmelavr/bin:~/.platformio/packages/tool-avrdude:$PATH
ls /dev/cu.usbmodem* /dev/cu.usbserial*      # poort van de Arduino zoeken
PORT=/dev/cu.usbmodemXXXX                    # invullen
AVR="avrdude -C $HOME/.platformio/packages/tool-avrdude/avrdude.conf -c stk500v1 -P $PORT -b 19200 -p m128"
```

Krijg je de melding dat `avrdude.conf` niet bestaat? Laat dan het stuk `-C …avrdude.conf` weg.

## 5. Signature-test (leest alleen, verandert niets)

1. Steek de Arduino in je Mac.
2. Zet de Cricut aan met zijn eigen voeding.
3. Draai:

```bash
$AVR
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
cd ~/Documents/Prive/Projects/Cricut-project/route-b-freecut
$AVR -U flash:r:original-v1.34.hex:i
$AVR -U eeprom:r:original-eeprom.hex:i
```

Bestaat het bestand vooral uit `FF` of onzin, dan is de chip beveiligd. Dat is normaal en je kunt gewoon door.

## 7. Flashen

```bash
$AVR -U flash:w:freecut/freecut.hex:i
```

- Raak de fuses **niet** aan. Er staat bewust geen `-U lfuse`/`hfuse` in het commando.
- Bij 19200 baud duurt dit een minuut of twee. Haal niets los zolang hij bezig is.
- avrdude controleert na het schrijven zelf of alles goed staat. Je wilt `verified` zien.

## 8. Controleren

1. Zet de Cricut uit en haal de Arduino los. De cartridgekabel mag los blijven, want Freecut gebruikt hem niet.
2. Zet de Cricut aan. Hij hoort te piepen. Er is geen scherm, dus je ziet geen melding.
3. Verbind de Cricut met USB en draai:

```bash
python3 cricut.py ports
python3 cricut.py send --port /dev/cu.usbserial-XXXX version
```

✅ Goed: `Freecut version 0.1`

## 9. Eerste snede

```bash
python3 cricut.py preview ontwerp.svg --width 50
python3 cricut.py cut ontwerp.svg --width 50 --pressure 700 --port /dev/cu.usbserial-XXXX
```

- **Mat laden:** met het keypad. Rechtsonder is unload, de toets links daarvan is load.
- **Instellen:** de draaiknoppen werken niet meer onder Freecut. Druk en snelheid stel je in met `--pressure` en `--speed`.
- **Eerste test:** snij een vierkant van 50 mm op printpapier en meet het na.

## Terug naar de originele firmware?

Dat kan alleen als stap 6 een bruikbaar `original-v1.34.hex` opleverde:

```bash
$AVR -U flash:w:original-v1.34.hex:i
```

## Foto's

| bestand | wat |
|---|---|
| `afbeeldingen/foto-moederbord-overzicht.jpg` | het hele moederbord met de lintkabel naar de cartridgesleuf |
| `afbeeldingen/foto-moederbord-links.jpg` | de linkerhelft van het moederbord: U1, J5 en J10 |
| `afbeeldingen/foto-chip-u1.jpg` | de chip U1 (sticker "Provo Craft 4106", kristal Y2 16.000) |
| `afbeeldingen/foto-j5-closeup.jpg` | close-up van J5 met de lintkabel los |
| `afbeeldingen/uitleg-*.jpg/png` | geannoteerde uitleg (gegenereerd uit de foto's) |
