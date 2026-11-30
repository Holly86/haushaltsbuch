#!/usr/bin/env python3
"""Erzeugt die erfundenen Test-PDFs für den Eingang (AP2).

Aufruf:  python3 werkzeuge/testdaten/eingang_pdfs.py
Ziel:    crates/kern/tests/daten/eingang/

Alle Banken, Namen, IBANs (Prüfziffer 00) und Beträge sind erfunden. Die drei Layouts ahmen
übliche Bauarten von Kontoauszügen nach, ohne eine echte Bank zu kopieren:
  stadtkasse  – Vorzeichen am Betrag, „Kontostand am …“ oben und unten, Buchungsart in der ersten Zeile
  direktbank  – Soll und Haben nur über die Spalte, kurze Daten ohne Jahr, zwei Seiten mit Übertrag
  musterbank  – Text zuerst, Wertstellung, Betrag mit „S“/„H“, Buchungsdatum als Überschrift
Beträge stehen hier in Cent (ganze Zahlen), nie als Kommazahl.
"""
from pathlib import Path

from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas

ZIEL = Path(__file__).resolve().parents[2] / "crates" / "kern" / "tests" / "daten" / "eingang"
BREITE, HOEHE = A4


def geld(cent: int) -> str:
    """12345 -> '123,45', immer ohne Vorzeichen."""
    cent = abs(cent)
    euro = f"{cent // 100:,}".replace(",", ".")
    return f"{euro},{cent % 100:02d}"


def mit_minus(cent: int) -> str:
    """-12345 -> '-123,45' (Vorzeichen vorn, wie auf vielen Auszügen)."""
    return ("-" if cent < 0 else "") + geld(cent)


def blatt(name: str, titel: str) -> canvas.Canvas:
    c = canvas.Canvas(str(ZIEL / name), pagesize=A4, invariant=1)
    c.setTitle(titel)
    c.setAuthor("Erfundene Testdaten")
    return c


# (Buchungstag, Wertstellung, Cent, Buchungsart, Name, Zweck) – Dezember 2026, alles erfunden.
STADTKASSE = [
    ("01.12.2026", "01.12.2026", -95000, "Dauerauftrag", "Hausverwaltung Beispiel", "Miete Dezember Wohnung 3"),
    ("03.12.2026", "03.12.2026", -1250, "Kartenzahlung", "Bäckerei Korn", "Filiale Marktplatz"),
    ("03.12.2026", "03.12.2026", -1250, "Kartenzahlung", "Bäckerei Korn", "Filiale Marktplatz"),
    ("07.12.2026", "07.12.2026", -8900, "Lastschrift", "Stadtwerke Beispielstadt",
     "Abschlag Strom Mandat: SW-4711 Gläubiger-ID: DE00ZZZ00000000001"),
    ("15.12.2026", "15.12.2026", 25000, "Gutschrift", "Tom Beispiel", "Umbuchung Haushalt"),
    ("28.12.2026", "28.12.2026", -4599, "Kartenzahlung", "Drogerie Hell", "Einkauf 28.12.2026 Bon 5521"),
]


def stadtkasse(name: str, iban: str, anfang: int, ende: int | None = None, zusatz: str = "") -> None:
    """Sparkassen-ähnlich. `ende` absichtlich falsch setzen, um eine Abweichung zu erzeugen."""
    c = blatt(name, "Kontoauszug 12/2026")
    c.setFont("Helvetica-Bold", 13)
    c.drawString(50, 790, "Erfundene Stadtkasse Nordstadt")
    c.setFont("Helvetica", 9)
    c.drawString(50, 775, "Tom und Lena Beispiel · Musterweg 1 · 30000 Beispielstadt")
    c.drawRightString(545, 790, "Kontoauszug 12/2026")
    c.drawRightString(545, 775, f"IBAN: {iban}")
    c.drawRightString(545, 762, "BIC: ERFUDEXXXXX")
    y = 730
    c.setFont("Helvetica-Bold", 9)
    c.drawString(50, y, "Datum")
    c.drawString(120, y, "Erläuterung")
    c.drawRightString(545, y, "Betrag EUR")
    c.line(50, y - 4, 545, y - 4)
    y -= 20
    c.drawString(50, y, "Kontostand am 30.11.2026, Auszug Nr. 11")
    c.drawRightString(545, y, mit_minus(anfang))
    c.setFont("Helvetica", 9)
    summe = anfang
    for tag, _wert, cent, art, wer, zweck in STADTKASSE:
        summe += cent
        y -= 20
        c.drawString(50, y, tag)
        c.drawString(120, y, art)
        c.drawRightString(545, y, mit_minus(cent))
        y -= 11
        c.drawString(120, y, wer)
        y -= 11
        c.drawString(120, y, zweck)
    y -= 24
    c.setFont("Helvetica-Bold", 9)
    c.drawString(50, y, "Kontostand am 31.12.2026 um 20:03 Uhr")
    c.drawRightString(545, y, mit_minus(summe if ende is None else ende))
    c.setFont("Helvetica", 8)
    y -= 30
    c.drawString(50, y, "Dispositionskredit 1.000,00 EUR · Sollzinssatz 9,90 % · Abschluss zum 31.12.2026")
    if zusatz:
        c.drawString(50, y - 12, zusatz)
    c.showPage()
    c.save()


