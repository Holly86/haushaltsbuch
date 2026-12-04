-- Stand 34: Schritt 8 · E · Die KI arbeitet nach dem Einlesen selbstständig (docs/ENTSCHEIDUNGEN.md).
--
-- Neue Buchungen eines Einlesens (Kontoauszug, Export, Bankabruf, Ordner), die die KI noch einordnen
-- soll. `freigegeben` = 1: Der Mensch hat bei „nur fragen“ mit „Jetzt einordnen“ geantwortet.
-- Ein Lauf nimmt die Zeilen heraus, sobald er sie bearbeitet.
CREATE TABLE ki_nach_einlesen (
    umsatz_id   INTEGER PRIMARY KEY,
    freigegeben INTEGER NOT NULL DEFAULT 0 CHECK (freigegeben IN (0, 1))
);

-- Ergebnis jedes Laufs nach dem Einlesen (der letzte steht unter System › KI und Automatik).
-- Nur Zahlen, ein fertiger Satz und der Monat für den Sprung – keine Buchungstexte.
CREATE TABLE ki_nach_einlesen_lauf (
    id             INTEGER PRIMARY KEY,
    tag            TEXT NOT NULL,
    buchungen      INTEGER NOT NULL,
    ki_zuordnungen INTEGER NOT NULL DEFAULT 0,
    text           TEXT NOT NULL,
    ton            TEXT NOT NULL,
    monat          TEXT
);
