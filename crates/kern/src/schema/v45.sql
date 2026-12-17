-- Stand 45: Schritt 10 · B2a Budget ändern mit „Rückgängig“ (docs/ENTSCHEIDUNGEN.md).

-- Jede Änderung eines Budgets über „Budget festlegen“ oder die Budgetlinie ist ein Vorgang, der
-- sich zurücknehmen lässt. Gemerkt wird, was vorher galt – nicht nur der neue Betrag.
CREATE TABLE budget_vorgang (
    id              INTEGER PRIMARY KEY,
    planposten_id   INTEGER NOT NULL,
    -- Monat, ab dem der neue Betrag gilt (JJJJ-MM).
    monat           TEXT NOT NULL,
    zeit            TEXT NOT NULL,
    neu_cent        INTEGER NOT NULL CHECK (neu_cent >= 0),
    -- 1 = Das Budget gab es vorher nicht; Zurücknehmen entfernt es wieder.
    angelegt        INTEGER NOT NULL DEFAULT 0,
    -- Was vorher galt, als JSON: die Betragsänderung zum Monatsersten (falls es eine gab) und
    -- die Ausnahme dieses Monats (falls es eine gab).
    vorher          TEXT NOT NULL,
    zurueckgenommen INTEGER NOT NULL DEFAULT 0
);
