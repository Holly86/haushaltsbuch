-- Stand 25: U2 · Zählerstand per Foto (docs/PLAN-SCHRITT-5.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Ein Foto eines Zählers aus dem Eingang (Dokumentart „zaehler“) und was daraus wurde.
-- Je Dokument höchstens eine Zeile: Mehrfaches Ablegen erzeugt nichts doppelt.
CREATE TABLE zaehler_foto (
    dokument_id  INTEGER PRIMARY KEY REFERENCES dokument(id),
    -- Erkannt (Zählernummer), beim Zähler vorgewählt oder per Antwort gewählt.
    zaehler_id   INTEGER REFERENCES zaehler(id),
    -- Tag der Ablesung (ISO): Aufnahmedatum aus dem Foto, sonst der Eingangstag.
    tag          TEXT NOT NULL,
    -- 'foto' = Aufnahmedatum aus dem Foto gelesen, 'eingang' = Eingangstag.
    tag_herkunft TEXT NOT NULL DEFAULT 'eingang' CHECK (tag_herkunft IN ('foto', 'eingang')),
    -- Die Ablesung, deren Beleg dieses Foto ist.
    ablesung_id  INTEGER REFERENCES zaehler_ablesung(id),
    -- offen: noch nichts gelesen; rueckfrage: wartet auf eine Antwort;
    -- eingetragen: Ablesung steht; selbst: der Stand wird von Hand eingetragen.
    status       TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'rueckfrage', 'eingetragen', 'selbst')),
    -- Fertiger Satz für Eingang und Zähler.
    satz         TEXT NOT NULL DEFAULT ''
);

CREATE INDEX zaehler_foto_ablesung ON zaehler_foto(ablesung_id);

-- „Foto ablesen“ beim Zähler: Die Datei geht über den Eingang; der Zähler ist schon gewählt.
-- Schlüssel ist der Fingerabdruck der Datei (wie `dokument.hash`), weil das Dokument erst im Eingang entsteht.
CREATE TABLE zaehler_foto_vorwahl (
    hash       TEXT PRIMARY KEY,
    zaehler_id INTEGER NOT NULL REFERENCES zaehler(id)
);
