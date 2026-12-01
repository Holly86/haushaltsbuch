-- Stand 17: S4 · Paperless-ngx und PSD2 (docs/PLAN-SCHRITT-3.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Stand des Abholens aus Paperless (genau eine Zeile, sobald einmal eingeschaltet wurde).
CREATE TABLE paperless_stand (
    id                 INTEGER PRIMARY KEY CHECK (id = 1),
    -- Zeitpunkt des Einschaltens: Abgeholt wird nur, was danach in Paperless dazukam.
    eingeschaltet_seit TEXT,
    zuletzt_erreicht   TEXT,
    zuletzt_versucht   TEXT,
    -- Fertiger Satz zum letzten misslungenen Versuch; leer, wenn der letzte Versuch gelang.
    letzter_fehler     TEXT NOT NULL DEFAULT '',
    -- Änderungszeit (Angabe von Paperless, wörtlich) des letzten eingetragenen Dokuments.
    abgeholt_bis       TEXT
);

-- Jede abgeholte Fassung eines Paperless-Dokuments: dieselbe Fassung wird nie zweimal geholt.
CREATE TABLE paperless_dokument (
    id            INTEGER PRIMARY KEY,
    paperless_id  INTEGER NOT NULL,
    -- Änderungszeit laut Paperless (wörtlich).
    geaendert     TEXT NOT NULL,
    -- SHA-256 der geladenen Datei; leer, wenn sie nicht aufgenommen werden konnte.
    pruefsumme    TEXT NOT NULL DEFAULT '',
    dokument_id   INTEGER REFERENCES dokument(id) ON DELETE SET NULL,
    titel         TEXT NOT NULL DEFAULT '',
    -- 'neu' (aufgenommen), 'neue_fassung', 'unveraendert' (nur Angaben in Paperless geändert),
    -- 'schon_da' (dieselbe Datei lag schon im Eingang), 'fehler'.
    ergebnis      TEXT NOT NULL,
    hinweis       TEXT NOT NULL DEFAULT '',
    abgeholt      TEXT NOT NULL,
    UNIQUE (paperless_id, geaendert)
);
CREATE INDEX paperless_dokument_zeit ON paperless_dokument(abgeholt);

-- Dokumenttypen, die Paperless zuletzt gemeldet hat, und die gewählte Art im Eingang (leer = keine).
CREATE TABLE paperless_typ (
    paperless_id INTEGER PRIMARY KEY,
    name         TEXT NOT NULL,
    art          TEXT NOT NULL DEFAULT ''
);

-- PSD2-Zugang je Konto (Standard: es gibt keine Zeile = aus).
CREATE TABLE psd2_zugang (
    konto_id          INTEGER PRIMARY KEY REFERENCES konto(id) ON DELETE CASCADE,
    -- Zugang des Kontos vor dem Einschalten; wird beim Ausschalten wiederhergestellt.
    zugang_vorher     TEXT NOT NULL DEFAULT 'von_hand',
    -- Name der Bank beim Dienst und Land (zwei Buchstaben).
    bank              TEXT NOT NULL DEFAULT '',
    land              TEXT NOT NULL DEFAULT 'DE',
    -- Laufende Zustimmung: Kennzeichen des Vorgangs und Adresse der Bank, bis der Code eingetragen ist.
    vorgang           TEXT,
    zustimmung_adresse TEXT,
    -- Nach der Zustimmung: Sitzung beim Dienst, Kennung des Kontos dort, Gültigkeit (Tag).
    sitzung           TEXT,
    konto_kennung     TEXT,
    gueltig_bis       TEXT,
    zuletzt_abgerufen TEXT,
    -- Letzter Tag, bis zu dem Umsätze abgerufen wurden.
    abgerufen_bis     TEXT,
    -- Kontostand laut Bank beim letzten Abruf.
    saldo_cent        INTEGER,
    saldo_tag         TEXT,
    letzter_text      TEXT NOT NULL DEFAULT ''
);
