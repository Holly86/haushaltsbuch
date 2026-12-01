-- Stand 22: T4 · Kurse mit Beleg (Fremdwährung), siehe docs/PLAN-SCHRITT-4.md.
-- Nur dieses Arbeitspaket ändert diese Datei.

-- Ein Kurs je Währung, Tag und Herkunft. Der Kurs ist eine ganze Zahl: Euro je 1 Einheit der
-- Fremdwährung in Millionstel (0,92 € je US-Dollar = 920000). Keine Kommazahlen.
-- Herkunft „hand“: von Hand eingetragen, `quelle` nennt, woher er stammt (z. B. EZB-Referenzkurs).
-- Herkunft „export“: aus einem Umtausch in einem Export erkannt; `umsatz_id` zeigt auf die
-- Buchung in der Fremdwährung, `gegen_umsatz_id` auf die Euro-Seite. Wird eine der beiden
-- Buchungen gelöscht, verschwindet der Kurs mit seinem Beleg.
CREATE TABLE kurs (
    id               INTEGER PRIMARY KEY,
    waehrung         TEXT NOT NULL CHECK (length(waehrung) = 3 AND waehrung <> 'EUR'),
    tag              TEXT NOT NULL,
    euro_millionstel INTEGER NOT NULL CHECK (euro_millionstel > 0),
    herkunft         TEXT NOT NULL CHECK (herkunft IN ('hand', 'export')),
    quelle           TEXT NOT NULL CHECK (quelle <> ''),
    -- So wurde der Kurs eingegeben bzw. belegt, z. B. „1 € = 1,0870 USD“ oder „100,50 € für 107,20 USD“.
    eingabe          TEXT NOT NULL DEFAULT '',
    umsatz_id        INTEGER REFERENCES umsatz(id) ON DELETE CASCADE,
    gegen_umsatz_id  INTEGER REFERENCES umsatz(id) ON DELETE CASCADE,
    erfasst_am       TEXT NOT NULL,
    UNIQUE (waehrung, tag, herkunft)
);
CREATE INDEX kurs_waehrung_tag ON kurs(waehrung, tag);
