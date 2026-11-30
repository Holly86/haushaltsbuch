#!/usr/bin/env python3
"""Erzeugt die erfundenen Test-PDFs für Besitz (P4): Kassenbons, Rechnung, Garantieschein.

Aufruf:  python3 werkzeuge/testdaten/besitz_pdfs.py
Ziel:    crates/kern/tests/daten/besitz/

Alle Händler, Artikel, Nummern und Beträge sind erfunden. Drei Bauarten:
  kassenbon-sofa         – schmaler Kassenbon eines Möbelhauses, Beträge rechtsbündig, Summe, girocard
  rechnung-kopfhoerer    – Rechnung eines Versandhändlers als Tabelle (Menge, Artikel, Preis),
                           Bestellnummer, Lieferdatum, Gesamtbetrag, Widerrufsbelehrung auf Seite 2
  kassenbon-markt        – Supermarktbon mit vielen kleinen Posten (kein Gegenstand, Rückfrage)
  garantieschein-sofa    – Garantieschein des Herstellers zum Sofa mit Seriennummer und 5 Jahren
Beträge stehen hier in Cent (ganze Zahlen), nie als Kommazahl.
"""
from pathlib import Path

from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas

ZIEL = Path(__file__).resolve().parents[2] / "crates" / "kern" / "tests" / "daten" / "besitz"
BREITE, HOEHE = A4


def geld(cent: int) -> str:
    """12345 -> '123,45'."""
    vorzeichen = "-" if cent < 0 else ""
    cent = abs(cent)
    euro = f"{cent // 100:,}".replace(",", ".")
    return f"{vorzeichen}{euro},{cent % 100:02d}"


def blatt(name: str, titel: str, groesse=A4) -> canvas.Canvas:
    c = canvas.Canvas(str(ZIEL / name), pagesize=groesse, invariant=1)
    c.setTitle(titel)
    c.setAuthor("Erfundene Testdaten")
    return c


def kassenbon_sofa() -> None:
    """Schmaler Bon (80 mm), Händler oben mittig, Posten mit Betrag rechts."""
    breite, hoehe = 227, 520
    c = blatt("kassenbon-sofa.pdf", "Kassenbon", (breite, hoehe))
    y = hoehe - 30
    c.setFont("Helvetica-Bold", 11)
    c.drawCentredString(breite / 2, y, "Wohnwelt Beispiel")
    c.setFont("Helvetica", 8)
    y -= 13
    c.drawCentredString(breite / 2, y, "Lagerstraße 7 · 30000 Beispielstadt")
    y -= 11
    c.drawCentredString(breite / 2, y, "www.wohnwelt-beispiel.invalid")
    y -= 22
    c.setFont("Helvetica-Bold", 9)
    c.drawString(14, y, "Kassenbon")
    c.setFont("Helvetica", 8)
    c.drawRightString(breite - 14, y, "Bon 4471")
    y -= 13
    c.drawString(14, y, "Datum: 26.11.2026   15:42")
    y -= 22
    for text, cent in [("Sofa Fjord Ecke, Cord grün", 89900)]:
        c.drawString(14, y, text)
        c.drawRightString(breite - 14, y, geld(cent) + " €")
        y -= 12
    c.drawString(14, y, "Serien-Nr.: FJ-26-55120")
    y -= 18
    c.line(14, y + 8, breite - 14, y + 8)
    c.setFont("Helvetica-Bold", 10)
    c.drawString(14, y - 4, "SUMME EUR")
    c.drawRightString(breite - 14, y - 4, geld(89900))
    c.setFont("Helvetica", 8)
    y -= 22
    c.drawString(14, y, "girocard")
    c.drawRightString(breite - 14, y, geld(89900))
    y -= 12
    c.drawString(14, y, "MwSt 19 % enthalten")
    c.drawRightString(breite - 14, y, geld(14354))
    y -= 22
    c.drawCentredString(breite / 2, y, "Vielen Dank für Ihren Einkauf!")
    c.showPage()
    c.save()


