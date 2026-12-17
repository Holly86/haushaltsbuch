-- Stand 45: Schritt 10 · B2b Befehlsleiste (docs/ENTSCHEIDUNGEN.md).
--
-- Jeder über die Befehlsleiste ausgeführte Befehl, der Daten ändert, hinterlässt eine Zeile mit
-- seinem Rückweg: genau die Angaben, die „Rückgängig“ braucht, um den Stand von vorher
-- herzustellen (z. B. die frühere Einstellung, die Nummer der angelegten Regel und die Buchungen,
-- deren Kategorie sie geändert hat). Navigations- und Anzeige-Befehle stehen hier nicht.
CREATE TABLE befehl_lauf (
    id        INTEGER PRIMARY KEY,
    -- Kennung aus `befehlsleiste::BEFEHLE`, z. B. 'regel_anlegen'.
    befehl    TEXT NOT NULL,
    -- Zeitpunkt (UTC).
    am        TEXT NOT NULL,
    -- Der Satz der Meldung, z. B. „Regel … angelegt.“
    text      TEXT NOT NULL,
    -- Rückweg als JSON (siehe `befehlsleiste::Rueckweg`).
    rueckweg  TEXT NOT NULL,
    -- 1, sobald „Rückgängig“ gewählt wurde – ein Lauf lässt sich nur einmal zurücknehmen.
    zurueck   INTEGER NOT NULL DEFAULT 0
);
