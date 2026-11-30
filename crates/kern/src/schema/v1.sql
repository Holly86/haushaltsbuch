-- Stand 1: Grundgerüst. Beträge immer in ganzen Cent, Daten als ISO-Text (2026-11-30).

CREATE TABLE meta (
    schluessel TEXT PRIMARY KEY,
    wert       TEXT NOT NULL
);

CREATE TABLE person (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);

CREATE TABLE konto (
    id                INTEGER PRIMARY KEY,
    name              TEXT NOT NULL,
    bank              TEXT NOT NULL DEFAULT '',
    art               TEXT NOT NULL CHECK (art IN ('giro', 'tagesgeld', 'kreditkarte', 'bargeld', 'kredit', 'betrieb')),
    besitzer          TEXT NOT NULL DEFAULT 'gemeinsam',
    zugang            TEXT NOT NULL DEFAULT 'von_hand' CHECK (zugang IN ('fints', 'psd2', 'import', 'auszug', 'von_hand')),
    iban              TEXT,
    haushaltskonto    INTEGER NOT NULL DEFAULT 1,
    anfangsdatum      TEXT NOT NULL,
    anfangssaldo_cent INTEGER NOT NULL,
    sortierung        INTEGER NOT NULL DEFAULT 0
);

-- Ein Umsatz ist genau eine echte Geldbewegung.
-- Stufen: vorgemerkt → gebucht → nachgewiesen (durch Kontoauszug).
CREATE TABLE umsatz (
    id               INTEGER PRIMARY KEY,
    konto_id         INTEGER NOT NULL REFERENCES konto(id),
    datum            TEXT NOT NULL,
    betrag_cent      INTEGER NOT NULL,
    gegenpartei      TEXT NOT NULL DEFAULT '',
    verwendungszweck TEXT NOT NULL DEFAULT '',
    stufe            TEXT NOT NULL CHECK (stufe IN ('vorgemerkt', 'gebucht', 'nachgewiesen')),
    quelle           TEXT NOT NULL,
    kategorie        TEXT
);
CREATE INDEX umsatz_konto_datum ON umsatz(konto_id, datum);

CREATE TABLE einstellung (
    schluessel TEXT PRIMARY KEY,
    wert       TEXT NOT NULL,
    geheim     INTEGER NOT NULL DEFAULT 0
);

-- Jede Änderung mit Herkunft. Grundlage für Rückgängig und „von Hand geändert“.
CREATE TABLE protokoll (
    id     INTEGER PRIMARY KEY,
    zeit   TEXT NOT NULL,
    quelle TEXT NOT NULL CHECK (quelle IN ('hand', 'automatik', 'ki', 'system')),
    art    TEXT NOT NULL,
    inhalt TEXT NOT NULL
);

-- Nachweise: Endsaldo eines Kontoauszugs bis zu einem Tag. Grundlage für Saldenprobe und „Nachweis bis“.
CREATE TABLE nachweis (
    id             INTEGER PRIMARY KEY,
    konto_id       INTEGER NOT NULL REFERENCES konto(id),
    bis            TEXT NOT NULL,
    endsaldo_cent  INTEGER NOT NULL,
    quelle         TEXT NOT NULL
);
CREATE INDEX nachweis_konto_bis ON nachweis(konto_id, bis);
