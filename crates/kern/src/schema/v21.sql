-- Stand 21: T3 · KI erklärt, Rückgängig (docs/PLAN-SCHRITT-4.md).
-- Nur dieses Arbeitspaket ändert diese Datei.

-- ── Zurückgenommene automatische Schritte ─────────────────────────────────────
-- Jeder automatische Schritt (KI, Regel, Automatik), den ein Mensch im Protokoll zurückgenommen
-- hat. Grundlage dafür, dass derselbe Schritt nicht noch einmal von selbst geschieht, und für die
-- Anzeige „zurückgenommen am …“. `wert` ist das, was der Schritt gesetzt hatte (Kategorie-Id,
-- `umsatz:17` …), `text` ein Satz ohne Belegtexte.
CREATE TABLE ki_zurueck (
    id        INTEGER PRIMARY KEY,
    zeit      TEXT NOT NULL,
    tag       TEXT NOT NULL,
    quelle    TEXT NOT NULL CHECK (quelle IN ('ki', 'regel', 'automatik')),
    aktion    TEXT NOT NULL,
    bezug_art TEXT NOT NULL,
    bezug_id  INTEGER NOT NULL,
    wert      TEXT NOT NULL DEFAULT '',
    text      TEXT NOT NULL,
    UNIQUE (aktion, bezug_art, bezug_id)
);
CREATE INDEX ki_zurueck_tag ON ki_zurueck(tag);
