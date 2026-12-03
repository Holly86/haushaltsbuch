-- Stand 28: Schritt 6 · Bankabruf (FinTS) und PSD2 ausgebaut (Entscheidung des Nutzers, siehe
-- docs/ENTSCHEIDUNGEN.md). Daten kommen nur noch über Kontoauszüge, Exporte, den beobachteten
-- Ordner, Paperless und von Hand.
--
-- Alte Haushaltsdateien öffnen sich weiter:
-- - Konten, die per FinTS oder PSD2 abgerufen wurden, gelten ab jetzt als „nur Kontoauszüge“.
--   (Die Prüfung der Spalte erlaubt die alten Werte weiter; das Programm schreibt sie nicht mehr.)
-- - Gespeicherte Zugangsdaten (Produktnummer, Benutzerkennung, Schlüssel des Dienstes, Sitzungen)
--   werden gelöscht. Gelöschter Inhalt wird dabei mit Nullen überschrieben.
-- - Umsätze, die früher per Abruf kamen, bleiben unverändert (Herkunft „abruf“ bleibt lesbar).
-- - Offene Aufgaben des Abrufs werden vom System als erledigt markiert.

PRAGMA secure_delete = ON;

UPDATE konto SET zugang = 'auszug' WHERE zugang IN ('fints', 'psd2');

DELETE FROM einstellung WHERE schluessel LIKE 'fints.%' OR schluessel LIKE 'psd2.%';

-- Nur der Abruf las und schrieb diese Tabellen.
DROP TRIGGER IF EXISTS bank_zugang_konto_geloescht;
DROP INDEX IF EXISTS bank_abruf_konto;
DELETE FROM bank_zugang;
DELETE FROM bank_abruf;
DELETE FROM psd2_zugang;
DROP TABLE IF EXISTS bank_zugang;
DROP TABLE IF EXISTS bank_abruf;
DROP TABLE IF EXISTS psd2_zugang;

UPDATE aufgabe
SET status = 'erledigt',
    erledigt = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    erledigt_durch = 'system'
WHERE status = 'offen' AND (art LIKE 'bankabruf.%' OR art LIKE 'psd2.%');

PRAGMA secure_delete = OFF;
