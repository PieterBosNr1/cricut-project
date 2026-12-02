# Route A: originele firmware (niet destructief)

De machine blijft zoals hij is, en cartridges blijven werken. De pc stuurt versleutelde commando's via hetzelfde protocol als libcutter (https://github.com/vangdfang/libcutter).

## Wat je nodig hebt

1. **Firmware v1.31 of hoger.** libcutter meldt v1.31 en v1.34 van de Personal als werkend en v1.00 als te oud.
2. **Een sleutelbestand** met de MOVE-, LINE- en CURVE-sleutels in het libcutter-formaat. Die worden niet meegeleverd; je moet ze zelf regelen.

## Stap 1: firmware controleren

```bash
pip3 install pyserial
python3 cricut_probe.py                       # toont de poorten
python3 cricut_probe.py /dev/cu.usbserial-XXXX
```

Het script stuurt alleen de vraag "welk model en welke versie?" (commando `0x12`, 200000 baud, 8N2). Het verandert niets aan de machine en heeft geen sleutels nodig.

✅ Getest op jouw machine: **Cricut Personal, firmware v1.34**. Dit is een versie die libcutter als werkend meldt.

## Stap 2: sleutelbestand

Maak een tekstbestand, bijvoorbeeld `keys.txt`, in dit formaat (de waarden hieronder zijn nep):

```
MOVE_KEY_0  0x0123abcd
MOVE_KEY_1  0x0123abcd
MOVE_KEY_2  0x0123abcd
MOVE_KEY_3  0x0123abcd
LINE_KEY_0  0x0123abcd
LINE_KEY_1  0x0123abcd
LINE_KEY_2  0x0123abcd
LINE_KEY_3  0x0123abcd
```

CURVE-sleutels zijn niet nodig, want curves worden omgezet naar korte lijnstukjes. Deel dit bestand niet en zet het niet in git.

## Stap 3: sleutels testen (mes blijft omhoog)

```bash
pip3 install -r requirements.txt
python3 cricut_a.py test-move --port /dev/cu.usbserial-XXXX --keys keys.txt
```

De kop hoort 1 inch opzij en 1 inch de mat in te gaan, en daarna terug. Houd je hand bij de aan/uit-knop: met verkeerde sleutels kan hij een onverwachte kant op gaan.

## Stap 4: snijden

```bash
python3 cricut_a.py info    ontwerp.svg --width 80
python3 cricut_a.py preview ontwerp.svg --width 80        # schrijft preview.svg
python3 cricut_a.py cut     ontwerp.svg --width 80 --port /dev/cu.usbserial-XXXX --keys keys.txt
```

- **Snelheid en druk** stel je in met de **draaiknoppen op de machine**. Begin met lage druk op printpapier.
- **Opties:** `--width`/`--height`/`--scale`, `--offset X,Y` (mm, standaard `5,5`), `--absolute`, `--rotate`, `--flip-x`/`--flip-y`, `--passes N`, `--overcut mm`.
- **Snijvlak:** 152 mm breed en 292 mm lang. De eerste 12,7 mm (½") van de mat blijft vrij, net als in libcutter.
- **Volgorde:** gaten worden eerst gesneden, de buitencontour als laatste.
- **Tekst** eerst omzetten met *Pad → Object naar pad*, en een bitmap met *Pad → Bitmap overtrekken*.
- **Kalibratie:** snij een vierkant van 50 mm en meet het na. Wijkt het af, pas dan `UNITS_PER_INCH` (404) aan bovenin `cricut_a.py`.

## Bestanden

| bestand | wat |
|---|---|
| `cricut_probe.py` | alleen model en firmware opvragen |
| `cricut_a.py` | snijtool (info, preview, cut, test-move, probe) |
| `svg_paths.py` | SVG inlezen, afvlakken en snijvolgorde bepalen |