def rechnung_kopfhoerer() -> None:
    """A4-Rechnung eines Versandhändlers mit Tabelle; zweite Seite Widerrufsbelehrung."""
    c = blatt("rechnung-kopfhoerer.pdf", "Rechnung KW-77812")
    c.setFont("Helvetica-Bold", 14)
    c.drawString(50, 790, "Klangwerk Versand GmbH")
    c.setFont("Helvetica", 8)
    c.drawString(50, 776, "Klangwerk Versand GmbH | Postfach 12 | 20000 Hafenstadt")
    c.setFont("Helvetica", 10)
    c.drawString(50, 740, "Tom Beispiel")
    c.drawString(50, 727, "Musterweg 1")
    c.drawString(50, 714, "30000 Beispielstadt")
    c.drawString(350, 740, "Rechnung Nr. KW-77812")
    c.drawString(350, 727, "Rechnungsdatum 08.11.2026")
    c.drawString(350, 714, "Bestellnummer 4471-22")
    c.drawString(350, 701, "Lieferdatum 24.11.2026")
    y = 650
    c.setFont("Helvetica-Bold", 9)
    c.drawString(50, y, "Menge")
    c.drawString(100, y, "Artikel")
    c.drawRightString(545, y, "Betrag EUR")
    c.line(50, y - 4, 545, y - 4)
    c.setFont("Helvetica", 9)
    for menge, text, cent in [
        (1, "Kopfhörer Funk Modell Ruhe, schwarz", 16900),
        (2, "Ersatzpolster Ruhe", 928),
    ]:
        y -= 18
        c.drawString(50, y, f"{menge} x")
        c.drawString(100, y, text)
        c.drawRightString(545, y, geld(cent))
    y -= 26
    c.drawString(350, y, "Versand")
    c.drawRightString(545, y, geld(0))
    y -= 14
    c.drawString(350, y, "enthaltene USt 19 %")
    c.drawRightString(545, y, geld(2847))
    y -= 16
    c.setFont("Helvetica-Bold", 10)
    c.drawString(350, y, "Gesamtbetrag")
    c.drawRightString(545, y, geld(17828))
    c.setFont("Helvetica", 9)
    y -= 30
    c.drawString(50, y, "Bezahlt per Kreditkarte am 08.11.2026. Vielen Dank für Ihre Bestellung.")
    c.showPage()
    c.setFont("Helvetica-Bold", 11)
    c.drawString(50, 790, "Widerrufsbelehrung")
    c.setFont("Helvetica", 9)
    c.drawString(50, 770, "Sie können Ihre Bestellung binnen 14 Tagen ab Erhalt der Ware ohne Angabe von Gründen widerrufen.")
    c.showPage()
    c.save()


def kassenbon_markt() -> None:
    """Supermarktbon: viele ähnliche Posten, kein Hauptartikel, Barzahlung."""
    breite, hoehe = 227, 520
    c = blatt("kassenbon-markt.pdf", "Kassenbon", (breite, hoehe))
    y = hoehe - 30
    c.setFont("Helvetica-Bold", 11)
    c.drawCentredString(breite / 2, y, "Frischmarkt Nordstadt")
    c.setFont("Helvetica", 8)
    y -= 24
    c.drawString(14, y, "12.11.26  18:03   Kasse 2")
    y -= 18
    for text, cent in [
        ("Kaffee Bohne 1 kg", 1499),
        ("Olivenöl 0,75 l", 899),
        ("Käse am Stück", 1129),
        ("Waschmittel", 1349),
    ]:
        c.drawString(14, y, text)
        c.drawRightString(breite - 14, y, geld(cent) + " A")
        y -= 12
    y -= 6
    c.setFont("Helvetica-Bold", 10)
    c.drawString(14, y, "SUMME")
    c.drawRightString(breite - 14, y, geld(4876))
    c.setFont("Helvetica", 8)
    y -= 14
    c.drawString(14, y, "Bar")
    c.drawRightString(breite - 14, y, geld(5000))
    y -= 12
    c.drawString(14, y, "Rückgeld")
    c.drawRightString(breite - 14, y, geld(124))
    c.showPage()
    c.save()


def garantieschein_sofa() -> None:
    c = blatt("garantieschein-sofa.pdf", "Garantieschein")
    c.setFont("Helvetica-Bold", 13)
    c.drawString(50, 790, "Polster Fjord Werke (erfunden)")
    c.setFont("Helvetica", 9)
    c.drawString(50, 776, "Werkstraße 3 · 40000 Fabrikstadt")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(50, 730, "Garantieschein")
    c.setFont("Helvetica", 11)
    c.drawString(50, 700, "Sofa Fjord Ecke")
    c.drawString(50, 684, "Seriennummer FJ-26-55120")
    c.drawString(50, 668, "Kaufdatum 26.11.2026")
    c.drawString(50, 652, "5 Jahre Herstellergarantie auf Gestell und Federkern")
    c.setFont("Helvetica", 9)
    c.drawString(50, 620, "Bitte zusammen mit dem Kassenbon aufbewahren.")
    c.showPage()
    c.save()


def main() -> None:
    ZIEL.mkdir(parents=True, exist_ok=True)
    kassenbon_sofa()
    rechnung_kopfhoerer()
    kassenbon_markt()
    garantieschein_sofa()
    print(f"Geschrieben nach {ZIEL}")


if __name__ == "__main__":
    main()
