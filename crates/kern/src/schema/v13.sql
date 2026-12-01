-- Stand 13: Gemeinsame Grundlage für Schritt 3 (docs/PLAN-SCHRITT-3.md, AP0).

-- Welcher Betrag einer Buchung steuerlich wohin gehört: in die private Steuermappe einer Person
-- oder in die EÜR eines Betriebs. Derselbe Betrag (ganze Buchung oder ein Teil aus `umsatz_teil`)
-- zählt steuerlich genau einmal – das sichert der eindeutige Index (Abnahmefall 7).
CREATE TABLE steuer_zuordnung (
    id         INTEGER PRIMARY KEY,
    umsatz_id  INTEGER NOT NULL REFERENCES umsatz(id),
    -- NULL = die ganze Buchung, sonst ein Teil aus `umsatz_teil`.
    teil_id    INTEGER REFERENCES umsatz_teil(id),
    ziel       TEXT NOT NULL CHECK (ziel IN ('mappe', 'betrieb')),
    -- Bei 'mappe' die Person, bei 'betrieb' der Betrieb (Tabelle von S2).
    ziel_id    INTEGER NOT NULL,
    -- Steuerlich zählender Betrag (z. B. nur der Arbeitslohn einer Handwerkerrechnung, Abnahmefall 14).
    betrag_cent INTEGER NOT NULL,
    jahr       INTEGER NOT NULL,
    art        TEXT NOT NULL DEFAULT '',
    notiz      TEXT NOT NULL DEFAULT '',
    erstellt   TEXT NOT NULL
);
CREATE UNIQUE INDEX steuer_zuordnung_einmal ON steuer_zuordnung(umsatz_id, IFNULL(teil_id, 0));
CREATE INDEX steuer_zuordnung_ziel ON steuer_zuordnung(ziel, ziel_id, jahr);

-- Woher ein Dokument kam: von Hand (Ziehen, Dateiauswahl) oder aus einer Anbindung (z. B. Paperless).
ALTER TABLE dokument ADD COLUMN quelle TEXT NOT NULL DEFAULT 'datei';
