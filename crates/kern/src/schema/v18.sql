-- Stand 18: S5 · Nebenkosten und KI-Aktionen (docs/PLAN-SCHRITT-3.md).
-- Beträge in ganzen Cent, Flächen in Hundertstel Quadratmeter (7250 = 72,50 m²) – alles ganzzahlig.

-- ── Kategorie-Herkunft „ki“ ────────────────────────────────────────────────────
-- Die Werteliste (CHECK) von `umsatz.kategorie_herkunft` kennt „ki“ noch nicht. SQLite kann eine
-- CHECK-Bedingung nicht ändern. Statt die ganze Tabelle `umsatz` neu aufzubauen (andere Pakete
-- hängen in v13–v17 vielleicht Spalten an, die ein fester Neuaufbau verlöre), wird nur diese eine
-- Spalte ersetzt: neue Spalte mit erweiterter Werteliste, Werte übernehmen, alte Spalte entfernen,
-- neue umbenennen. Die Spalte steckt in keinem Index, keinem Trigger und keiner Sicht; die
-- CHECK-Bedingung gehört nur zu ihr selbst – DROP COLUMN ist darum erlaubt. Fremdschlüssel sind
-- nicht betroffen (keine Tabelle verweist auf diese Spalte).
ALTER TABLE umsatz ADD COLUMN kategorie_herkunft_neu TEXT
    CHECK (kategorie_herkunft_neu IN ('hand', 'regel', 'automatik', 'uebernommen', 'vorschlag', 'ki'));
UPDATE umsatz SET kategorie_herkunft_neu = kategorie_herkunft;
ALTER TABLE umsatz DROP COLUMN kategorie_herkunft;
ALTER TABLE umsatz RENAME COLUMN kategorie_herkunft_neu TO kategorie_herkunft;
-- Was die KI bisher automatisch zugeordnet hat, stand als „automatik“ da (Nachweis in ki_entscheidung).
UPDATE umsatz SET kategorie_herkunft = 'ki'
 WHERE kategorie_herkunft = 'automatik'
   AND EXISTS (SELECT 1 FROM ki_entscheidung e
                WHERE e.aktion = 'kategorie' AND e.ausgang = 'automatisch'
                  AND e.bezug_art = 'umsatz' AND e.bezug_id = umsatz.id
                  AND e.wert = CAST(umsatz.kategorie_id AS TEXT));

-- ── Vorschläge der KI-Aktionen ────────────────────────────────────────────────
-- Je Aktion und Bezug höchstens ein Vorschlag. `daten` ist geprüftes JSON (Beträge in Cent, nur
-- Beträge, die wörtlich im Beleg stehen). Status: offen (als Rückfrage), angenommen, abgelehnt,
-- automatisch (lief nach der Schwelle von selbst), uebergeben (an einen anderen Bereich übergeben).
CREATE TABLE ki_vorschlag (
    id          INTEGER PRIMARY KEY,
    aktion      TEXT NOT NULL,
    bezug_art   TEXT NOT NULL,
    bezug_id    INTEGER NOT NULL,
    daten       TEXT NOT NULL,
    sicherheit  INTEGER NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('offen', 'angenommen', 'abgelehnt', 'automatisch', 'uebergeben')),
    auftrag_id  INTEGER REFERENCES ki_auftrag(id),
    tag         TEXT NOT NULL,
    UNIQUE (aktion, bezug_art, bezug_id)
);

-- ── Nebenkostenabrechnungen (für Mieter) ──────────────────────────────────────
CREATE TABLE nk_abrechnung (
    id                   INTEGER PRIMARY KEY,
    -- Wer abrechnet (Vermieter oder Hausverwaltung) und dessen Anschrift für den Einwand.
    vermieter            TEXT NOT NULL DEFAULT '',
    vermieter_anschrift  TEXT NOT NULL DEFAULT '',
    -- Kurz, welche Wohnung, z. B. „Wohnung 2. OG links“.
    objekt               TEXT NOT NULL DEFAULT '',
    zeitraum_von         TEXT,
    zeitraum_bis         TEXT,
    -- Tag, an dem die Abrechnung angekommen ist (für beide Fristen entscheidend).
    zugang               TEXT,
    -- Wohnfläche der Wohnung und Gesamtfläche des Hauses in Hundertstel m².
    flaeche_hundertstel        INTEGER CHECK (flaeche_hundertstel IS NULL OR flaeche_hundertstel > 0),
    gesamtflaeche_hundertstel  INTEGER CHECK (gesamtflaeche_hundertstel IS NULL OR gesamtflaeche_hundertstel > 0),
    -- Laut Abrechnung: Kostenanteil der Wohnung, geleistete Vorauszahlungen, Ergebnis.
    -- Ergebnis aus Sicht des Haushalts: positiv = Nachzahlung, negativ = Erstattung.
    kosten_cent          INTEGER,
    vorauszahlungen_cent INTEGER,
    ergebnis_cent        INTEGER,
    dokument_id          INTEGER UNIQUE REFERENCES dokument(id),
    -- Was aus dem Einwand wurde: erhoben (selbst verschickt) oder verzichtet. Dann keine Erinnerung mehr.
    einwand              TEXT CHECK (einwand IN ('erhoben', 'verzichtet')),
    einwand_am           TEXT,
    notiz                TEXT NOT NULL DEFAULT '',
    quelle               TEXT NOT NULL DEFAULT 'hand',
    erstellt             TEXT NOT NULL
);

CREATE TABLE nk_posten (
    id               INTEGER PRIMARY KEY,
    abrechnung_id    INTEGER NOT NULL REFERENCES nk_abrechnung(id),
    bezeichnung      TEXT NOT NULL,
    -- Kennung der Kostenart aus kern::nebenkosten::arten (z. B. „grundsteuer“, „verwaltung“); leer = unbekannt.
    art              TEXT NOT NULL DEFAULT '',
    -- programm (aus dem Text erkannt), hand, ki (automatisch von der KI), vorschlag (KI, unbestätigt).
    art_herkunft     TEXT NOT NULL DEFAULT 'programm' CHECK (art_herkunft IN ('programm', 'hand', 'ki', 'vorschlag')),
    -- Kosten des ganzen Hauses (falls angegeben) und Umlageschlüssel als Text.
    gesamt_cent      INTEGER,
    schluessel       TEXT NOT NULL DEFAULT '',
    -- Anteil der Wohnung laut Abrechnung.
    anteil_cent      INTEGER NOT NULL,
    sortierung       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX nk_posten_abrechnung ON nk_posten(abrechnung_id);
