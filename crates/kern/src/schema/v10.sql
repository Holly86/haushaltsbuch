-- Stand 10: P3 · Verträge und Wächter (docs/PLAN-SCHRITT-2.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Ein Vertrag: Kredit, Ratenkauf (auch 0 %), Versicherung, Abo oder Sonstiges.
-- Rate, Zins und Gebühr stehen in vertrag_kondition, weil sie sich mit der Zeit ändern können.
CREATE TABLE vertrag (
    id                      INTEGER PRIMARY KEY,
    art                     TEXT NOT NULL CHECK (art IN ('kredit', 'ratenkauf', 'versicherung', 'abo', 'sonstiges')),
    name                    TEXT NOT NULL,
    anbieter                TEXT NOT NULL DEFAULT '',
    -- Anschrift für Schreiben, Zeilen mit Zeilenumbruch. Leer = Platzhalter im Entwurf.
    anbieter_anschrift      TEXT NOT NULL DEFAULT '',
    -- Vertrags-, Kunden- oder Versicherungsscheinnummer.
    referenz                TEXT NOT NULL DEFAULT '',
    konto_id                INTEGER NOT NULL REFERENCES konto(id),
    rhythmus                TEXT NOT NULL CHECK (rhythmus IN ('monatlich', 'vierteljaehrlich', 'halbjaehrlich', 'jaehrlich', 'einmalig')),
    erste_faelligkeit       TEXT NOT NULL,
    letzte_faelligkeit      TEXT,
    -- Abweichender Betrag der letzten Rate laut Vertrag.
    schlussrate_cent        INTEGER CHECK (schlussrate_cent IS NULL OR schlussrate_cent >= 0),
    -- Kredit und Ratenkauf: ausgezahlter Betrag bzw. Kaufpreis und Tag der Auszahlung.
    darlehen_cent           INTEGER CHECK (darlehen_cent IS NULL OR darlehen_cent >= 0),
    auszahlung              TEXT,
    -- Woran Abbuchungen erkannt werden.
    suchtext                TEXT NOT NULL DEFAULT '',
    glaeubiger_id           TEXT NOT NULL DEFAULT '',
    mandatsreferenz         TEXT NOT NULL DEFAULT '',
    gegen_iban              TEXT NOT NULL DEFAULT '',
    -- Laufzeit und Kündigung: Der Vertrag läuft bis `laufzeit_bis` und verlängert sich danach
    -- jeweils um `verlaengerung_monate`, wenn nicht `kuendigungsfrist_*` vorher gekündigt wird.
    laufzeit_bis            TEXT,
    verlaengerung_monate    INTEGER,
    kuendigungsfrist_zahl   INTEGER,
    kuendigungsfrist_einheit TEXT NOT NULL DEFAULT 'monate' CHECK (kuendigungsfrist_einheit IN ('tage', 'wochen', 'monate')),
    kuendigung_fundstelle   TEXT NOT NULL DEFAULT '',
    -- Der Planposten dieses Vertrags. `planposten_eigen` = vom Vertrag angelegt (wird mit ihm gepflegt).
    planposten_id           INTEGER REFERENCES planposten(id) ON DELETE SET NULL,
    planposten_eigen        INTEGER NOT NULL DEFAULT 0,
    status                  TEXT NOT NULL DEFAULT 'laeuft' CHECK (status IN ('laeuft', 'gekuendigt', 'abgezahlt')),
    -- Gekündigt zum / abgezahlt am.
    beendet_zum             TEXT,
    notiz                   TEXT NOT NULL DEFAULT ''
);

-- Konditionen mit Gültigkeit: Rate, Sollzins und Gebühr ab einem Tag.
CREATE TABLE vertrag_kondition (
    id               INTEGER PRIMARY KEY,
    vertrag_id       INTEGER NOT NULL REFERENCES vertrag(id) ON DELETE CASCADE,
    gueltig_ab       TEXT NOT NULL,
    rate_cent        INTEGER NOT NULL CHECK (rate_cent >= 0),
    -- Sollzins im Jahr in Tausendstel Prozent: 4790 = 4,79 %. Nie als Kommazahl.
    zins_tausendstel INTEGER NOT NULL DEFAULT 0 CHECK (zins_tausendstel >= 0),
    -- Gebühr je Rate (z. B. Kontoführung), in der Rate enthalten.
    gebuehr_cent     INTEGER NOT NULL DEFAULT 0 CHECK (gebuehr_cent >= 0),
    -- Ende der Zinsbindung bzw. der 0-%-Phase.
    bindung_bis      TEXT,
    fundstelle       TEXT NOT NULL DEFAULT '',
    UNIQUE (vertrag_id, gueltig_ab)
);

-- Historie: wann der Vertrag welchen Status bekam.
CREATE TABLE vertrag_status (
    id         INTEGER PRIMARY KEY,
    vertrag_id INTEGER NOT NULL REFERENCES vertrag(id) ON DELETE CASCADE,
    datum      TEXT NOT NULL,
    status     TEXT NOT NULL,
    text       TEXT NOT NULL,
    quelle     TEXT NOT NULL DEFAULT 'hand'
);

CREATE TABLE vertrag_dokument (
    vertrag_id  INTEGER NOT NULL REFERENCES vertrag(id) ON DELETE CASCADE,
    dokument_id INTEGER NOT NULL REFERENCES dokument(id) ON DELETE CASCADE,
    PRIMARY KEY (vertrag_id, dokument_id)
);

-- Vertrag ↔ Abbuchung: welche Buchung zu welchem Vertrag und welcher Fälligkeit gehört.
-- Eine Buchung steht höchstens einmal hier. vertrag_id leer + von_hand = von Hand gelöst;
-- die Automatik ordnet sie nicht wieder zu.
CREATE TABLE vertrag_zahlung (
    umsatz_id   INTEGER PRIMARY KEY REFERENCES umsatz(id) ON DELETE CASCADE,
    vertrag_id  INTEGER REFERENCES vertrag(id) ON DELETE CASCADE,
    faelligkeit TEXT,
    von_hand    INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX vertrag_zahlung_vertrag ON vertrag_zahlung(vertrag_id, faelligkeit);

-- Fristen von Hand: Angebotsgültigkeit und alles, was sich nicht aus den Vertragsangaben ergibt.
-- Kündigung, Zinsbindung und Ende der 0-%-Phase rechnet das Programm aus dem Vertrag.
CREATE TABLE vertrag_frist (
    id          INTEGER PRIMARY KEY,
    vertrag_id  INTEGER NOT NULL REFERENCES vertrag(id) ON DELETE CASCADE,
    art         TEXT NOT NULL CHECK (art IN ('kuendigung', 'zinsbindung', 'null_prozent', 'angebot', 'sonstiges')),
    datum       TEXT NOT NULL,
    titel       TEXT NOT NULL DEFAULT '',
    dokument_id INTEGER REFERENCES dokument(id) ON DELETE SET NULL,
    -- Wo es im Dokument steht, z. B. „§ 5, Seite 2“.
    fundstelle  TEXT NOT NULL DEFAULT ''
);

-- Offene Erstattung oder Forderung: jemand schuldet dem Haushalt Geld.
CREATE TABLE forderung (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    gegenpartei TEXT NOT NULL DEFAULT '',
    betrag_cent INTEGER NOT NULL CHECK (betrag_cent > 0),
    -- Konto, auf dem das Geld erwartet wird. Leer = jedes Konto.
    konto_id    INTEGER REFERENCES konto(id),
    vertrag_id  INTEGER REFERENCES vertrag(id) ON DELETE SET NULL,
    entstanden  TEXT NOT NULL,
    faellig     TEXT,
    suchtext    TEXT NOT NULL DEFAULT '',
    status      TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'erledigt', 'aufgegeben')),
    notiz       TEXT NOT NULL DEFAULT ''
);

