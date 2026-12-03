-- Stand 30: Schritt 7 · Paket A Auswertungen und Dashboard.
--
-- Gespeicherte Auswertungen: Titel und die Abfrage (JSON aus festem Vorrat: Kennzahl, Gruppe,
-- Zeitraum, Filter, Darstellung). Gerechnet wird bei jedem Anzeigen neu – gespeichert werden
-- keine Zahlen.
CREATE TABLE auswertung (
    id       INTEGER PRIMARY KEY,
    titel    TEXT NOT NULL,
    abfrage  TEXT NOT NULL,
    angelegt TEXT NOT NULL
);

-- Anordnung der Startseite: welche Kachel sichtbar ist, in welchem Bereich und an welcher Stelle.
-- Kennungen: feste Kacheln („auf_allen_konten“, „zu_erledigen“, „konten“ …) und „auswertung:<id>“.
-- Fehlt eine Zeile, gilt der Standard (sichtbar, an ihrem gewohnten Platz).
CREATE TABLE start_kachel (
    kennung     TEXT PRIMARY KEY,
    sichtbar    INTEGER NOT NULL DEFAULT 1,
    bereich     TEXT NOT NULL CHECK (bereich IN ('oben', 'haupt', 'seite')),
    reihenfolge INTEGER NOT NULL
);
