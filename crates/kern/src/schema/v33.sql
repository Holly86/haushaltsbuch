-- Stand 33: Schritt 7 · Review 3 · Gruppe eines Vertrags (docs/ENTSCHEIDUNGEN.md).
--
-- Vertragsvorschläge und Vertragsliste teilen eine Gruppenliste (`vertraege::gruppe`). Die Art
-- eines Vertrags legt seine Gruppe fest (Kredit → Kredite und Finanzierungen …); für Miete, Strom
-- oder Gas gibt es keine eigene Art. Darum kann ein Vertrag seine Gruppe mitspeichern, z. B.
-- „wohnen“ für „Wohnen und Energie“. Leer = passend zur Art (wie bisher).
ALTER TABLE vertrag ADD COLUMN gruppe TEXT
    CHECK (gruppe IS NULL OR gruppe IN ('wohnen', 'versicherungen', 'kredite', 'abos', 'sonstiges'));
