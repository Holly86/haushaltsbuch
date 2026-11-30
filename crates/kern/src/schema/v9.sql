-- Stand 9: P2 Monatsabschluss (docs/PLAN-SCHRITT-2.md). Nur dieses Arbeitspaket ändert diese Datei.

-- Ein abgeschlossener Monat. Abgeschlossen wird der ganze Haushalt, Monat für Monat der Reihe nach.
-- Wird der Monat wieder geöffnet, bleibt die Zeile als Geschichte stehen (wieder_geoeffnet gesetzt);
-- ein erneuter Abschluss ist eine neue Zeile.
CREATE TABLE abschluss (
    id               INTEGER PRIMARY KEY,
    -- „2026-10“
    monat            TEXT NOT NULL,
    abgeschlossen    TEXT NOT NULL,
    quelle           TEXT NOT NULL CHECK (quelle IN ('hand', 'automatik', 'ki', 'system')),
    -- Liste der Punkte, die beim Abschluss noch offen waren (z. B. „Girokonto Lena ohne Nachweis“).
    bemerkung        TEXT NOT NULL DEFAULT '',
    -- Höchste Nummer in abschluss_nachtrag beim Abschluss: spätere Nachträge gelten als „seit Abschluss“.
    nachtrag_stand   INTEGER NOT NULL DEFAULT 0,
    wieder_geoeffnet TEXT,
    grund_oeffnen    TEXT
);
CREATE INDEX abschluss_monat ON abschluss(monat);

-- Stand jedes Kontos beim Abschluss. Ändert sich danach etwas im Monat, ist der Unterschied sichtbar.
CREATE TABLE abschluss_konto (
    abschluss_id   INTEGER NOT NULL REFERENCES abschluss(id),
    konto_id       INTEGER NOT NULL REFERENCES konto(id),
    anfang_cent    INTEGER NOT NULL,
    eingaenge_cent INTEGER NOT NULL,
    ausgaenge_cent INTEGER NOT NULL,
    ende_cent      INTEGER NOT NULL,
    nachweis_bis   TEXT,
    nachweis_cent  INTEGER,
    -- 'stimmt' oder 'ohne_nachweis' (nur mit ausdrücklicher Bestätigung)
    status         TEXT NOT NULL CHECK (status IN ('stimmt', 'ohne_nachweis')),
    PRIMARY KEY (abschluss_id, konto_id)
);

-- Nachträge: Buchungen in einem schon abgeschlossenen Monat, jede mit Begründung.
-- Kein Fremdschlüssel auf umsatz: Datum, Betrag und Text bleiben auch dann nachvollziehbar,
-- wenn der Umsatz später entfällt.
CREATE TABLE abschluss_nachtrag (
    id           INTEGER PRIMARY KEY,
    abschluss_id INTEGER NOT NULL REFERENCES abschluss(id),
    konto_id     INTEGER NOT NULL REFERENCES konto(id),
    umsatz_id    INTEGER,
    datum        TEXT NOT NULL,
    betrag_cent  INTEGER NOT NULL,
    text         TEXT NOT NULL,
    grund        TEXT NOT NULL,
    quelle       TEXT NOT NULL CHECK (quelle IN ('hand', 'automatik', 'ki', 'system')),
    erfasst      TEXT NOT NULL,
    -- 1, solange ein Nachtrag von Hand gerade gebucht wird (gibt das Buchen in diesem Monat frei).
    in_arbeit    INTEGER NOT NULL DEFAULT 0,
    -- Automatisch festgehaltene Nachträge (z. B. aus einem späten Kontoauszug) bestätigt jemand.
    geprueft     INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX abschluss_nachtrag_abschluss ON abschluss_nachtrag(abschluss_id, konto_id);

-- Belege zu Buchungen: ein Dokument aus dem Eingang oder der Vermerk „kein Beleg nötig“.
CREATE TABLE umsatz_beleg (
    umsatz_id   INTEGER NOT NULL REFERENCES umsatz(id),
    -- NULL = kein Beleg nötig (bewusst so vermerkt)
    dokument_id INTEGER REFERENCES dokument(id),
    vermerkt    TEXT NOT NULL,
    quelle      TEXT NOT NULL CHECK (quelle IN ('hand', 'automatik', 'ki', 'system'))
);
CREATE UNIQUE INDEX umsatz_beleg_eindeutig ON umsatz_beleg(umsatz_id, COALESCE(dokument_id, 0));
