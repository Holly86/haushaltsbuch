-- Stand 34: Schritt 8 · S Auswertungen ausbauen – Schlagwörter (docs/ENTSCHEIDUNGEN.md).
--
-- Schlagwörter sind freie Merkzeichen quer zu den Kategorien („Urlaub 2026“, „Hochzeit“). Ein
-- Schlagwort hängt an einer ganzen Buchung (teil = 0) oder an einem Teil einer aufgeteilten
-- Buchung (teil = 1, 2, … in der Reihenfolge der Teile). Ein Schlagwort an der ganzen Buchung gilt
-- für alle ihre Teile. Beträge stehen hier nicht – gezählt wird über die Buchungen.
CREATE TABLE schlagwort (
    id       INTEGER PRIMARY KEY,
    name     TEXT NOT NULL UNIQUE COLLATE NOCASE,
    angelegt TEXT NOT NULL
);

CREATE TABLE umsatz_schlagwort (
    umsatz_id    INTEGER NOT NULL REFERENCES umsatz(id),
    teil         INTEGER NOT NULL DEFAULT 0 CHECK (teil >= 0),
    schlagwort_id INTEGER NOT NULL REFERENCES schlagwort(id),
    herkunft     TEXT NOT NULL DEFAULT 'hand' CHECK (herkunft IN ('hand', 'vorschlag', 'ki')),
    PRIMARY KEY (umsatz_id, teil, schlagwort_id)
);
CREATE INDEX umsatz_schlagwort_wort ON umsatz_schlagwort(schlagwort_id);

-- Wird eine Buchung gelöscht (z. B. ein Import zurückgenommen), gehen ihre Schlagwörter mit.
CREATE TRIGGER umsatz_schlagwort_weg AFTER DELETE ON umsatz
BEGIN
    DELETE FROM umsatz_schlagwort WHERE umsatz_id = OLD.id;
END;
