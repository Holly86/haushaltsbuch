-- Stand 2: Gemeinsame Grundlage für Schritt 1 (docs/PLAN-SCHRITT-1.md, AP0).
-- Diese Tabellen und Spalten nutzen mehrere Arbeitspakete. Ändern nur in Absprache.

ALTER TABLE konto ADD COLUMN waehrung TEXT NOT NULL DEFAULT 'EUR';
-- 0 = aufgelöst: bleibt für alte Buchungen erhalten, erscheint aber nicht mehr in Listen.
ALTER TABLE konto ADD COLUMN aktiv INTEGER NOT NULL DEFAULT 1;

-- Kategorien mit Unterkategorien. Standardkategorien haben eine feste `kennung`
-- (z. B. 'gehalt', 'umbuchung'), damit Programmteile sie finden, auch wenn jemand sie umbenennt.
CREATE TABLE kategorie (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    eltern_id  INTEGER REFERENCES kategorie(id),
    richtung   TEXT NOT NULL DEFAULT 'ausgabe' CHECK (richtung IN ('einnahme', 'ausgabe', 'neutral')),
    kennung    TEXT UNIQUE,
    sortierung INTEGER NOT NULL DEFAULT 0,
    aktiv      INTEGER NOT NULL DEFAULT 1
);

-- Originale aller eingegangenen Dateien. Der Inhalt liegt verschlüsselt in der Haushaltsdatei
-- und ist damit automatisch in jeder Sicherung.
CREATE TABLE dokument (
    id          INTEGER PRIMARY KEY,
    dateiname   TEXT NOT NULL,
    medientyp   TEXT NOT NULL,
    groesse     INTEGER NOT NULL,
    -- SHA-256 des Inhalts (klein, hex): dieselbe Datei wird nur einmal aufgenommen.
    hash        TEXT NOT NULL UNIQUE,
    inhalt      BLOB NOT NULL,
    eingegangen TEXT NOT NULL,
    art         TEXT NOT NULL DEFAULT 'unbekannt',
    status      TEXT NOT NULL DEFAULT 'neu' CHECK (status IN ('neu', 'erkannt', 'rueckfrage', 'erledigt', 'fehler')),
    -- Gelesener Text (bei PDF mit Textebene) und das Ergebnis der Verarbeitung als JSON.
    text        TEXT,
    ergebnis    TEXT
);

-- Woher Umsätze stammen: ein Kontoauszug, ein Export aus Bank oder App, ein Abruf, Handeingabe.
CREATE TABLE herkunft (
    id          INTEGER PRIMARY KEY,
    art         TEXT NOT NULL CHECK (art IN ('auszug', 'export', 'abruf', 'hand', 'beispiel')),
    bezeichnung TEXT NOT NULL,
    format      TEXT NOT NULL DEFAULT '',
    dokument_id INTEGER REFERENCES dokument(id),
    datei_hash  TEXT,
    eingelesen  TEXT NOT NULL
);

ALTER TABLE umsatz ADD COLUMN wertstellung TEXT;
ALTER TABLE umsatz ADD COLUMN waehrung TEXT NOT NULL DEFAULT 'EUR';
ALTER TABLE umsatz ADD COLUMN mandatsreferenz TEXT;
ALTER TABLE umsatz ADD COLUMN glaeubiger_id TEXT;
ALTER TABLE umsatz ADD COLUMN herkunft_id INTEGER REFERENCES herkunft(id);
-- Erkennungsmerkmal gegen doppelte Buchungen (Bedeutung legt AP1 fest).
ALTER TABLE umsatz ADD COLUMN fingerabdruck TEXT;
ALTER TABLE umsatz ADD COLUMN kategorie_id INTEGER REFERENCES kategorie(id);
-- Gegenseite einer Umbuchung zwischen eigenen Konten (beide Seiten zeigen aufeinander).
ALTER TABLE umsatz ADD COLUMN gegenbuchung_id INTEGER REFERENCES umsatz(id);
ALTER TABLE umsatz ADD COLUMN notiz TEXT NOT NULL DEFAULT '';
CREATE INDEX umsatz_fingerabdruck ON umsatz(konto_id, fingerabdruck);

-- „Zu erledigen“: eine Liste für alles Offene im Haushalt. Ein Vorgang hat genau einen Status.
CREATE TABLE aufgabe (
    id             INTEGER PRIMARY KEY,
    -- Eindeutig je Sachverhalt, z. B. 'saldenprobe:herkunft:12'. Verhindert doppelte Einträge.
    schluessel     TEXT NOT NULL UNIQUE,
    art            TEXT NOT NULL,
    titel          TEXT NOT NULL,
    text           TEXT NOT NULL DEFAULT '',
    wichtig        INTEGER NOT NULL DEFAULT 0,
    faellig        TEXT,
    status         TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'erledigt', 'verworfen')),
    bezug_art      TEXT,
    bezug_id       INTEGER,
    -- Ein-Klick-Antworten als JSON: [{"kennung": "privat", "text": "Privat"}, …]
    antworten      TEXT NOT NULL DEFAULT '[]',
    antwort        TEXT,
    erstellt       TEXT NOT NULL,
    erledigt       TEXT,
    erledigt_durch TEXT CHECK (erledigt_durch IN ('hand', 'automatik', 'ki', 'system'))
);
CREATE INDEX aufgabe_status ON aufgabe(status);
