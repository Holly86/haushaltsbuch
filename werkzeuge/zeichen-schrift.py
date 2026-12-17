#!/usr/bin/env python3
"""Baut die kleine Zeichen-Schrift des Programms: app/src/stil/schriften/haushaltsbuch-zeichen.woff

Pfeile („→“, „←“) und Dreiecke („▸“, „▾“, „▴“) gehören nicht zu den mitgelieferten Teilmengen der
drei Schriften und kämen sonst aus der Schrift des Systems – auf jedem PC etwas anders. Diese
Schrift enthält nur diese fünf Zeichen, selbst gezeichnet aus Geraden (kantig wie die Linie
„Entwurf 2“), und steht in der Schriftfolge vorn. So sehen die Zeichen überall gleich aus, auch in
Texten, die fertig aus dem Kern kommen („Zu Oktober 2026 →“).

Aufruf (braucht fontTools):  python3 werkzeuge/zeichen-schrift.py
"""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

EINHEITEN = 1000
MITTE_Y = 350  # Höhe der Pfeil-Achse (etwa die halbe Höhe der Kleinbuchstaben … Ziffern)
STRICH = 84


def im_uhrzeigersinn(punkte):
    """TrueType erwartet Außenlinien im Uhrzeigersinn (y nach oben)."""
    flaeche = sum(x1 * y2 - x2 * y1 for (x1, y1), (x2, y2) in zip(punkte, punkte[1:] + punkte[:1]))
    return punkte if flaeche < 0 else punkte[::-1]


def strich(von, nach, breite=STRICH):
    """Ein gerader Strich als Viereck."""
    (x1, y1), (x2, y2) = von, nach
    laenge = ((x2 - x1) ** 2 + (y2 - y1) ** 2) ** 0.5
    nx, ny = -(y2 - y1) / laenge * breite / 2, (x2 - x1) / laenge * breite / 2
    return [(x1 + nx, y1 + ny), (x2 + nx, y2 + ny), (x2 - nx, y2 - ny), (x1 - nx, y1 - ny)]


def pfeil_rechts(breite):
    spitze = (breite - 90, MITTE_Y)
    arm = 240
    return [
        strich((90, MITTE_Y), (spitze[0] - STRICH * 0.5, MITTE_Y)),
        strich((spitze[0] - arm, MITTE_Y + arm), (spitze[0] + STRICH * 0.35, MITTE_Y - STRICH * 0.35)),
        strich((spitze[0] - arm, MITTE_Y - arm), (spitze[0] + STRICH * 0.35, MITTE_Y + STRICH * 0.35)),
    ]


def gespiegelt(umrisse, breite):
    return [[(breite - x, y) for x, y in u] for u in umrisse]


ZEICHEN = {
    # Name: (Unicode, Breite, Umrisse)
    "pfeil_rechts": (0x2192, 860, pfeil_rechts(860)),
    "pfeil_links": (0x2190, 860, gespiegelt(pfeil_rechts(860), 860)),
    "dreieck_rechts": (0x25B8, 620, [[(170, 110), (170, 590), (510, 350)]]),
    "dreieck_unten": (0x25BE, 700, [[(110, 520), (590, 520), (350, 180)]]),
    "dreieck_oben": (0x25B4, 700, [[(110, 180), (590, 180), (350, 520)]]),
}


def glyphe(umrisse):
    stift = TTGlyphPen(None)
    for u in umrisse:
        punkte = im_uhrzeigersinn([(round(x), round(y)) for x, y in u])
        stift.moveTo(punkte[0])
        for p in punkte[1:]:
            stift.lineTo(p)
        stift.closePath()
    return stift.glyph()


def bauen(ziel: Path) -> None:
    namen = [".notdef", *ZEICHEN]
    fb = FontBuilder(EINHEITEN, isTTF=True)
    fb.setupGlyphOrder(namen)
    fb.setupCharacterMap({code: name for name, (code, _, _) in ZEICHEN.items()})
    glyphen = {".notdef": TTGlyphPen(None).glyph()}
    glyphen.update({name: glyphe(umrisse) for name, (_, _, umrisse) in ZEICHEN.items()})
    fb.setupGlyf(glyphen)
    breiten = {".notdef": (500, 0)}
    breiten.update({name: (breite, 0) for name, (_, breite, _) in ZEICHEN.items()})
    fb.setupHorizontalMetrics(breiten)
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({"familyName": "Haushaltsbuch Zeichen", "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    fb.setupPost()
    # Fester Zeitstempel: Derselbe Aufruf ergibt dieselbe Datei.
    fb.font["head"].created = fb.font["head"].modified = 0
    fb.font.flavor = "woff"
    fb.save(ziel)


if __name__ == "__main__":
    datei = Path(__file__).resolve().parent.parent / "app/src/stil/schriften/haushaltsbuch-zeichen.woff"
    bauen(datei)
    print(f"geschrieben: {datei} ({datei.stat().st_size} Bytes)")
