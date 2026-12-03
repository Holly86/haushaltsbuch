-- Stand 31: Schritt 7 · V Vertragsvorschläge (docs/PLAN-SCHRITT-7.md).
--
-- Einordnung der Vorschläge aus Buchungen je Gegenpartei (`herkunft` wie im Schlüssel der Aufgabe,
-- z. B. „n:hausverwaltung beispiel“ oder „g:de00zzz…|m-1“). Der Zustand eines Vorschlags bleibt
-- seine Aufgabe; hier steht nur, was dazukommt:
-- - `zeigen` = 1: Der Mensch will ihn sehen, obwohl er nach Regel oder KI „kein Vertrag“ ist.
-- - `ki_*`: Einordnung durch die KI (Art, Name, Gruppe, Hinweis zu Laufzeit/Kündigung nur als
--   Hinweis, „kein Vertrag“). Beträge und Daten kommen nie von der KI.
CREATE TABLE vorschlag_einordnung (
    herkunft       TEXT PRIMARY KEY,
    zeigen         INTEGER NOT NULL DEFAULT 0,
    ki_tag         TEXT,
    ki_vertrag     INTEGER,
    ki_gruppe      TEXT,
    ki_art         TEXT,
    ki_anbieter    TEXT,
    ki_name        TEXT,
    ki_hinweis     TEXT,
    ki_grund       TEXT,
    ki_sicherheit  INTEGER,
    auftrag_id     INTEGER REFERENCES ki_auftrag(id)
);