# (Buchungstag, Wertstellung, Cent, Buchungsart, Name, Zweck)
DIREKTBANK = [
    ("01.12.", "01.12.", -4999, "Lastschrift", "Mobilfunk Beispiel GmbH", "Rechnung 12/2026 Kundennr 880011"),
    ("02.12.", "02.12.", -6240, "Kartenzahlung", "Tankstelle Nordring", "Kartenzahlung 01.12."),
    ("05.12.", "04.12.", -2350, "Kartenzahlung", "Buchhandlung Seite Eins", "Kartenzahlung 03.12."),
    ("10.12.", "10.12.", -30000, "Überweisung", "Lena Beispiel", "Anteil Haushalt Dezember"),
    ("14.12.", "14.12.", 1899, "Gutschrift", "Versandhaus Beispiel", "Erstattung Rücksendung 7731"),
    ("18.12.", "18.12.", -1799, "Lastschrift", "Filmdienst Beispiel", "Abo Dezember"),
    ("23.12.", "23.12.", -8450, "Kartenzahlung", "Spielwaren Kreisel", "Kartenzahlung 22.12."),
    ("29.12.", "29.12.", 285000, "Lohn/Gehalt", "Werkstatt Beispiel GmbH", "Gehalt 12/2026"),
]


def direktbank(name: str, iban: str, anfang: int) -> None:
    """Direktbank-ähnlich: zwei Betragsspalten ohne Vorzeichen, zwei Seiten."""
    c = blatt(name, "Kontoauszug Nummer 012 / 2026")

    def kopf(seite: int) -> float:
        c.setFont("Helvetica-Bold", 12)
        c.drawString(50, 795, "Direktbank Beispiel AG")
        c.setFont("Helvetica", 9)
        c.drawString(50, 778, "Kontoauszug Nummer 012 / 2026 vom 01.12.2026 bis 31.12.2026")
        c.drawString(50, 766, f"Kontonummer 222202 / IBAN {iban}")
        c.drawRightString(545, 795, f"Seite {seite} von 2")
        y = 735
        c.setFont("Helvetica-Bold", 8)
        c.drawString(50, y, "Bu.Tag")
        c.drawString(90, y, "Wert")
        c.drawString(130, y, "Wir haben für Sie gebucht")
        c.drawRightString(450, y, "Belastung in EUR")
        c.drawRightString(545, y, "Gutschrift in EUR")
        c.line(50, y - 4, 545, y - 4)
        c.setFont("Helvetica", 9)
        return y - 20

    def saldo(y: float, text: str, cent: int) -> None:
        c.setFont("Helvetica-Bold", 9)
        c.drawString(130, y, text)
        c.drawRightString(545, y, f"{geld(cent)} {'H' if cent >= 0 else 'S'} EUR")
        c.setFont("Helvetica", 9)

    y = kopf(1)
    saldo(y, "ALTER KONTOSTAND", anfang)
    summe = anfang
    for nr, (tag, wert, cent, art, wer, zweck) in enumerate(DIREKTBANK):
        if nr == 4:
            y -= 22
            c.drawString(130, y, "Übertrag auf Blatt 2")
            c.drawRightString(545, y, geld(summe))
            c.showPage()
            y = kopf(2)
            c.drawString(130, y, "Übertrag von Blatt 1")
            c.drawRightString(545, y, geld(summe))
        summe += cent
        y -= 22
        c.drawString(50, y, tag)
        c.drawString(90, y, wert)
        c.drawString(130, y, art)
        c.drawRightString(450 if cent < 0 else 545, y, geld(cent))
        y -= 11
        c.drawString(130, y, wer)
        y -= 11
        c.drawString(130, y, zweck)
    y -= 26
    saldo(y, "NEUER KONTOSTAND", summe)
    c.setFont("Helvetica", 8)
    c.drawString(50, y - 30, "Rechnungsabschluss: Bitte prüfen Sie die Buchungen. Einwendungen innerhalb von sechs Wochen.")
    c.showPage()
    c.save()


# (Buchungsdatum, Wertstellung, Cent, erste Zeile, zweite Zeile)
MUSTERBANK = [
    ("02.12.2026", "02.12", -2345, "Drogerie Hell", "Kartenzahlung Filiale 12"),
    ("02.12.2026", "01.12", -1590, "Parkhaus Am Wall", "Kartenzahlung"),
    ("11.12.2026", "11.12", -12000, "Praxis Dr. Beispiel", "Rechnung 2026-331 Zahnreinigung"),
    ("21.12.2026", "21.12", 12000, "Versicherung Beispiel a.G.", "Erstattung Rechnung 2026-331"),
    ("30.12.2026", "30.12", 190000, "Praxisgemeinschaft Muster", "Lohn Gehalt Dezember 2026"),
]


