-- Stand 3: Import aus Bank- und App-Exporten (AP1, docs/PLAN-SCHRITT-1.md).

-- Jede gelesene Zeile einer Quelle, die einen Umsatz belegt – auch wenn der Umsatz schon aus einer
-- anderen Quelle da war. So geht beim Zusammenführen (Bank-CSV, Finanzguru, camt, PDF) nichts verloren.
CREATE TABLE umsatz_quelle (
    id               INTEGER PRIMARY KEY,
    umsatz_id        INTEGER NOT NULL REFERENCES umsatz(id),
    herkunft_id      INTEGER NOT NULL REFERENCES herkunft(id),
    datum            TEXT NOT NULL,
    wertstellung     TEXT,
    betrag_cent      INTEGER NOT NULL,
    gegenpartei      TEXT NOT NULL DEFAULT '',
    verwendungszweck TEXT NOT NULL DEFAULT '',
    mandatsreferenz  TEXT,
    glaeubiger_id    TEXT,
    vorgemerkt       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX umsatz_quelle_umsatz ON umsatz_quelle(umsatz_id);

-- Gemerkte Antworten auf „Zu welchem Konto gehört dieser Export?“.
-- schluessel: 'iban:DE00…' oder 'name:<kontoname klein>' (siehe auszug::hinweis_schluessel).
CREATE TABLE import_konto (
    schluessel TEXT PRIMARY KEY,
    konto_id   INTEGER NOT NULL REFERENCES konto(id),
    gemerkt    TEXT NOT NULL
);

-- Bestätigte Spaltenzuordnung je Kopfzeile unbekannter CSV-Dateien.
CREATE TABLE import_spalten (
    signatur   TEXT PRIMARY KEY,
    kopfzeile  TEXT NOT NULL,
    -- JSON, siehe import::Zuordnung
    zuordnung  TEXT NOT NULL,
    gemerkt    TEXT NOT NULL
);

-- Gelesene Auszüge, deren Konto noch unbekannt ist. Werden gebucht, sobald die Rückfrage
-- „import.konto_zuordnen“ beantwortet ist.
CREATE TABLE import_wartend (
    id                 INTEGER PRIMARY KEY,
    hinweis_schluessel TEXT,
    -- JSON, siehe auszug::Auszug
    auszug             TEXT NOT NULL,
    format             TEXT NOT NULL,
    bezeichnung        TEXT NOT NULL,
    herkunft_art       TEXT NOT NULL,
    kontoname          TEXT NOT NULL,
    bank               TEXT NOT NULL DEFAULT '',
    dokument_id        INTEGER REFERENCES dokument(id),
    datei_hash         TEXT,
    aufgabe_id         INTEGER REFERENCES aufgabe(id),
    eingegangen        TEXT NOT NULL
);
