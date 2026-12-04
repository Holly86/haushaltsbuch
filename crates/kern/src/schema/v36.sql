-- Stand 36: Schritt 8 · J · Steuer-Jahresabschluss (docs/ENTSCHEIDUNGEN.md).
--
-- Der Jahresabschluss ist eine geführte Prüfliste über vorhandene Daten (Steuermappe, Betriebe,
-- Bescheinigungen, Übergabe an WISO). Gespeichert wird nur, was das Programm nicht selbst sehen
-- kann: ein Haken von Hand („liegt vor“, „geprüft“, „abgegeben“, „nicht nötig“) und Bescheinigungen,
-- die jemand selbst oder auf Vorschlag der KI in die Liste aufgenommen hat. Keine Beträge.

-- Haken je Steuerjahr und Prüfpunkt. `wert`: erledigt (liegt vor / geprüft / abgegeben) oder
-- nicht_noetig (zählt nicht mit). Ohne Zeile gilt der Stand, den das Programm selbst erkennt.
CREATE TABLE jahresabschluss_haken (
    jahr        INTEGER NOT NULL,
    schluessel  TEXT NOT NULL,
    wert        TEXT NOT NULL CHECK (wert IN ('erledigt', 'nicht_noetig')),
    gesetzt     TEXT NOT NULL,
    PRIMARY KEY (jahr, schluessel)
);

-- Erwartete Bescheinigung, die nicht aus Verträgen, Planposten oder Konten folgt.
-- `quelle`: hand (selbst ergänzt) oder ki (Vorschlag der KI, von einem Menschen aufgenommen).
CREATE TABLE jahresabschluss_bescheinigung (
    id          INTEGER PRIMARY KEY,
    jahr        INTEGER NOT NULL,
    -- Ohne Fremdschlüssel: Eine erwartete Bescheinigung soll das Entfernen einer Person nicht
    -- verhindern. Gibt es die Person nicht mehr, gilt die Bescheinigung als „gemeinsam“.
    person_id   INTEGER,
    titel       TEXT NOT NULL,
    aussteller  TEXT NOT NULL DEFAULT '',
    grund       TEXT NOT NULL DEFAULT '',
    quelle      TEXT NOT NULL DEFAULT 'hand' CHECK (quelle IN ('hand', 'ki')),
    erstellt    TEXT NOT NULL
);
CREATE INDEX jahresabschluss_bescheinigung_jahr ON jahresabschluss_bescheinigung(jahr);
