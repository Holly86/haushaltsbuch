-- Stand 7: AP5 · Monatsplan und Liquidität (docs/PLAN-SCHRITT-1.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Ein Planposten ist eine erwartete Zahlung: Gehalt, Miete, Budget, Umbuchung zwischen eigenen Konten.
CREATE TABLE planposten (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL,
    konto_id        INTEGER NOT NULL REFERENCES konto(id),
    -- Nur bei Umbuchungen: das Konto, auf dem das Geld ankommt.
    gegenkonto_id   INTEGER REFERENCES konto(id),
    kategorie_id    INTEGER REFERENCES kategorie(id),
    richtung        TEXT NOT NULL CHECK (richtung IN ('einnahme', 'ausgabe', 'umbuchung')),
    -- fest = ein Termin mit Betrag; budget = Monatsbetrag für variable Ausgaben einer Kategorie.
    art             TEXT NOT NULL DEFAULT 'fest' CHECK (art IN ('fest', 'budget')),
    betrag_cent     INTEGER NOT NULL CHECK (betrag_cent >= 0),
    rhythmus        TEXT NOT NULL CHECK (rhythmus IN ('monatlich', 'vierteljaehrlich', 'halbjaehrlich', 'jaehrlich', 'einmalig')),
    -- 31 heißt: letzter Tag des Monats.
    faelligkeitstag INTEGER NOT NULL CHECK (faelligkeitstag BETWEEN 1 AND 31),
    ab              TEXT NOT NULL,
    bis             TEXT,
    -- Gehalt: zählt in der Vorschau „mit Sicherheit“ nur mit dem eingestellten Anteil.
    gehalt          INTEGER NOT NULL DEFAULT 0,
    person_id       INTEGER REFERENCES person(id),
    -- Woran die Zahlung erkannt wird (Teil von Gegenpartei oder Verwendungszweck). Leer = nur Betrag und Datum.
    suchtext        TEXT NOT NULL DEFAULT '',
    herkunft        TEXT NOT NULL DEFAULT 'hand' CHECK (herkunft IN ('hand', 'engpass', 'beispiel'))
);

-- Betragsänderung ab einem Datum: gilt für alle Termine ab diesem Tag.
CREATE TABLE planposten_betrag (
    id            INTEGER PRIMARY KEY,
    planposten_id INTEGER NOT NULL REFERENCES planposten(id) ON DELETE CASCADE,
    ab            TEXT NOT NULL,
    betrag_cent   INTEGER NOT NULL CHECK (betrag_cent >= 0),
    UNIQUE (planposten_id, ab)
);

-- Ausnahme für genau einen Monat (JJJJ-MM): anderer Betrag, anderer Tag oder entfällt.
-- Die Folgemonate bleiben, wie sie sind.
CREATE TABLE planposten_ausnahme (
    id            INTEGER PRIMARY KEY,
    planposten_id INTEGER NOT NULL REFERENCES planposten(id) ON DELETE CASCADE,
    monat         TEXT NOT NULL,
    entfaellt     INTEGER NOT NULL DEFAULT 0,
    betrag_cent   INTEGER CHECK (betrag_cent IS NULL OR betrag_cent >= 0),
    datum         TEXT,
    UNIQUE (planposten_id, monat)
);

-- Plan ↔ Ist: welche Buchung welchen Termin (Posten + Monat) erfüllt.
-- Eine Buchung steht höchstens einmal hier – sie erfüllt nichts doppelt.
-- planposten_id leer + von_hand = von Hand gelöst; die Automatik ordnet sie nicht wieder zu.
CREATE TABLE plan_erfuellung (
    id            INTEGER PRIMARY KEY,
    umsatz_id     INTEGER NOT NULL UNIQUE REFERENCES umsatz(id) ON DELETE CASCADE,
    planposten_id INTEGER REFERENCES planposten(id) ON DELETE CASCADE,
    monat         TEXT,
    -- Bei Umbuchungen hat jeder Termin zwei Seiten: Abgang (quelle) und Zugang (ziel).
    seite         TEXT NOT NULL DEFAULT 'quelle' CHECK (seite IN ('quelle', 'ziel')),
    -- 1 = der Termin ist damit erledigt, auch wenn der Betrag etwas abweicht.
    abschliessend INTEGER NOT NULL DEFAULT 0,
    von_hand      INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX plan_erfuellung_posten ON plan_erfuellung(planposten_id, monat);

-- Umbuchungsvorschlag zu einer Engpass-Aufgabe (Schlüssel der Aufgabe).
CREATE TABLE plan_vorschlag (
    schluessel      TEXT PRIMARY KEY,
    quelle_konto_id INTEGER NOT NULL REFERENCES konto(id),
    ziel_konto_id   INTEGER NOT NULL REFERENCES konto(id),
    betrag_cent     INTEGER NOT NULL,
    datum           TEXT NOT NULL
);
