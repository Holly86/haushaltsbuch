-- Stand 40: Schritt 10 · C · Kontostand mit der Banking-App abgleichen (docs/ENTSCHEIDUNGEN.md).
--
-- Ein Abgleich hält fest: „Am Tag X stand das Konto laut Banking-App auf Y.“ Er ist ein Nachweis
-- eigener Art neben dem Kontoauszug (Tabelle `nachweis`) und schwächer als dieser: Ein Kontoauszug
-- gewinnt immer. Je Konto und Tag gibt es höchstens einen Abgleich; ein neuer ersetzt den alten.
--
--   anker   1 = Aus diesem Abgleich ist der Anfangsstand des Kontos zurückgerechnet (höchstens
--           einer je Konto). Solange kein Kontoauszug vorliegt, zieht das Programm den Anfangsstand
--           nach, wenn ältere Umsätze dazukommen – der Stand am Tag des Abgleichs bleibt, wie die
--           Bank ihn nennt.
--   status  'gilt' oder 'ueberholt' (der Anfangsstand wurde später aus einem anderen Abgleich
--           neu gerechnet; dieser passt seitdem nicht mehr und zählt nicht als Nachweis).
CREATE TABLE konto_abgleich (
    id         INTEGER PRIMARY KEY,
    konto_id   INTEGER NOT NULL REFERENCES konto(id),
    datum      TEXT NOT NULL,
    stand_cent INTEGER NOT NULL,
    -- 'hand' (im Konto eingetragen), 'anlegen' (beim Anlegen des Kontos), 'beispiel'
    herkunft   TEXT NOT NULL DEFAULT 'hand' CHECK (herkunft IN ('hand', 'anlegen', 'beispiel')),
    angelegt   TEXT NOT NULL,
    anker      INTEGER NOT NULL DEFAULT 0,
    status     TEXT NOT NULL DEFAULT 'gilt' CHECK (status IN ('gilt', 'ueberholt')),
    UNIQUE (konto_id, datum)
);
