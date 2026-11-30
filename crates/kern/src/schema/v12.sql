-- Stand 12: P5 · KI und Automatik (docs/PLAN-SCHRITT-2.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- ── Protokoll aller KI-Aufträge ─────────────────────────────────────────────
-- Hier stehen nie Belegtexte, Namen oder Schlüssel – nur Aktion, Größe, Kosten, Ergebnis.
-- `inhalt_hash` (SHA-256 über Aktion, Modell, Anweisung und gesendeten Text) sorgt dafür,
-- dass derselbe Inhalt für dieselbe Aktion nur einmal bezahlt wird.
CREATE TABLE ki_auftrag (
    id               INTEGER PRIMARY KEY,
    zeit             TEXT NOT NULL,
    -- Tag des Auftrags (JJJJ-MM-TT); der Monat daraus zählt für das Monatsbudget.
    tag              TEXT NOT NULL,
    aktion           TEXT NOT NULL,
    inhalt_hash      TEXT NOT NULL,
    modell           TEXT NOT NULL DEFAULT '',
    zeichen_ein      INTEGER NOT NULL DEFAULT 0,
    zeichen_aus      INTEGER NOT NULL DEFAULT 0,
    token_ein        INTEGER NOT NULL DEFAULT 0,
    token_aus        INTEGER NOT NULL DEFAULT 0,
    -- Kosten in Tausendstel Cent (ganze Zahl): ein einzelner Auftrag kostet oft weniger als 1 Cent.
    kosten_millicent INTEGER NOT NULL DEFAULT 0,
    status           TEXT NOT NULL CHECK (status IN ('ok', 'fehler', 'wiederverwendet', 'nicht_gesendet')),
    -- Verständlicher Satz zum Ergebnis oder Fehler, ohne Inhalte.
    hinweis          TEXT NOT NULL DEFAULT '',
    -- Geprüfte Antwort (JSON) zum Wiederverwenden. Enthält nur, was die KI aus geschwärztem Text gelesen hat.
    ergebnis         TEXT,
    -- 1 = das Schwärzen gelang nicht sicher und laut Einstellung wurde trotzdem gesendet.
    ungeschwaerzt    INTEGER NOT NULL DEFAULT 0,
    bezug_art        TEXT,
    bezug_id         INTEGER
);
CREATE INDEX ki_auftrag_hash ON ki_auftrag(aktion, inhalt_hash);
CREATE INDEX ki_auftrag_tag ON ki_auftrag(tag);

-- ── Schwellen je Aktion ─────────────────────────────────────────────────────
-- Nur Abweichungen von der gewählten Voreinstellung (Einstellung `ki.voreinstellung`).
CREATE TABLE ki_schwelle (
    aktion  TEXT PRIMARY KEY,
    modus   TEXT NOT NULL CHECK (modus IN ('automatisch', 'fragen', 'aus')),
    prozent INTEGER NOT NULL DEFAULT 90 CHECK (prozent BETWEEN 50 AND 100)
);

-- ── Entscheidungen (Grundlage der Statistik) ────────────────────────────────
-- Je Einschätzung eine Zeile: lief sie automatisch oder wurde gefragt? `wert` ist das,
-- was die KI vorgeschlagen hat (Kennung der Dokumentart, Id der Kategorie …).
CREATE TABLE ki_entscheidung (
    id         INTEGER PRIMARY KEY,
    zeit       TEXT NOT NULL,
    tag        TEXT NOT NULL,
    aktion     TEXT NOT NULL,
    ausgang    TEXT NOT NULL CHECK (ausgang IN ('automatisch', 'gefragt')),
    sicherheit INTEGER NOT NULL CHECK (sicherheit BETWEEN 0 AND 100),
    bezug_art  TEXT,
    bezug_id   INTEGER,
    wert       TEXT NOT NULL DEFAULT '',
    auftrag_id INTEGER REFERENCES ki_auftrag(id),
    -- 1 = ein Mensch hat den Vorschlag später geändert (von einem anderen Programmteil gemeldet).
    korrigiert INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX ki_entscheidung_aktion ON ki_entscheidung(aktion, tag);
CREATE INDEX ki_entscheidung_bezug ON ki_entscheidung(bezug_art, bezug_id);