-- Eingänge auf eine Forderung. Der Umsatz ist der Schlüssel: Derselbe Eingang reduziert nie zweimal.
-- forderung_id leer + von_hand = von Hand gelöst.
CREATE TABLE forderung_eingang (
    umsatz_id    INTEGER PRIMARY KEY REFERENCES umsatz(id) ON DELETE CASCADE,
    forderung_id INTEGER REFERENCES forderung(id) ON DELETE CASCADE,
    -- Angerechneter Betrag (höchstens der offene Rest).
    betrag_cent  INTEGER NOT NULL DEFAULT 0,
    von_hand     INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX forderung_eingang_forderung ON forderung_eingang(forderung_id);

-- Hinweise des Wächters. Der Schlüssel ist je Sachverhalt eindeutig – erneutes Einlesen meldet nichts doppelt.
CREATE TABLE waechter_hinweis (
    id             INTEGER PRIMARY KEY,
    schluessel     TEXT NOT NULL UNIQUE,
    art            TEXT NOT NULL CHECK (art IN ('neue_lastschrift', 'doppelt', 'preis')),
    umsatz_id      INTEGER NOT NULL REFERENCES umsatz(id) ON DELETE CASCADE,
    -- Doppelte Abbuchung: die andere Buchung. Preiserhöhung: die letzte Zahlung zum alten Preis.
    vergleich_id   INTEGER REFERENCES umsatz(id) ON DELETE SET NULL,
    vertrag_id     INTEGER REFERENCES vertrag(id) ON DELETE SET NULL,
    -- Preiserhöhung: alter und neuer Betrag je Zahlung (positiv) und Abstand der Zahlungen in Monaten.
    alt_cent       INTEGER,
    neu_cent       INTEGER,
    abstand_monate INTEGER,
    -- Letzter Tag für die Rückgabe der Lastschrift bei der Bank.
    frist          TEXT,
    status         TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'in_ordnung', 'schreiben')),
    erstellt       TEXT NOT NULL
);

-- Antwort „frei werdende Rate“: was nach der Schlussrate mit dem Geld geschehen soll.
CREATE TABLE vertrag_frei (
    vertrag_id    INTEGER PRIMARY KEY REFERENCES vertrag(id) ON DELETE CASCADE,
    entscheidung  TEXT NOT NULL CHECK (entscheidung IN ('reserve', 'kredit', 'frei')),
    planposten_id INTEGER REFERENCES planposten(id) ON DELETE SET NULL,
    datum         TEXT NOT NULL
);
