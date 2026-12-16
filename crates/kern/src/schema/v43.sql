-- Stand 43: Schritt 10 · A Aufräumen (docs/PLAN-SCHRITT-10.md, docs/ENTSCHEIDUNGEN.md).
--
-- Hinweise, die jemand mit „Verstanden“ ausgeblendet hat. Der Schlüssel steht im Verzeichnis
-- `hinweise::VERZEICHNIS`. Gemerkt wird je Haushalt (nicht je PC), damit alle, die die Datei
-- öffnen, denselben Stand sehen. „Achtung“ lässt sich nie ausblenden.
CREATE TABLE hinweis_verstanden (
    schluessel TEXT PRIMARY KEY,
    -- Tag, an dem „Verstanden“ gewählt wurde.
    am         TEXT NOT NULL
);

-- Ausgeblendete Module (Betrieb, Nebenkosten, Energie …). Eine Zeile = ausgeblendet; ohne Zeile
-- ist das Modul an – bestehende Haushalte bleiben damit unverändert. Die Daten des Moduls bleiben
-- in jedem Fall erhalten.
CREATE TABLE modul_aus (
    kennung TEXT PRIMARY KEY,
    -- Tag, an dem das Modul ausgeblendet wurde.
    am      TEXT NOT NULL
);
