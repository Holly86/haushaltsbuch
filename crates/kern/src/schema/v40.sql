-- Stand 40: Schritt 10 · V · Vergleich mit Durchschnittshaushalten.
-- Zu welchem Bereich der amtlichen Statistik (Destatis, Laufende Wirtschaftsrechnungen) eine
-- Kategorie zählt. NULL = Standard: für mitgelieferte Kategorien die Tabelle in
-- `kern::vergleich`, eigene Unterkategorien wie ihre Hauptkategorie, sonst „noch nicht zugeordnet“.
-- Werte: Kennung eines Bereichs (z. B. 'nahrung'), 'gesamt' (zählt nur in der Gesamtsumme)
-- oder 'nicht' (wird nicht verglichen: Sparen, Tilgung, Versicherungsbeiträge …).
ALTER TABLE kategorie ADD COLUMN vergleich_bereich TEXT;
