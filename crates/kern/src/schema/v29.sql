-- Stand 29: Schritt 7 · K KI-Kategorisierung und Fortschritt (docs/PLAN-SCHRITT-7.md).

-- ── Kategorie-Herkunft „haendler“ ─────────────────────────────────────────────
-- Eingebautes Händlerwissen (kategorien/haendler.rs) ordnet Kartenzahlungen, Lastschriften usw.
-- ohne KI zu. Es ist eine eigene Herkunft, damit eine spätere Regel des Menschen es ersetzen darf
-- (anders als eine erkannte Umbuchung, „automatik“). Wie in v18 wird nur diese eine Spalte ersetzt:
-- SQLite kann die Werteliste (CHECK) nicht ändern; die Spalte steckt in keinem Index, keinem
-- Trigger und keiner Sicht.
ALTER TABLE umsatz ADD COLUMN kategorie_herkunft_neu TEXT
    CHECK (kategorie_herkunft_neu IN ('hand', 'regel', 'automatik', 'uebernommen', 'vorschlag', 'ki', 'haendler'));
UPDATE umsatz SET kategorie_herkunft_neu = kategorie_herkunft;
ALTER TABLE umsatz DROP COLUMN kategorie_herkunft;
ALTER TABLE umsatz RENAME COLUMN kategorie_herkunft_neu TO kategorie_herkunft;

-- ── Von der KI angelegte Kategorien ───────────────────────────────────────────
-- 1 = die KI hat diese Unterkategorie angelegt, weil keine passte (höchstens 10 je Lauf).
-- Gekennzeichnet und zurücknehmbar; sonst eine Kategorie wie jede andere.
ALTER TABLE kategorie ADD COLUMN von_ki INTEGER NOT NULL DEFAULT 0;

-- ── Rückfragen der KI zu Gegenparteien ────────────────────────────────────────
-- War die KI unsicher, stellt sie eine Frage mit 2–4 Kategorien zur Wahl. Eine Antwort ordnet alle
-- Buchungen dieser Gegenpartei (gleiche Richtung) zu und legt eine Regel an.
-- `schluessel`: Richtung und Gegenpartei in Vergleichsform (ohne Ziffern), z. B. „ausgabe:max beispiel“.
-- `antworten`: JSON-Liste von Kategorie-Ids. Texte der KI stehen nur hier, in der verschlüsselten Datei.
CREATE TABLE ki_rueckfrage (
    id            INTEGER PRIMARY KEY,
    schluessel    TEXT NOT NULL,
    gegenpartei   TEXT NOT NULL,
    beispiel      TEXT NOT NULL DEFAULT '',
    frage         TEXT NOT NULL,
    antworten     TEXT NOT NULL DEFAULT '[]',
    status        TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'beantwortet', 'verworfen')),
    kategorie_id  INTEGER REFERENCES kategorie(id),
    auftrag_id    INTEGER REFERENCES ki_auftrag(id),
    tag           TEXT NOT NULL
);
CREATE INDEX ki_rueckfrage_schluessel ON ki_rueckfrage(schluessel, status);
