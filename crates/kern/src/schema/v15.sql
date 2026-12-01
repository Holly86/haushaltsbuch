-- Stand 15: S2 · Betriebe mit EÜR und Übergabe an WISO (docs/PLAN-SCHRITT-3.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Ein Betrieb gehört einer Person. Beliebig viele, alle gleich ausgestattet.
CREATE TABLE betrieb (
    id                INTEGER PRIMARY KEY,
    name              TEXT NOT NULL,
    person_id         INTEGER NOT NULL REFERENCES person(id),
    taetigkeit        TEXT NOT NULL DEFAULT '',
    steuernummer      TEXT NOT NULL DEFAULT '',
    -- Monat, in dem das Wirtschaftsjahr beginnt. 1 = Kalenderjahr.
    wj_beginn         INTEGER NOT NULL DEFAULT 1 CHECK (wj_beginn BETWEEN 1 AND 12),
    -- Geplante Entnahme: an diesem Tag jedes Monats auf dieses Konto des Haushalts. Leer = keine geplant.
    entnahme_konto_id INTEGER REFERENCES konto(id),
    entnahme_tag      INTEGER CHECK (entnahme_tag IS NULL OR entnahme_tag BETWEEN 1 AND 31),
    -- Rücklagentopf (Art „steuern“) für die Steuerrücklage dieses Betriebs.
    ruecklage_id      INTEGER REFERENCES ruecklage(id) ON DELETE SET NULL,
    -- Kreditvertrag des Betriebs: Sein Tilgungsplan trennt Zins und Tilgung einer Rate.
    kredit_vertrag_id INTEGER REFERENCES vertrag(id) ON DELETE SET NULL,
    aktiv             INTEGER NOT NULL DEFAULT 1
);

-- Umsatzsteuer-Status mit Wirksamkeitsdatum. Es gilt der jüngste Eintrag bis zum fraglichen Tag;
-- vor dem ersten Eintrag gilt „Kleinunternehmer“.
CREATE TABLE betrieb_ust (
    id         INTEGER PRIMARY KEY,
    betrieb_id INTEGER NOT NULL REFERENCES betrieb(id) ON DELETE CASCADE,
    ab         TEXT NOT NULL,
    status     TEXT NOT NULL CHECK (status IN ('kleinunternehmer', 'regel')),
    UNIQUE (betrieb_id, ab)
);

-- Konten, die zum Betrieb gehören (Betriebskonto, Kasse oder ein zugeordnetes anderes Konto).
-- Das erste (kleinste Sortierung) ist das Hauptkonto: Dort werden Kundenzahlungen erwartet.
CREATE TABLE betrieb_konto (
    konto_id   INTEGER PRIMARY KEY REFERENCES konto(id),
    betrieb_id INTEGER NOT NULL REFERENCES betrieb(id) ON DELETE CASCADE
);

-- Ausgangsrechnungen (Forderungen) und unbezahlte Eingangsrechnungen (Verbindlichkeiten).
-- In die EÜR kommt erst die Zahlung (Zufluss/Abfluss), nicht die Rechnung.
CREATE TABLE betrieb_rechnung (
    id             INTEGER PRIMARY KEY,
    betrieb_id     INTEGER NOT NULL REFERENCES betrieb(id) ON DELETE CASCADE,
    richtung       TEXT NOT NULL CHECK (richtung IN ('forderung', 'verbindlichkeit')),
    partner        TEXT NOT NULL,
    nummer         TEXT NOT NULL DEFAULT '',
    beschreibung   TEXT NOT NULL DEFAULT '',
    rechnungsdatum TEXT NOT NULL,
    leistungsdatum TEXT,
    faellig        TEXT NOT NULL,
    -- Abweichend erwarteter Zahlungstag („Kunde zahlt später“). Leer = Fälligkeit.
    erwartet       TEXT,
    -- Brutto, immer positiv.
    betrag_cent    INTEGER NOT NULL CHECK (betrag_cent > 0),
    ust_satz       INTEGER NOT NULL DEFAULT 0 CHECK (ust_satz IN (0, 7, 19)),
    -- Zeile der Anlage EÜR, in die die Zahlung gehört.
    zeile          TEXT NOT NULL DEFAULT '',
    status         TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'erledigt', 'aufgegeben')),
    dokument_id    INTEGER REFERENCES dokument(id),
    notiz          TEXT NOT NULL DEFAULT '',
    herkunft       TEXT NOT NULL DEFAULT 'hand'
);
CREATE INDEX betrieb_rechnung_betrieb ON betrieb_rechnung(betrieb_id, status);
-- Dasselbe Dokument erzeugt höchstens eine Rechnung.
CREATE UNIQUE INDEX betrieb_rechnung_dokument ON betrieb_rechnung(dokument_id) WHERE dokument_id IS NOT NULL;

