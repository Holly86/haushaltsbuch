-- Stand 11: P4 Besitz und Energie (docs/PLAN-SCHRITT-2.md).
-- Beträge in ganzen Cent. Preise je Einheit (Strom, Gas, Wasser) in Hundertstel Cent,
-- Zählerstände in Tausendstel der Einheit – so bleibt alles ganzzahlig.

-- Ein gekaufter Gegenstand mit seinen Fristen (Widerruf, Gewährleistung, Garantie).
CREATE TABLE kauf (
    id              INTEGER PRIMARY KEY,
    -- Was gekauft wurde, z. B. „Sofa Lindholm“.
    name            TEXT NOT NULL,
    haendler        TEXT NOT NULL DEFAULT '',
    kaufdatum       TEXT NOT NULL,
    -- Übergabe der Ware; fehlt sie, gilt das Kaufdatum. Ab hier laufen Widerruf und Gewährleistung.
    lieferdatum     TEXT,
    -- Gesamtpreis; NULL = noch unbekannt.
    preis_cent      INTEGER,
    online          INTEGER NOT NULL DEFAULT 0,
    nutzung         TEXT NOT NULL DEFAULT 'privat' CHECK (nutzung IN ('privat', 'betrieb')),
    seriennummer    TEXT NOT NULL DEFAULT '',
    -- Herstellergarantie in Monaten ab Kaufdatum; NULL = keine oder unbekannt.
    garantie_monate INTEGER,
    notiz           TEXT NOT NULL DEFAULT '',
    -- wartet: Zahlung noch nicht gefunden · verknuepft: umsatz_id zeigt auf sie ·
    -- bar: bar bezahlt, ohne Buchung · keine: ohne Zahlung (Geschenk, schon bezahlt …)
    zahlung         TEXT NOT NULL DEFAULT 'wartet' CHECK (zahlung IN ('wartet', 'verknuepft', 'bar', 'keine')),
    umsatz_id       INTEGER REFERENCES umsatz(id),
    -- Wer die Zahlung verknüpft hat (hand, automatik).
    zahlung_quelle  TEXT,
    -- Entscheidung zur Rückgabe (nur online): vorgemerkt, behalten, zurueckgegeben.
    rueckgabe       TEXT CHECK (rueckgabe IN ('vorgemerkt', 'behalten', 'zurueckgegeben')),
    quelle          TEXT NOT NULL DEFAULT 'hand',
    erstellt        TEXT NOT NULL
);
CREATE INDEX kauf_umsatz ON kauf(umsatz_id);

CREATE TABLE kauf_position (
    id          INTEGER PRIMARY KEY,
    kauf_id     INTEGER NOT NULL REFERENCES kauf(id),
    text        TEXT NOT NULL,
    menge       INTEGER NOT NULL DEFAULT 1,
    betrag_cent INTEGER NOT NULL,
    sortierung  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX kauf_position_kauf ON kauf_position(kauf_id);

-- Belege eines Kaufs (Kassenbon, Rechnung, Garantieschein …). Ein Dokument gehört zu höchstens einem Kauf.
CREATE TABLE kauf_beleg (
    kauf_id     INTEGER NOT NULL REFERENCES kauf(id),
    dokument_id INTEGER NOT NULL UNIQUE REFERENCES dokument(id),
    art         TEXT NOT NULL,
    PRIMARY KEY (kauf_id, dokument_id)
);

-- Energie: Zähler mit Abrechnungszeitraum, Tarife mit „gültig ab“, Ablesungen von Hand.
CREATE TABLE zaehler (
    id               INTEGER PRIMARY KEY,
    art              TEXT NOT NULL CHECK (art IN ('strom', 'gas', 'wasser')),
    name             TEXT NOT NULL,
    nummer           TEXT NOT NULL DEFAULT '',
    einheit          TEXT NOT NULL,
    anbieter         TEXT NOT NULL DEFAULT '',
    abrechnung_von   TEXT NOT NULL,
    abrechnung_bis   TEXT NOT NULL,
    aktiv            INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE zaehler_tarif (
    id                       INTEGER PRIMARY KEY,
    zaehler_id               INTEGER NOT NULL REFERENCES zaehler(id),
    gueltig_ab               TEXT NOT NULL,
    -- Arbeitspreis je Einheit in Hundertstel Cent (32,45 ct/kWh = 3245).
    arbeitspreis_hundertstel INTEGER NOT NULL,
    grundpreis_cent          INTEGER NOT NULL DEFAULT 0,
    grundpreis_je            TEXT NOT NULL DEFAULT 'monat' CHECK (grundpreis_je IN ('monat', 'jahr')),
    -- Monatlicher Abschlag.
    abschlag_cent            INTEGER NOT NULL DEFAULT 0,
    UNIQUE (zaehler_id, gueltig_ab)
);

CREATE TABLE zaehler_ablesung (
    id         INTEGER PRIMARY KEY,
    zaehler_id INTEGER NOT NULL REFERENCES zaehler(id),
    datum      TEXT NOT NULL,
    -- Zählerstand in Tausendstel der Einheit (43.920,5 kWh = 43920500).
    stand      INTEGER NOT NULL,
    UNIQUE (zaehler_id, datum)
);
