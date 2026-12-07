-- Stand 37: Schritt 9 · G · Erstattungen und Rücksendungen dem Kauf zuordnen (docs/ENTSCHEIDUNGEN.md).
--
-- Eine Gutschrift (Rücksendung, Teilerstattung, Kulanz, Rückbuchung) lässt sich mit der Ausgabe
-- verbinden, zu der sie gehört. Danach zählt sie mit ihrem Betrag in der Kategorie der Ausgabe
-- (bzw. eines Teils einer aufgeteilten Ausgabe) und im Monat der Gutschrift – nicht als Einnahme.
-- Eine Gutschrift gehört zu höchstens einer Ausgabe; eine Ausgabe kann mehrere Gutschriften haben.

CREATE TABLE erstattung (
    id                   INTEGER PRIMARY KEY,
    gutschrift_umsatz_id INTEGER NOT NULL UNIQUE REFERENCES umsatz(id),
    ausgabe_umsatz_id    INTEGER NOT NULL REFERENCES umsatz(id),
    -- Teil einer aufgeteilten Ausgabe. Ohne Fremdschlüssel: Neues Aufteilen schreibt die Teile neu;
    -- gibt es den Teil nicht mehr, gilt der größte Teil (siehe Sicht unten).
    ausgabe_teil_id      INTEGER,
    -- automatisch (eindeutiges Paar beim Einlesen), vorschlag_bestaetigt („Zu erledigen“), von_hand.
    herkunft             TEXT NOT NULL CHECK (herkunft IN ('automatisch', 'vorschlag_bestaetigt', 'von_hand')),
    angelegt             TEXT NOT NULL,
    -- Besitz: Hat diese Gutschrift den Kauf als „zurückgegeben“ vermerkt? Dann steht hier, was vorher
    -- galt, damit „Lösen“ es wiederherstellt.
    besitz_vermerkt      INTEGER NOT NULL DEFAULT 0,
    rueckgabe_vorher     TEXT
);
CREATE INDEX erstattung_ausgabe ON erstattung(ausgabe_umsatz_id);

-- Abgelehnte Vorschläge: Dieses Paar (oder mit leerer Ausgabe: diese Gutschrift überhaupt) wird
-- nicht wieder vorgeschlagen und nicht automatisch verbunden.
CREATE TABLE erstattung_abgelehnt (
    gutschrift_umsatz_id INTEGER NOT NULL,
    ausgabe_umsatz_id    INTEGER,
    angelegt             TEXT NOT NULL
);
CREATE UNIQUE INDEX erstattung_abgelehnt_einmal
    ON erstattung_abgelehnt(gutschrift_umsatz_id, IFNULL(ausgabe_umsatz_id, 0));

-- Die eine Stelle, an der feststeht, wie eine verbundene Gutschrift zählt: Kategorie, Person und
-- Konto der Ausgabe (bzw. des Teils), Tag der Gutschrift. Summen in Rust (kategorien::summen) und
-- in SQL (Budgets) lesen beide hier. Nicht mehr wirksam ist eine Verbindung, wenn eine Seite
-- inzwischen eine Umbuchung ist, die Gutschrift aufgeteilt wurde oder der Eingang einer offenen Erstattung unter Verträge
-- zugeordnet wurde (eine Gutschrift wird nie doppelt verwendet).
CREATE VIEW erstattung_wirkung AS
SELECT e.gutschrift_umsatz_id AS umsatz_id,
       e.ausgabe_umsatz_id,
       a.datum              AS ausgabe_datum,
       a.konto_id           AS ausgabe_konto_id,
       t.id                 AS teil_id,
       CASE WHEN t.id IS NULL THEN a.kategorie_id ELSE t.kategorie_id END AS kategorie_id,
       t.person_id          AS teil_person_id,
       e.herkunft
FROM erstattung e
JOIN umsatz g ON g.id = e.gutschrift_umsatz_id
JOIN umsatz a ON a.id = e.ausgabe_umsatz_id
LEFT JOIN umsatz_teil t ON t.id = COALESCE(
    (SELECT x.id FROM umsatz_teil x WHERE x.id = e.ausgabe_teil_id AND x.umsatz_id = a.id),
    (SELECT x.id FROM umsatz_teil x WHERE x.umsatz_id = a.id
      ORDER BY abs(x.betrag_cent) DESC, x.sortierung, x.id LIMIT 1))
WHERE g.gegenbuchung_id IS NULL
  AND NOT EXISTS (SELECT 1 FROM umsatz_teil x WHERE x.umsatz_id = g.id)
  AND a.gegenbuchung_id IS NULL
  AND NOT EXISTS (SELECT 1 FROM forderung_eingang f
                  WHERE f.umsatz_id = e.gutschrift_umsatz_id AND f.forderung_id IS NOT NULL);
