-- Stand 37: Schritt 9 · K · Kredite im Vermögensverlauf und Zinsvergleich (docs/ENTSCHEIDUNGEN.md).
--
-- Marktkonditionen aus der MFI-Zinsstatistik der Deutschen Bundesbank tragen ihre Reihe. Ein neuer
-- Abruf ersetzt nur die Kondition derselben Reihe; von Hand eingetragene (ohne Reihe) bleiben.
-- `reihe`: Reihenschlüssel wie „BBIM1.M.DE.B.A2B.A.C.A.2250.EUR.N“, NULL = von Hand eingetragen.
-- `reihe_art`: konsum (Konsumentenkredite) oder wohnbau (Wohnungsbaukredite).
-- `reihe_bindung`: anfängliche Zinsbindung der Reihe: insgesamt, bis1, 1bis5, ueber5, 5bis10, ueber10.
-- `reihe_stand`: Monat des Werts („2026-09“).
ALTER TABLE markt_kondition ADD COLUMN reihe TEXT;
ALTER TABLE markt_kondition ADD COLUMN reihe_art TEXT
    CHECK (reihe_art IS NULL OR reihe_art IN ('konsum', 'wohnbau'));
ALTER TABLE markt_kondition ADD COLUMN reihe_bindung TEXT
    CHECK (reihe_bindung IS NULL OR reihe_bindung IN ('insgesamt', 'bis1', '1bis5', 'ueber5', '5bis10', 'ueber10'));
ALTER TABLE markt_kondition ADD COLUMN reihe_stand TEXT;
CREATE INDEX markt_kondition_reihe ON markt_kondition(reihe);

-- Art eines eigenen Kredits für den Vergleich mit dem Durchschnitt: konsum oder wohnbau.
-- NULL = Konsumentenkredit (Standard).
ALTER TABLE vertrag ADD COLUMN kreditart TEXT
    CHECK (kreditart IS NULL OR kreditart IN ('konsum', 'wohnbau'));
