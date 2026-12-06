# Freecut v2 bouwen (mijn versie)

*English version: [BUILDING.md](BUILDING.md)*

Deze map bevat **mijn versie van Freecut**, de open firmware voor de Cricut Personal. Hij begint bij het origineel in [`../freecut-v1/`](../freecut-v1/) en hier komen nieuwe functies bij; v1 blijft zo dicht mogelijk bij het origineel. Dit bestand is een aanvulling op Freecuts eigen [`README`](README): dat legt uit wat Freecut is, welke commando's het kent en hoe J5 zit. Hier staat hoe je het op deze Mac bouwt, controleert en aanpast.

## Waar komt dit vandaan

- **Niet mijn werk.** Freecut is geschreven door de Freecut-auteurs (Copyright 2010 &lt;freecutfirmware@gmail.com&gt;) en valt onder de **GNU GPL versie 2**, zie [`COPYRIGHT`](COPYRIGHT).
- **Bron:** <https://github.com/Arlet/Freecut>, commit `c636141`. De fork <https://github.com/kfix/Freecut> staat op precies dezelfde commit.
- **Geschiedenis:** deze map is een kopie van `freecut-v1/` van 5 december 2026. De geschiedenis van het origineel staat daar: `git log -- freecut freecut-v1`.
- **Licentie:** mijn wijzigingen vallen ook onder GPL v2, net als de rest van Freecut.

### Wijzigingen ten opzichte van het origineel

| datum | bestanden | wat |
|---|---|---|
| 2026-12-04 | `timer.c`, `usb.c` | oude interruptnamen (`SIG_…`) vervangen door de huidige (`…_vect`), anders bouwt het niet met een moderne avr-gcc. In beide bestanden staat bovenin een notitie. |
| 2026-12-04 | `.gitignore`, `BUILDING-nl.md`, `BUILDING.md` | nieuw: build-uitvoer negeren en deze uitleg |
| 2026-12-05 | `stepper.c`, `stepper.h`, `main.c`, `cli.c`, `version.h` | **versie 0.2.** De STOP-knop wordt via USB gemeld als `# stop`. Na STOP worden `move` en `draw` genegeerd tot het nieuwe commando `clear` (of de load/unload-toetsen), zodat regels die nog onderweg zijn niet opnieuw gaan snijden. STOP zet de X-positie niet meer op 0, dus de kop houdt zijn plek. Nieuw commando `lcd <tekst>` zet maximaal 16 tekens op het display (`lcd` zonder tekst maakt het leeg). In elk bestand staat bovenin een notitie. |

Verder is alles ongewijzigd. Het precieze verschil zie je met `diff -r ../freecut-v1 .` (de BUILDING-bestanden kun je negeren).

## Wat je nodig hebt

`avr-gcc` met `avr-libc`, en `make`.

| systeem | hoe |
|---|---|
| **macOS met de Arduino IDE** (getest) | zit er al bij: `~/Library/Arduino15/packages/arduino/tools/avr-gcc/7.3.0-atmel3.6.1-arduino7/bin`. `make` komt van de Xcode command line tools (`xcode-select --install`). |
| macOS met Homebrew | `brew tap osx-cross/avr && brew install avr-gcc` |
| Linux (Debian/Ubuntu) | `sudo apt install gcc-avr avr-libc make` |

## Bouwen

```bash
cd ~/Documents/Projects/cricut-project/freecut-v2
export PATH=~/Library/Arduino15/packages/arduino/tools/avr-gcc/7.3.0-atmel3.6.1-arduino7/bin:$PATH
make
```

Dat levert `freecut.hex` op (ATmega128, 16 MHz). Opruimen doe je met `make clean`.

- De meldingen `Duplicate entry in file …: ISR` komen van `ctags`, dat de Makefile voor het gemak meedraait. Die kun je negeren.
- De Makefile bouwt met `-Werror`: elke waarschuwing breekt de build af. Met een andere compilerversie kan dat nieuwe waarschuwingen geven. Los ze bij voorkeur op. Als noodgreep kun je `-Werror` uit `CFLAGS` in de `Makefile` halen.

## Controleren

Zolang je niets aan de code hebt veranderd, is de uitkomst byte voor byte gelijk aan de meegeleverde `freecut-v2.hex`:

