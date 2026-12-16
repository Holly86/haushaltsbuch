-- Stand 43: Schritt 10 · I KI im Hintergrund und Prompt-Bibliothek
-- (docs/PLAN-SCHRITT-10.md, docs/ENTSCHEIDUNGEN.md).

-- Welche Anweisung (Prompt) an die KI ging: Name und Version, z. B. „erklaeren v2“.
-- Leer bei älteren Zeilen und bei Aufträgen, die nicht gesendet wurden.
ALTER TABLE ki_auftrag ADD COLUMN prompt TEXT NOT NULL DEFAULT '';

-- Funde der Hintergrund-Analyse („Aufgefallen“ auf dem Start). Ein Fund hat einen stabilen
-- Schlüssel; derselbe Fund behält über mehrere Läufe seinen Status.
CREATE TABLE analyse_fund (
    schluessel   TEXT PRIMARY KEY,
    -- 'ausreisser.buchung', 'ausreisser.monat', 'trend', 'preis', 'frist', 'prognose.energie',
    -- 'prognose.bereich' oder 'prognose.stand'.
    art          TEXT NOT NULL,
    -- Gewicht aus dem letzten Lauf (höher = wichtiger), schon um Rückmeldungen gesenkt.
    gewicht      INTEGER NOT NULL DEFAULT 0,
    -- Der Fund als JSON (fester Titel und Text, Kennzahl mit Rechenweg, Zahlen, Sprungziel) –
    -- Stand des letzten Laufs, in dem er gefunden wurde.
    daten        TEXT NOT NULL,
    -- 1 = im letzten Lauf gefunden. Was nicht mehr auffällt, bleibt mit 0 stehen (für den Status).
    aktuell      INTEGER NOT NULL DEFAULT 1,
    status       TEXT NOT NULL DEFAULT 'neu'
                 CHECK (status IN ('neu', 'gesehen', 'spaeter', 'nicht_interessant')),
    -- Nur bei 'spaeter': Ab diesem Tag steht der Fund wieder da.
    spaeter_bis  TEXT,
    -- Tag der Rückmeldung „nicht interessant“ (für die Gewichtung der Art).
    abgelehnt_am TEXT,
    -- Titel und Text der KI (geprüft); NULL = fester Text. Dazu die Zahlenzeile, aus der sie
    -- entstanden – passt sie nicht mehr, gilt wieder der feste Text.
    ki_titel     TEXT,
    ki_text      TEXT,
    ki_zahlen    TEXT,
    -- Platz in der Reihenfolge der KI (1 = zuerst); NULL = nach Gewicht.
    ki_platz     INTEGER,
    -- Schlüssel des Fundes, unter dem dieser zusammengefasst ist; NULL = steht für sich.
    ki_gruppe    TEXT,
    erstmals     TEXT NOT NULL,
    zuletzt      TEXT NOT NULL
);

-- Der letzte Lauf der Analyse (höchstens eine Zeile, id = 1).
CREATE TABLE analyse_lauf (
    id           INTEGER PRIMARY KEY CHECK (id = 1),
    tag          TEXT NOT NULL,
    zeit         TEXT NOT NULL,
    -- Kennung des Datenstands beim Lauf (Anzahl und höchste Nummer der Buchungen).
    daten_stand  TEXT NOT NULL,
    -- 'ki' oder 'baustein': Woher Reihenfolge und Texte stammen.
    quelle       TEXT NOT NULL DEFAULT 'baustein' CHECK (quelle IN ('ki', 'baustein')),
    -- Satz zur Herkunft (z. B. warum die festen Texte stehen).
    hinweis      TEXT NOT NULL DEFAULT '',
    -- Themenvorschläge als JSON (Frage und geprüfte Abfrage).
    themen       TEXT NOT NULL DEFAULT '[]'
);
