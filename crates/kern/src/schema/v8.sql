-- Stand 8: P1 · Planen (docs/PLAN-SCHRITT-2.md): Rücklagentöpfe und Szenarien „Was wäre wenn“.
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Ein Rücklagentopf merkt vor, wofür Geld auf einem Konto gedacht ist. Er bucht nichts.
-- Zweckgebundenes Geld gilt nicht als frei.
CREATE TABLE ruecklage (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL,
    art             TEXT NOT NULL DEFAULT 'sonstiges'
                    CHECK (art IN ('urlaub', 'reparatur', 'jahresversicherung', 'anschaffung', 'notfall', 'steuern', 'sonstiges')),
    -- Auf diesem Konto liegt das Geld.
    konto_id        INTEGER NOT NULL REFERENCES konto(id),
    -- 0 = ohne Ziel (es wird ohne Grenze angespart).
    ziel_cent       INTEGER NOT NULL DEFAULT 0 CHECK (ziel_cent >= 0),
    -- Bis wann das Ziel erreicht sein soll. Leer = ohne Termin.
    faellig         TEXT,
    -- So viel kommt jeden Monat am Einzahltag dazu (bis das Ziel erreicht ist).
    zufuehrung_cent INTEGER NOT NULL DEFAULT 0 CHECK (zufuehrung_cent >= 0),
    -- 31 heißt: letzter Tag des Monats.
    zufuehrung_tag  INTEGER NOT NULL DEFAULT 1 CHECK (zufuehrung_tag BETWEEN 1 AND 31),
    -- Bestand am Ende des Stichtags. Danach zählen Zuführungen, Einzahlungen und Zahlungen aus dem Topf.
    stand_cent      INTEGER NOT NULL DEFAULT 0 CHECK (stand_cent >= 0),
    stand_datum     TEXT NOT NULL,
    -- Die geplante Ausgabe, die aus dem Topf bezahlt wird. Dann zählt sie in der Vorschau nicht doppelt,
    -- und ihre Buchung löst die Bindung von selbst.
    planposten_id   INTEGER REFERENCES planposten(id) ON DELETE SET NULL,
    herkunft        TEXT NOT NULL DEFAULT 'hand'
);

-- Was den Bestand eines Topfs außer der monatlichen Zuführung ändert.
CREATE TABLE ruecklage_bewegung (
    id            INTEGER PRIMARY KEY,
    -- Leer + von_hand = Zahlung von Hand wieder gelöst; die Automatik ordnet sie nicht erneut zu.
    ruecklage_id  INTEGER REFERENCES ruecklage(id) ON DELETE CASCADE,
    -- einzahlung/entnahme: von Hand, ohne Buchung. auszahlung: eine Buchung wurde aus dem Topf bezahlt.
    art           TEXT NOT NULL CHECK (art IN ('einzahlung', 'entnahme', 'auszahlung')),
    datum         TEXT NOT NULL,
    -- Immer positiv. Bei einer Auszahlung leer: Es gilt der Betrag der Buchung.
    betrag_cent   INTEGER CHECK (betrag_cent IS NULL OR betrag_cent >= 0),
    -- Eine Buchung steht höchstens einmal hier: Sie löst die Bindung genau einmal (Abnahmefall 16),
    -- auch wenn derselbe Auszug noch einmal eingelesen oder der Plan neu abgeglichen wird.
    umsatz_id     INTEGER UNIQUE REFERENCES umsatz(id) ON DELETE CASCADE,
    von_hand      INTEGER NOT NULL DEFAULT 0,
    -- Schon im Bestand am Stichtag enthalten (nach einer Änderung am Topf); zählt nicht noch einmal.
    verrechnet    INTEGER NOT NULL DEFAULT 0,
    -- Festgehaltene Wirkung einer verrechneten Auszahlung, damit Lösen sie genau zurücknimmt.
    wirkung_cent  INTEGER
);
CREATE INDEX ruecklage_bewegung_topf ON ruecklage_bewegung(ruecklage_id);

-- Gespeichertes Szenario „Was wäre wenn“. Es ändert den Plan nicht; übernommen wird nur ausdrücklich
-- (dann stehen seine Änderungen im Plan und das Szenario wird gelöscht).
CREATE TABLE szenario (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    angelegt       TEXT NOT NULL,
    herkunft       TEXT NOT NULL DEFAULT 'hand'
);

-- Die Änderungen eines Szenarios in ihrer Reihenfolge; `angaben` ist die Eingabe als JSON.
CREATE TABLE szenario_aenderung (
    id          INTEGER PRIMARY KEY,
    szenario_id INTEGER NOT NULL REFERENCES szenario(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    angaben     TEXT NOT NULL
);
