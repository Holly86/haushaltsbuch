-- Stand 27: U4 (Kleinigkeiten), siehe docs/PLAN-SCHRITT-5.md. Nur dieses Arbeitspaket ändert diese Datei.
--
-- Wirkung messen auch bei Sondertilgung, Ablösen und Umschulden eines Kredits: Was am Ende an Raten
-- wegfällt, steht im Tilgungsplan vorher und nachher. Beides wird beim Festhalten gerechnet und hier
-- gespeichert – was geplant war, bleibt so, auch wenn der Vertrag später angepasst wird.
-- Bisherige Einträge sind ein Wechsel (Zahlung je Termin vorher und geplant) wie bisher.

ALTER TABLE massnahme ADD COLUMN art TEXT NOT NULL DEFAULT 'wechsel'
    CHECK (art IN ('wechsel', 'sondertilgung', 'abloesen', 'umschulden'));

-- Nur Sondertilgung: zusätzlich getilgter Betrag.
ALTER TABLE massnahme ADD COLUMN sondertilgung_cent INTEGER
    CHECK (sondertilgung_cent IS NULL OR sondertilgung_cent > 0);

-- Nur Umschulden: neuer Sollzins in Tausendstel Prozent (3820 = 3,82 %).
ALTER TABLE massnahme ADD COLUMN zins_neu INTEGER
    CHECK (zins_neu IS NULL OR zins_neu >= 0);

-- Nur Umschulden: der neue Kredit, falls er als Vertrag angelegt ist. Seine Abbuchungen zählen beim
-- Prüfen, ob eine wegfallende Rate wirklich ausbleibt, mit.
ALTER TABLE massnahme ADD COLUMN folge_vertrag_id INTEGER REFERENCES vertrag(id) ON DELETE SET NULL;

-- Tilgungsplan vorher und nachher ab dem Stichtag (JSON, Beträge in Cent), beim Speichern gerechnet.
ALTER TABLE massnahme ADD COLUMN tilgung_vergleich TEXT;