```bash
cmp freecut.hex ../cricut-python/freecut-v2.hex && echo identiek
avr-size freecut.elf        # ca. 9,0 KB flash van de 128 KB
```

Met avr-gcc 7.3.0 (Arduino IDE) is dat op 5 december 2026 gecontroleerd. Een andere compilerversie kan een iets andere maar even goede hex geven.

## Flashen

Volg [`../cricut-python/FLASHING-WITH-ARDUINO-nl.md`](../cricut-python/FLASHING-WITH-ARDUINO-nl.md). Wil je je eigen build flashen in plaats van de meegeleverde, gebruik dan in stap 7:

```bash
avr -U flash:w:../freecut-v2/freecut.hex:i
```

Werkt je versie goed, kopieer hem dan naar `../cricut-python/freecut-v2.hex`, zodat die altijd overeenkomt met wat er op de machine staat. Verhoog bij een echte wijziging ook het nummer in `version.h` (0.2, 0.3, …) en zet een regel in de tabel hierboven, dan zie je op het display en met `version` welke versie erop staat. Freecut Studio en `cricut.py` gebruiken de nieuwe commando's vanaf 0.2.

## Kaart van de code

| bestand | wat |
|---|---|
| `main.c` | opstarten, hoofdlus, keypad-toetsen (load, unload) |
| `cli.c` | de commando's via USB (`move`, `draw`, `curve`, `speed`, `press`, …) en de prompt `N>` |
| `stepper.c` | de commandowachtrij, motoren, mes omhoog/omlaag, laden en uitrollen van de mat |
| `timer.c` | timers: snelheid van de motoren, PWM voor de mesdruk, piepjes |
| `usb.c` | seriële poort (115200 baud) naar de FTDI-chip, met in- en uitvoerbuffers |
| `keypad.c`, `lcd.c`, `dial.c` | toetsenbord, display en de draaiknoppen (die laatste doen bijna niets) |
| `flash.c` | uitlezen van de flashchip uit de cartridgesleuf |
| `version.h` | versienummer dat op het display en bij `version` verschijnt |

## Goed om te weten

Dingen die we tijdens het testen in de code hebben uitgezocht:

- **Het mes gaat omhoog zodra de wachtrij leeg is** (`do_next_command` in `stepper.c`). De wachtrij is 8 commando's lang. Krijgt de machine haar commando's niet snel genoeg, dan gaat het mes bij elk lijnstukje op en neer.
- **Invoerbuffer van 128 bytes** (`usb.c`). Freecuts README zegt "wacht op de `>` voordat je de volgende regel stuurt". `cricut.py` stuurt bewust een paar regels vooruit (maximaal 96 bytes onbevestigd), zodat de wachtrij niet leegloopt. Ga je dit aanpassen, blijf dan ruim onder de 128 bytes, anders gaan er tekens verloren.
- **Uitrollen gaat maar tot 250 stappen voor de oorsprong** (`MAT_EDGE` in `stepper.c`). Na een herstart is de oorsprong de plek waar de mat op dat moment ligt, dus rolt "unload" dan maar ca. 16 mm uit.
- **Snelheid:** `speed 100` is 250 kHz / 100 = 2,5 kHz stappen. Lager is sneller, onder ongeveer 60 slaan de motoren stappen over.
- **Druk:** `press` loopt van 0 (zwaarst) tot 1023 (lichtst).
- **`curve`** tekent een Bézier-kromme in de firmware zelf. `cricut.py` gebruikt het (nog) niet: die vlakt krommen zelf af tot korte lijnstukjes.
- **STOP** op het keypad breekt een snede direct af, tilt het mes op en leegt de wachtrij. Vanaf 0.2 meldt hij ook `# stop` en negeert hij `move`/`draw` tot `clear`. Freecut Studio en `cricut.py` sturen `clear` aan het begin van elke opdracht.

## Bijwerken vanaf het origineel

Komt er ooit een nieuwe versie van Freecut uit, dan gaat die naar `freecut-v1/` (zie [de BUILDING-nl.md daar](../freecut-v1/BUILDING-nl.md#bijwerken-vanaf-het-origineel)). Neem hier met de hand over wat nuttig is.
