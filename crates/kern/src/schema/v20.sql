-- Stand 20: T2 · Verträge+ (Versicherungen vergleichen, Markt, Maßnahmen, Wirkung messen),
-- siehe docs/PLAN-SCHRITT-4.md. Nur dieses Arbeitspaket ändert diese Datei.

-- Was eine Versicherung leistet. Beitrag, Rhythmus und Kündigungsfrist stehen am Vertrag selbst.
CREATE TABLE versicherung_angaben (
    vertrag_id        INTEGER PRIMARY KEY REFERENCES vertrag(id) ON DELETE CASCADE,
    leistung          TEXT NOT NULL DEFAULT '',
    -- Leer = nicht angegeben (nicht: kein Selbstbehalt).
    selbstbehalt_cent INTEGER CHECK (selbstbehalt_cent IS NULL OR selbstbehalt_cent >= 0),
    ausschluesse      TEXT NOT NULL DEFAULT ''
);

-- Marktkonditionen und Angebote, von Hand eingetragen, immer mit Quelle und Gültigkeit.
--   art = 'kredit': Zins, Laufzeit und Betragsspanne eines Kredits am Markt.
--   art = 'tarif':  Tarif einer Versicherung; mit vertrag_id ist es ein Angebot zu dieser Versicherung.
-- Nach `gueltig_bis` gilt der Eintrag als veraltet und wird nicht mehr verglichen.
CREATE TABLE markt_kondition (
    id                    INTEGER PRIMARY KEY,
    art                   TEXT NOT NULL CHECK (art IN ('kredit', 'tarif')),
    vertrag_id            INTEGER REFERENCES vertrag(id) ON DELETE CASCADE,
    anbieter              TEXT NOT NULL DEFAULT '',
    -- Name des Tarifs oder Produkts.
    bezeichnung           TEXT NOT NULL DEFAULT '',
    -- Kredit: Zinsen im Jahr in Tausendstel Prozent (3890 = 3,89 %). Nie als Kommazahl.
    zins_effektiv         INTEGER CHECK (zins_effektiv IS NULL OR zins_effektiv >= 0),
    zins_nominal          INTEGER CHECK (zins_nominal IS NULL OR zins_nominal >= 0),
    laufzeit_von_monate   INTEGER,
    laufzeit_bis_monate   INTEGER,
    betrag_von_cent       INTEGER,
    betrag_bis_cent       INTEGER,
    -- Tarif: Beitrag je Zahlung. Leer = es gibt noch keinen Beitrag („Angebot erforderlich“).
    beitrag_cent          INTEGER CHECK (beitrag_cent IS NULL OR beitrag_cent >= 0),
    rhythmus              TEXT NOT NULL DEFAULT 'jaehrlich' CHECK (rhythmus IN ('monatlich', 'vierteljaehrlich', 'halbjaehrlich', 'jaehrlich')),
    leistung              TEXT NOT NULL DEFAULT '',
    selbstbehalt_cent     INTEGER CHECK (selbstbehalt_cent IS NULL OR selbstbehalt_cent >= 0),
    ausschluesse          TEXT NOT NULL DEFAULT '',
    kuendigungsfrist      TEXT NOT NULL DEFAULT '',
    -- Der Mensch hat bestätigt, dass die Leistung mit dem eigenen Vertrag vergleichbar ist.
    vergleichbar          INTEGER NOT NULL DEFAULT 0,
    -- Einmalige Kosten des Wechsels (Tarif).
    wechselkosten_cent    INTEGER NOT NULL DEFAULT 0 CHECK (wechselkosten_cent >= 0),
    -- Beleg: woher die Angabe stammt (Klartext), Adresse als Text, wann abgerufen, wie lange gültig.
    quelle                TEXT NOT NULL,
    quelle_adresse        TEXT NOT NULL DEFAULT '',
    abgerufen             TEXT NOT NULL,
    gueltig_bis           TEXT NOT NULL,
    notiz                 TEXT NOT NULL DEFAULT ''
);
CREATE INDEX markt_kondition_vertrag ON markt_kondition(vertrag_id);

-- Umgesetzte Maßnahme: Was war geplant? Die Wirkung wird aus den Buchungen des Vertrags gemessen.
CREATE TABLE massnahme (
    id                       INTEGER PRIMARY KEY,
    name                     TEXT NOT NULL,
    -- Der Vertrag, dessen Abbuchungen gemessen werden (nach einem Wechsel: der neue).
    vertrag_id               INTEGER NOT NULL REFERENCES vertrag(id) ON DELETE CASCADE,
    umgesetzt_am             TEXT NOT NULL,
    -- Zahlung je Termin vorher und wie sie danach geplant war.
    vorher_cent              INTEGER NOT NULL CHECK (vorher_cent >= 0),
    geplant_cent             INTEGER NOT NULL CHECK (geplant_cent >= 0),
    wechselkosten_geplant_cent INTEGER NOT NULL DEFAULT 0 CHECK (wechselkosten_geplant_cent >= 0),
    -- Leer = noch nicht bekannt.
    wechselkosten_ist_cent   INTEGER CHECK (wechselkosten_ist_cent IS NULL OR wechselkosten_ist_cent >= 0),
    notiz                    TEXT NOT NULL DEFAULT ''
);