-- Anlagevermögen mit linearer Abschreibung.
CREATE TABLE betrieb_anlage (
    id           INTEGER PRIMARY KEY,
    betrieb_id   INTEGER NOT NULL REFERENCES betrieb(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    angeschafft  TEXT NOT NULL,
    -- Anschaffungskosten: netto bei Regelbesteuerung, sonst brutto.
    kosten_cent  INTEGER NOT NULL CHECK (kosten_cent > 0),
    nutzungsjahre INTEGER NOT NULL DEFAULT 1 CHECK (nutzungsjahre BETWEEN 1 AND 50),
    -- Geringwertiges Wirtschaftsgut: im Jahr der Anschaffung ganz abgezogen.
    sofort       INTEGER NOT NULL DEFAULT 0,
    abgang       TEXT,
    dokument_id  INTEGER REFERENCES dokument(id),
    notiz        TEXT NOT NULL DEFAULT ''
);

-- Geplante oder festgesetzte Steuer eines Betriebs (trägt der Mensch ein).
CREATE TABLE betrieb_steuer (
    id           INTEGER PRIMARY KEY,
    betrieb_id   INTEGER NOT NULL REFERENCES betrieb(id) ON DELETE CASCADE,
    bezeichnung  TEXT NOT NULL,
    betrag_cent  INTEGER NOT NULL CHECK (betrag_cent > 0),
    faellig      TEXT NOT NULL,
    -- 1 = laut Bescheid festgesetzt, 0 = eigene Schätzung.
    festgesetzt  INTEGER NOT NULL DEFAULT 0,
    -- Die Buchung, mit der gezahlt wurde. Eine Buchung zahlt höchstens eine Steuer (Abnahmefall 16).
    umsatz_id    INTEGER UNIQUE REFERENCES umsatz(id),
    notiz        TEXT NOT NULL DEFAULT ''
);

-- Journal: jede Zeile, die für den Betrieb zählt. Mit Bankbewegung hängt sie an einer
-- steuerlichen Zuordnung (`steuer_zuordnung`, Ziel „betrieb“) – so zählt jeder Betrag genau einmal.
-- Ohne Bankbewegung (Kasse, bar) steht sie nur hier.
CREATE TABLE betrieb_posten (
    id             INTEGER PRIMARY KEY,
    betrieb_id     INTEGER NOT NULL REFERENCES betrieb(id) ON DELETE CASCADE,
    art            TEXT NOT NULL CHECK (art IN ('einnahme', 'ausgabe', 'einlage', 'entnahme', 'kreditrate', 'anschaffung', 'steuer')),
    zeile          TEXT NOT NULL DEFAULT '',
    text           TEXT NOT NULL DEFAULT '',
    partner        TEXT NOT NULL DEFAULT '',
    zahlungsdatum  TEXT NOT NULL,
    rechnungsdatum TEXT,
    leistungsdatum TEXT,
    -- Wirtschaftsjahr, in dem die Zeile zählt (Zahlungsjahr; beim Jahreswechsel-Prüffall entscheidet der Mensch).
    jahr           INTEGER NOT NULL,
    -- Brutto, immer positiv. Die Richtung ergibt sich aus der Art.
    betrag_cent    INTEGER NOT NULL CHECK (betrag_cent > 0),
    ust_satz       INTEGER NOT NULL DEFAULT 0 CHECK (ust_satz IN (0, 7, 19)),
    ust_cent       INTEGER NOT NULL DEFAULT 0,
    -- Bei einer Kreditrate: der Zinsanteil (Betriebsausgabe). Der Rest ist Tilgung.
    zins_cent      INTEGER NOT NULL DEFAULT 0,
    zahlweise      TEXT NOT NULL DEFAULT 'bank' CHECK (zahlweise IN ('bank', 'privat', 'bar')),
    zuordnung_id   INTEGER UNIQUE,
    rechnung_id    INTEGER REFERENCES betrieb_rechnung(id) ON DELETE SET NULL,
    dokument_id    INTEGER REFERENCES dokument(id),
    regelmaessig   INTEGER NOT NULL DEFAULT 0,
    -- '' = kein Prüffall, 'pruefen' = Zahlung nah am Jahreswechsel, 'entschieden' = Jahr vom Menschen bestätigt.
    jahreswechsel  TEXT NOT NULL DEFAULT '' CHECK (jahreswechsel IN ('', 'pruefen', 'entschieden')),
    notiz          TEXT NOT NULL DEFAULT '',
    herkunft       TEXT NOT NULL DEFAULT 'hand'
);
CREATE INDEX betrieb_posten_jahr ON betrieb_posten(betrieb_id, jahr);
CREATE INDEX betrieb_posten_rechnung ON betrieb_posten(rechnung_id);

-- Übergabe an WISO: Status je Posten des Pakets (offen fehlt hier einfach).
CREATE TABLE uebergabe_status (
    jahr        INTEGER NOT NULL,
    -- z. B. 'betrieb:1:zeile:telekommunikation'
    schluessel  TEXT NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('in_wiso', 'abgeglichen')),
    -- Betrag, für den der Status gesetzt wurde. Ändert sich der Posten, gilt er wieder als offen.
    betrag_cent INTEGER NOT NULL,
    gesetzt     TEXT NOT NULL,
    PRIMARY KEY (jahr, schluessel)
);

-- Bestätigter Jahresstand: Fassung mit Prüfsumme über den Inhalt. Nachträge ergeben eine neue Fassung.
CREATE TABLE uebergabe_fassung (
    id         INTEGER PRIMARY KEY,
    jahr       INTEGER NOT NULL,
    nummer     INTEGER NOT NULL,
    bestaetigt TEXT NOT NULL,
    pruefsumme TEXT NOT NULL,
    -- Die Posten der Fassung als JSON: [{"schluessel": …, "text": …, "cent": …}, …]
    inhalt     TEXT NOT NULL,
    UNIQUE (jahr, nummer)
);