def musterbank(name: str, iban: str, anfang: int) -> None:
    """Commerzbank-ähnlich: Text zuerst, Wertstellung, Betrag mit S/H."""
    c = blatt(name, "Kontoauszug vom 31.12.2026")
    c.setFont("Helvetica-Bold", 12)
    c.drawString(50, 795, "Musterbank AG")
    c.setFont("Helvetica", 9)
    c.drawString(50, 778, "Kontoauszug vom 31.12.2026")
    c.drawString(50, 766, "Auszug 12  Blatt 1 von 1")
    c.drawString(300, 778, "Lena Beispiel")
    c.drawString(300, 766, f"IBAN {iban}")
    y = 735
    c.setFont("Helvetica-Bold", 8)
    c.drawString(50, y, "Angaben zu den Umsätzen")
    c.drawString(380, y, "Valuta")
    c.drawRightString(545, y, "Umsatz in EUR")
    c.line(50, y - 4, 545, y - 4)
    c.setFont("Helvetica", 9)
    y -= 20
    c.drawString(50, y, "Alter Saldo per 30.11.2026")
    c.drawRightString(545, y, f"{geld(anfang)} {'H' if anfang >= 0 else 'S'}")
    summe = anfang
    letztes = None
    for datum, valuta, cent, erste, zweite in MUSTERBANK:
        summe += cent
        if datum != letztes:
            y -= 22
            c.setFont("Helvetica-Bold", 9)
            c.drawString(50, y, f"Buchungsdatum: {datum}")
            c.setFont("Helvetica", 9)
            letztes = datum
        y -= 16
        c.drawString(50, y, erste)
        c.drawString(380, y, valuta)
        c.drawRightString(545, y, f"{geld(cent)} {'S' if cent < 0 else 'H'}")
        y -= 11
        c.drawString(50, y, zweite)
    y -= 26
    c.setFont("Helvetica-Bold", 9)
    c.drawString(50, y, "Neuer Saldo per 31.12.2026")
    c.drawRightString(545, y, f"{geld(summe)} {'H' if summe >= 0 else 'S'}")
    c.showPage()
    c.save()


def rechnung(name: str) -> None:
    """Kein Kontoauszug: führt zur Rückfrage „Was ist das?“."""
    c = blatt(name, "Rechnung 2026-118")
    c.setFont("Helvetica-Bold", 13)
    c.drawString(50, 790, "Druckerei Nordlicht")
    c.setFont("Helvetica", 10)
    c.drawString(50, 772, "Musterweg 12 · 30000 Beispielstadt")
    c.drawString(50, 730, "Rechnung Nr. 2026-118 vom 29.11.2026")
    c.drawString(50, 700, "500 Visitenkarten, beidseitig")
    c.drawRightString(545, 700, "120,00 €")
    c.drawString(50, 684, "Umsatzsteuer 19 %")
    c.drawRightString(545, 684, "22,80 €")
    c.setFont("Helvetica-Bold", 10)
    c.drawString(50, 664, "Rechnungsbetrag")
    c.drawRightString(545, 664, "142,80 €")
    c.setFont("Helvetica", 10)
    c.drawString(50, 630, "Zahlbar bis 13.12.2026 ohne Abzug.")
    c.showPage()
    c.save()


def ohne_text(name: str) -> None:
    """Sieht aus wie ein Scan: nur Flächen, keine Textebene."""
    c = blatt(name, "Scan")
    c.setFillGray(0.85)
    c.rect(60, 500, 300, 250, fill=1, stroke=0)
    c.setFillGray(0.4)
    for i in range(8):
        c.rect(80, 710 - i * 24, 220, 6, fill=1, stroke=0)
    c.showPage()
    c.save()


def main() -> None:
    ZIEL.mkdir(parents=True, exist_ok=True)
    # IBANs des Beispielhaushalts (Prüfziffer 00, erfunden).
    gemeinschaft = "DE00 2505 0180 0000 1111 01"
    tom = "DE00 1203 0000 0000 2222 02"
    lena = "DE00 2504 0066 0000 3333 03"
    stadtkasse("stadtkasse-2026-12.pdf", gemeinschaft, 218437)
    # Derselbe Auszug noch einmal von der Bank geholt: andere Datei, gleicher Inhalt.
    stadtkasse("stadtkasse-2026-12-zweitschrift.pdf", gemeinschaft, 218437, zusatz="Zweitschrift vom 04.01.2027")
    # Neuer Kontostand passt nicht zu den Umsätzen (Abnahmefall 2, Gegenprobe).
    stadtkasse("stadtkasse-2026-12-abweichung.pdf", gemeinschaft, 218437, ende=100000)
    # Konto, das der Haushalt noch nicht kennt.
    stadtkasse("stadtkasse-unbekanntes-konto.pdf", "DE00 9999 0000 0000 7777 07", 50000)
    direktbank("direktbank-2026-12.pdf", tom, 61240)
    musterbank("musterbank-2026-12.pdf", lena, 104615)
    rechnung("rechnung-druckerei.pdf")
    ohne_text("scan-ohne-text.pdf")
    for datei in sorted(ZIEL.glob("*.pdf")):
        print(f"{datei.name}: {datei.stat().st_size} Bytes")


if __name__ == "__main__":
    main()
