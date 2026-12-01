-- Stand 14: S1 · Private Steuermappe je Person und Jahr (docs/PLAN-SCHRITT-3.md).
-- Nur dieses Arbeitspaket ändert diese Datei.
--
-- Ein Fall ist alles, was in der Steuererklärung einer Person für ein Jahr zählen kann:
-- eine Handwerkerrechnung, eine Spende, eine Versicherungsbescheinigung …
-- Ob eine Buchung steuerlich zählt, steht NICHT hier, sondern in `steuer_zuordnung` (AP0);
-- der Fall verweist nur darauf. Fälle ohne Bankbewegung (Bescheinigung, bar, vor Beginn der
-- Aufzeichnungen) stehen nur hier.

CREATE TABLE steuer_fall (
    id            INTEGER PRIMARY KEY,
    person_id     INTEGER NOT NULL REFERENCES person(id),
    jahr          INTEGER NOT NULL,
    -- Kennung aus kern::steuermappe::arten (z. B. 'handwerker', 'spende').
    art           TEXT NOT NULL,
    -- NULL = noch nicht bekannt (Prüfpunkt „Datum fehlt“).
    datum         TEXT,
    aussteller    TEXT NOT NULL DEFAULT '',
    beschreibung  TEXT NOT NULL DEFAULT '',
    -- Steuerlich zählender Betrag in Cent, immer positiv. NULL = fehlt (z. B. Arbeitskosten
    -- einer Handwerkerrechnung) – dann wird nichts geschätzt.
    betrag_cent   INTEGER,
    -- Ganzer Rechnungsbetrag, wenn nur ein Teil zählt (Handwerker: 480 €, davon 180 € Arbeit).
    rechnung_cent INTEGER,
    -- 'offen' = wartet auf die Zahlung, 'bank' = Buchung zugeordnet (zuordnung_id),
    -- 'bar' = bar bezahlt, 'ohne' = ohne Bankbewegung (Bescheinigung, früher bezahlt).
    zahlung       TEXT NOT NULL DEFAULT 'offen' CHECK (zahlung IN ('offen', 'bank', 'bar', 'ohne')),
    -- Verweis auf `steuer_zuordnung` (ohne Fremdschlüssel: verschwindet die Buchung, löscht
    -- `buchungen::umsatz_entfernen` die Zuordnung; der Fall zeigt dann die Lücke).
    zuordnung_id  INTEGER,
    -- Beleg liegt auf Papier vor (statt als Dokument im Eingang).
    beleg_papier  INTEGER NOT NULL DEFAULT 0,
    -- Dokument aus dem Eingang, aus dem der Fall entstand (höchstens ein Fall je Dokument).
    dokument_id   INTEGER,
    quelle        TEXT NOT NULL DEFAULT 'hand' CHECK (quelle IN ('hand', 'automatik', 'ki', 'system')),
    erstellt      TEXT NOT NULL
);
CREATE INDEX steuer_fall_mappe ON steuer_fall(person_id, jahr);
CREATE UNIQUE INDEX steuer_fall_aus_dokument ON steuer_fall(dokument_id) WHERE dokument_id IS NOT NULL;

-- Belege eines Falls: Dokumente aus dem Eingang.
CREATE TABLE steuer_fall_beleg (
    fall_id     INTEGER NOT NULL REFERENCES steuer_fall(id),
    dokument_id INTEGER NOT NULL,
    PRIMARY KEY (fall_id, dokument_id)
);

-- Gemerkte Entscheidungen „nicht steuerlich“, damit derselbe Vorschlag nicht wiederkommt.
-- Schlüssel z. B. 'umsatz:17', 'teil:17:3', 'bescheinigung:2026:versicherung muster ag',
-- 'zahlung:<fall>:<umsatz>' (diese Zahlung gehört nicht zu diesem Fall).
CREATE TABLE steuer_entscheidung (
    schluessel TEXT PRIMARY KEY,
    erstellt   TEXT NOT NULL
);
