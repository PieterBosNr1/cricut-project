#!/usr/bin/env python3
"""
cricut_probe.py - vraag model en firmwareversie op van een Cricut met ORIGINELE firmware.

Er is geen sleutel voor nodig en er wordt niets gewijzigd: het stuurt alleen de
"wie ben je?"-vraag (commando 0x12) die libcutter ook gebruikt.

Gebruik:  python3 cricut_probe.py /dev/ttyUSB0      (Windows: COM3)
"""
import sys
import time

try:
    import serial
except ImportError:
    sys.exit("pyserial ontbreekt: pip install pyserial")

MODELS = {0x0A: "Cricut Personal", 0x14: "Cricut Expression", 0x1E: "Cricut Mini"}
# Uit de libcutter-compatibiliteitstabel
SUPPORTED = {("Cricut Personal", 1, 31), ("Cricut Personal", 1, 34)}


def probe(port: str):
    ser = serial.Serial(port, baudrate=200000, bytesize=8, parity="N", stopbits=2,
                        timeout=1.5, xonxoff=False, rtscts=False)
    try:
        time.sleep(0.3)
        ser.reset_input_buffer()
        for attempt in range(1, 7):                 # eerste vraag gaat vaak verloren
            ser.reset_input_buffer()
            ser.write(bytes([0x04, 0x12, 0x00, 0x00, 0x00]))
            head = ser.read(1)
            if not head:
                continue
            body = ser.read(head[0])
            resp = head + body
            if len(resp) == 7 and resp[0] == 6:
                return resp
            print(f"Onverwacht antwoord (poging {attempt}): {resp.hex(' ')}")
        return None
    finally:
        ser.close()


def main():
    if len(sys.argv) != 2:
        try:
            from serial.tools import list_ports
            print("Beschikbare poorten:")
            for p in list_ports.comports():
                print(f"  {p.device:20} {p.description}")
        except Exception:
            pass
        sys.exit(f"\nGebruik: {sys.argv[0]} <poort>")

    resp = probe(sys.argv[1])
    if resp is None:
        sys.exit("Geen antwoord. Staat de Cricut aan, zit de USB-kabel erin en is dit de juiste poort?")

    model = MODELS.get(resp[2], f"onbekend model (0x{resp[2]:02x})")
    major, minor = resp[4], resp[6]
    print(f"Model:     {model}")
    print(f"Firmware:  v{major}.{minor:02d}")
    if (model, major, minor) in SUPPORTED:
        print("Route A (originele firmware + libcutter) is mogelijk met deze versie.")
    elif model == "Cricut Personal" and (major, minor) < (1, 31):
        print("Deze firmware is te oud voor libcutter. Route A gaat dan niet; Freecut (route B) wel.")
    else:
        print("Deze versie staat niet in de libcutter-lijst: kan werken, maar is niet getest.")


if __name__ == "__main__":
    main()
