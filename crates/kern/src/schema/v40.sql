-- Stand 40: Schritt 10 · R Berichte (docs/PLAN-SCHRITT-10.md, docs/ENTSCHEIDUNGEN.md).
--
-- Ein Bericht je Zeitraum: Monatsbericht ('monat', '2026-11') und Jahresrückblick ('jahr', '2026').
-- Gespeichert wird nur, was sich nicht neu rechnen lässt: seit wann es den Bericht gibt, ob er
-- gelesen wurde, und der Begleittext (von der KI oder der feste Textbaustein) samt der
-- Zahlenliste, aus der er entstand. Die Zahlen selbst rechnet das Programm bei jedem Öffnen neu.
CREATE TABLE bericht (
    art           TEXT NOT NULL CHECK (art IN ('monat', 'jahr')),
    zeitraum      TEXT NOT NULL,
    -- Tag, an dem der Bericht entstand.
    erstellt      TEXT NOT NULL,
    -- Tag, an dem er zum ersten Mal geöffnet wurde; NULL = noch nicht gelesen.
    geoeffnet     TEXT,
    text          TEXT,
    text_quelle   TEXT CHECK (text_quelle IN ('ki', 'baustein')),
    -- Satz zur Herkunft, z. B. warum der feste Textbaustein steht.
    text_hinweis  TEXT NOT NULL DEFAULT '',
    -- Die Zahlenliste, aus der der Text entstand (zum Erkennen, ob er noch passt).
    text_zahlen   TEXT,
    PRIMARY KEY (art, zeitraum)
);
