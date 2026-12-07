-- Stand 39: Schritt 9 · Review 5 · Erstattung eines aufgeteilten Kaufs (docs/ENTSCHEIDUNGEN.md).
--
-- Die Sicht `erstattung_wirkung` bekommt den Betrag je Zeile (`betrag_cent`) und die Nummer des
-- Teils (`teil_nr`, 1, 2, … wie in der Aufteilung; 0 = nicht aufgeteilt). Bisher zählte eine
-- Gutschrift zu einem aufgeteilten Kauf immer ganz in einem Teil – eine volle Erstattung (größer
-- als jeder einzelne Teil) ließ sich deshalb nicht verbinden. Jetzt gilt:
--   - Teil gewählt: Die Gutschrift zählt ganz in diesem Teil.
--   - Kein Teil gewählt und die Gutschrift passt in den größten Teil: Sie zählt dort (wie bisher).
--   - Kein Teil gewählt und die Gutschrift ist größer als der größte Teil: Sie verteilt sich auf
--     alle Teile im Verhältnis ihrer Beträge (größter Teil zuerst, centgenau, Summe = Gutschrift).
-- Eine Gutschrift kann damit mehrere Zeilen haben. An den Tabellen ändert sich nichts.
DROP VIEW erstattung_wirkung;

CREATE VIEW erstattung_wirkung AS
WITH basis AS (
    SELECT e.gutschrift_umsatz_id AS umsatz_id,
           e.ausgabe_umsatz_id,
           a.datum        AS ausgabe_datum,
           a.konto_id     AS ausgabe_konto_id,
           a.kategorie_id AS ausgabe_kategorie_id,
           g.betrag_cent  AS gutschrift_cent,
           e.herkunft,
           (SELECT x.id FROM umsatz_teil x
             WHERE x.id = e.ausgabe_teil_id AND x.umsatz_id = a.id) AS gewaehlt,
           (SELECT x.id FROM umsatz_teil x WHERE x.umsatz_id = a.id
             ORDER BY abs(x.betrag_cent) DESC, x.sortierung, x.id LIMIT 1) AS groesster,
           (SELECT MAX(abs(x.betrag_cent)) FROM umsatz_teil x WHERE x.umsatz_id = a.id) AS groesster_cent,
           (SELECT SUM(abs(x.betrag_cent)) FROM umsatz_teil x WHERE x.umsatz_id = a.id) AS teile_cent
    FROM erstattung e
    JOIN umsatz g ON g.id = e.gutschrift_umsatz_id
    JOIN umsatz a ON a.id = e.ausgabe_umsatz_id
    WHERE g.gegenbuchung_id IS NULL
      AND NOT EXISTS (SELECT 1 FROM umsatz_teil x WHERE x.umsatz_id = g.id)
      AND a.gegenbuchung_id IS NULL
      AND NOT EXISTS (SELECT 1 FROM forderung_eingang f
                      WHERE f.umsatz_id = e.gutschrift_umsatz_id AND f.forderung_id IS NOT NULL)
),
teile AS (
    SELECT t.id, t.umsatz_id, t.kategorie_id, t.person_id, abs(t.betrag_cent) AS cent,
           (SELECT COUNT(*) FROM umsatz_teil y WHERE y.umsatz_id = t.umsatz_id
              AND (y.sortierung < t.sortierung OR (y.sortierung = t.sortierung AND y.id <= t.id))) AS nr,
           -- Summe der Teile bis einschließlich dieses Teils, größter zuerst.
           (SELECT SUM(abs(y.betrag_cent)) FROM umsatz_teil y WHERE y.umsatz_id = t.umsatz_id
              AND (abs(y.betrag_cent) > abs(t.betrag_cent)
                   OR (abs(y.betrag_cent) = abs(t.betrag_cent)
                       AND (y.sortierung < t.sortierung
                            OR (y.sortierung = t.sortierung AND y.id <= t.id))))) AS bis_hier
    FROM umsatz_teil t
)
-- Nicht aufgeteilt, Teil gewählt oder die Gutschrift passt in den größten Teil: eine Zeile.
SELECT b.umsatz_id, b.ausgabe_umsatz_id, b.ausgabe_datum, b.ausgabe_konto_id,
       t.id AS teil_id,
       CASE WHEN t.id IS NULL THEN b.ausgabe_kategorie_id ELSE t.kategorie_id END AS kategorie_id,
       t.person_id AS teil_person_id,
       b.herkunft,
       b.gutschrift_cent AS betrag_cent,
       COALESCE(t.nr, 0) AS teil_nr
FROM basis b
LEFT JOIN teile t ON t.id = COALESCE(b.gewaehlt, b.groesster)
WHERE b.groesster IS NULL OR b.gewaehlt IS NOT NULL OR b.gutschrift_cent <= b.groesster_cent
UNION ALL
-- Größer als der größte Teil: anteilig auf alle Teile (ganzzahlig über die laufende Summe).
SELECT b.umsatz_id, b.ausgabe_umsatz_id, b.ausgabe_datum, b.ausgabe_konto_id,
       t.id, t.kategorie_id, t.person_id, b.herkunft,
       b.gutschrift_cent * t.bis_hier / b.teile_cent
         - b.gutschrift_cent * (t.bis_hier - t.cent) / b.teile_cent AS betrag_cent,
       t.nr
FROM basis b
JOIN teile t ON t.umsatz_id = b.ausgabe_umsatz_id
WHERE b.groesster IS NOT NULL AND b.gewaehlt IS NULL AND b.gutschrift_cent > b.groesster_cent
  AND b.gutschrift_cent * t.bis_hier / b.teile_cent
        - b.gutschrift_cent * (t.bis_hier - t.cent) / b.teile_cent <> 0;
