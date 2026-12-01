-- Stand 26: U3 · Beobachteter Ordner (docs/PLAN-SCHRITT-5.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Stand des Beobachtens (genau eine Zeile, sobald einmal eingeschaltet wurde).
CREATE TABLE ordner_stand (
    id                 INTEGER PRIMARY KEY CHECK (id = 1),
    -- Zeitpunkt des Einschaltens: Übernommen wird nur, was danach geändert oder neu abgelegt wurde.
    eingeschaltet_seit TEXT,
    zuletzt_erreicht   TEXT,
    zuletzt_versucht   TEXT,
    -- Fertiger Satz zum letzten misslungenen Blick; leer, wenn der Ordner zuletzt erreichbar war.
    letzter_fehler     TEXT NOT NULL DEFAULT '',
    -- 1 = einmalig auch übernehmen, was schon vor dem Einschalten im Ordner lag.
    vorhandene         INTEGER NOT NULL DEFAULT 0,
    -- 1 = beim letzten Blick blieb etwas übrig (viele Dateien): gleich weitermachen.
    mehr               INTEGER NOT NULL DEFAULT 0
);

-- Jede gelesene Fassung einer Datei: dieselbe Fassung (Ordner, Pfad, Größe, Änderungszeit) wird
-- nie zweimal gelesen. Im Ordner selbst wird nichts vermerkt – er wird nur gelesen.
CREATE TABLE ordner_datei (
    id           INTEGER PRIMARY KEY,
    -- Der beobachtete Ordner, wie er eingestellt war.
    ordner       TEXT NOT NULL,
    -- Pfad darin, Teile getrennt mit „/“.
    pfad         TEXT NOT NULL,
    groesse      INTEGER NOT NULL,
    -- Änderungszeit der Datei in Nanosekunden seit dem 01.01.1970 (UTC).
    geaendert_ns INTEGER NOT NULL,
    -- SHA-256 des Inhalts; leer, wenn die Datei nicht gelesen wurde (z. B. zu groß).
    pruefsumme   TEXT NOT NULL DEFAULT '',
    dokument_id  INTEGER REFERENCES dokument(id) ON DELETE SET NULL,
    -- 'neu' (aufgenommen), 'neue_fassung' (Inhalt geändert), 'unveraendert' (nur die Änderungszeit
    -- ist neu), 'schon_da' (dieselbe Datei lag schon im Eingang), 'fehler'.
    ergebnis     TEXT NOT NULL,
    hinweis      TEXT NOT NULL DEFAULT '',
    aufgenommen  TEXT NOT NULL,
    UNIQUE (ordner, pfad, groesse, geaendert_ns)
);
CREATE INDEX ordner_datei_zeit ON ordner_datei(aufgenommen);
