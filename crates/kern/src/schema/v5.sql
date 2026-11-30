-- Stand 5: AP3 · Kategorien, Regeln, Aufteilen, Umbuchungen (docs/PLAN-SCHRITT-1.md).
-- Gilt für neue und für bestehende Dateien. Nichts wird doppelt angelegt.

-- ── Standardkategorien ──────────────────────────────────────────────────────
-- Feste Kennungen (Hauptkategorien) laut Plan; Unterkategorien heißen „<haupt>.<name>“.
CREATE TEMP TABLE standard_kategorie (
    kennung        TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    eltern_kennung TEXT,
    richtung       TEXT NOT NULL,
    sortierung     INTEGER NOT NULL
);

INSERT INTO standard_kategorie(kennung, name, eltern_kennung, richtung, sortierung) VALUES
    ('gehalt',                        'Gehalt',                       NULL,                'einnahme', 10),
    ('gehalt.sonderzahlung',          'Sonderzahlung',                'gehalt',            'einnahme', 1),
    ('kindergeld',                    'Kindergeld',                   NULL,                'einnahme', 20),
    ('unterhalt',                     'Unterhalt',                    NULL,                'einnahme', 30),
    ('erstattung',                    'Erstattungen',                 NULL,                'einnahme', 40),
    ('erstattung.krankenkasse',       'Krankenkasse',                 'erstattung',        'einnahme', 1),
    ('erstattung.versicherung',       'Versicherung',                 'erstattung',        'einnahme', 2),
    ('erstattung.steuer',             'Steuererstattung',             'erstattung',        'einnahme', 3),
    ('sonstige_einnahme',             'Sonstige Einnahmen',           NULL,                'einnahme', 50),
    ('sonstige_einnahme.nebenverdienst', 'Nebenverdienst',            'sonstige_einnahme', 'einnahme', 1),
    ('sonstige_einnahme.zinsen',      'Zinsen',                       'sonstige_einnahme', 'einnahme', 2),
    ('sonstige_einnahme.verkaeufe',   'Verkäufe',                     'sonstige_einnahme', 'einnahme', 3),
    ('sonstige_einnahme.geschenke',   'Geschenke erhalten',           'sonstige_einnahme', 'einnahme', 4),
    ('wohnen',                        'Wohnen',                       NULL,                'ausgabe',  110),
    ('wohnen.miete',                  'Miete',                        'wohnen',            'ausgabe',  1),
    ('wohnen.nebenkosten',            'Nebenkosten',                  'wohnen',            'ausgabe',  2),
    ('wohnen.reparatur',              'Reparatur',                    'wohnen',            'ausgabe',  3),
    ('wohnen.einrichtung',            'Einrichtung',                  'wohnen',            'ausgabe',  4),
    ('energie',                       'Energie',                      NULL,                'ausgabe',  120),
    ('energie.strom',                 'Strom',                        'energie',           'ausgabe',  1),
    ('energie.heizung',               'Heizung',                      'energie',           'ausgabe',  2),
    ('energie.wasser',                'Wasser',                       'energie',           'ausgabe',  3),
    ('lebensmittel',                  'Lebensmittel',                 NULL,                'ausgabe',  130),
    ('lebensmittel.supermarkt',       'Supermarkt',                   'lebensmittel',      'ausgabe',  1),
    ('lebensmittel.baecker_markt',    'Bäcker und Markt',             'lebensmittel',      'ausgabe',  2),
    ('haushalt',                      'Haushalt',                     NULL,                'ausgabe',  140),
    ('haushalt.drogerie',             'Drogerie',                     'haushalt',          'ausgabe',  1),
    ('haushalt.haushaltswaren',       'Haushaltswaren',               'haushalt',          'ausgabe',  2),
    ('mobilitaet',                    'Mobilität',                    NULL,                'ausgabe',  150),
    ('mobilitaet.tanken',             'Tanken',                       'mobilitaet',        'ausgabe',  1),
    ('mobilitaet.werkstatt',          'Werkstatt',                    'mobilitaet',        'ausgabe',  2),
    ('mobilitaet.bus_bahn',           'Bus und Bahn',                 'mobilitaet',        'ausgabe',  3),
    ('versicherungen',                'Versicherungen',               NULL,                'ausgabe',  160),
    ('versicherungen.haftpflicht_hausrat', 'Haftpflicht und Hausrat', 'versicherungen',    'ausgabe',  1),
    ('versicherungen.kfz',            'Kfz-Versicherung',             'versicherungen',    'ausgabe',  2),
    ('versicherungen.kranken',        'Krankenversicherung',          'versicherungen',    'ausgabe',  3),
    ('versicherungen.leben',          'Leben und Berufsunfähigkeit',  'versicherungen',    'ausgabe',  4),
    ('kredite',                       'Kredite und Raten',            NULL,                'ausgabe',  170),
    ('kredite.autokredit',            'Autokredit',                   'kredite',           'ausgabe',  1),
    ('kredite.ratenkredit',           'Ratenkredit',                  'kredite',           'ausgabe',  2),
    ('kredite.baufinanzierung',       'Baufinanzierung',              'kredite',           'ausgabe',  3),
    ('abos',                          'Abos',                         NULL,                'ausgabe',  180),
    ('abos.telefon',                  'Telefon',                      'abos',              'ausgabe',  1),
    ('abos.streaming',                'Streaming',                    'abos',              'ausgabe',  2),
    ('abos.zeitung',                  'Zeitung',                      'abos',              'ausgabe',  3),
    ('abos.mitgliedschaften',         'Mitgliedschaften',             'abos',              'ausgabe',  4),
    ('kinder',                        'Kinder',                       NULL,                'ausgabe',  190),
    ('kinder.kita_schule',            'Kita und Schule',              'kinder',            'ausgabe',  1),
    ('kinder.kleidung',               'Kinderkleidung',               'kinder',            'ausgabe',  2),
    ('kinder.spielzeug',              'Spielzeug',                    'kinder',            'ausgabe',  3),
    ('gesundheit',                    'Gesundheit',                   NULL,                'ausgabe',  200),
    ('gesundheit.apotheke',           'Apotheke',                     'gesundheit',        'ausgabe',  1),
    ('gesundheit.arzt',               'Arzt',                         'gesundheit',        'ausgabe',  2),
    ('freizeit',                      'Freizeit',                     NULL,                'ausgabe',  210),
    ('freizeit.restaurant',           'Restaurant',                   'freizeit',          'ausgabe',  1),
    ('freizeit.ausfluege',            'Ausflüge und Kino',            'freizeit',          'ausgabe',  2),
    ('freizeit.sport_verein',         'Sport und Verein',             'freizeit',          'ausgabe',  3),
    ('freizeit.buecher_medien',       'Bücher und Medien',            'freizeit',          'ausgabe',  4),
    ('freizeit.urlaub',               'Urlaub',                       'freizeit',          'ausgabe',  5),
    ('persoenliches',                 'Persönliches',                 NULL,                'ausgabe',  220),
    ('persoenliches.friseur',         'Friseur',                      'persoenliches',     'ausgabe',  1),
    ('persoenliches.kleidung',        'Kleidung',                     'persoenliches',     'ausgabe',  2),
    ('bargeld',                       'Bargeld',                      NULL,                'ausgabe',  230),
    ('sonstiges',                     'Sonstiges',                    NULL,                'ausgabe',  240),
    ('sonstiges.geschenke',           'Geschenke',                    'sonstiges',         'ausgabe',  1),
    ('sonstiges.gebuehren',           'Gebühren',                     'sonstiges',         'ausgabe',  2),
    ('sonstiges.spenden',             'Spenden',                      'sonstiges',         'ausgabe',  3),
    ('umbuchung',                     'Umbuchung',                    NULL,                'neutral',  900);

-- Gibt es schon eine gleichnamige Hauptkategorie ohne Kennung, bekommt sie die Kennung (statt einer zweiten).
UPDATE kategorie
SET kennung = (SELECT s.kennung FROM standard_kategorie s
               WHERE s.eltern_kennung IS NULL AND lower(s.name) = lower(trim(kategorie.name)))
WHERE kennung IS NULL AND eltern_id IS NULL
  AND EXISTS (SELECT 1 FROM standard_kategorie s
              WHERE s.eltern_kennung IS NULL AND lower(s.name) = lower(trim(kategorie.name))
                AND NOT EXISTS (SELECT 1 FROM kategorie k WHERE k.kennung = s.kennung));

INSERT INTO kategorie(name, eltern_id, richtung, kennung, sortierung)
SELECT s.name, NULL, s.richtung, s.kennung, s.sortierung
FROM standard_kategorie s
WHERE s.eltern_kennung IS NULL
  AND NOT EXISTS (SELECT 1 FROM kategorie k WHERE k.kennung = s.kennung);

-- Unterkategorien: gleicher Name unter derselben Hauptkategorie zählt als vorhanden.
UPDATE kategorie
SET kennung = (SELECT s.kennung FROM standard_kategorie s
               JOIN kategorie e ON e.kennung = s.eltern_kennung
               WHERE e.id = kategorie.eltern_id AND lower(s.name) = lower(trim(kategorie.name)))
WHERE kennung IS NULL AND eltern_id IS NOT NULL
  AND EXISTS (SELECT 1 FROM standard_kategorie s
              JOIN kategorie e ON e.kennung = s.eltern_kennung
              WHERE e.id = kategorie.eltern_id AND lower(s.name) = lower(trim(kategorie.name))
                AND NOT EXISTS (SELECT 1 FROM kategorie k WHERE k.kennung = s.kennung));

INSERT INTO kategorie(name, eltern_id, richtung, kennung, sortierung)
SELECT s.name, e.id, s.richtung, s.kennung, s.sortierung
FROM standard_kategorie s
JOIN kategorie e ON e.kennung = s.eltern_kennung
WHERE NOT EXISTS (SELECT 1 FROM kategorie k WHERE k.kennung = s.kennung);

DROP TABLE standard_kategorie;

-- ── Andere Schreibweisen für Kategorien ─────────────────────────────────────
-- Exporte (Finanzguru, Bank-CSV) und alte Dateien bringen Kategorien als Text mit.
-- Passt der Text zu keinem Kategorienamen, hilft diese Liste. Kleinbuchstaben.
CREATE TABLE kategorie_text (
    text         TEXT PRIMARY KEY,
    kategorie_id INTEGER NOT NULL REFERENCES kategorie(id)
);

INSERT OR IGNORE INTO kategorie_text(text, kategorie_id)
SELECT a.text, k.id
FROM (SELECT 'kredit' AS text, 'kredite' AS kennung
      UNION ALL SELECT 'kredite', 'kredite'
      UNION ALL SELECT 'kredite & raten', 'kredite'
      UNION ALL SELECT 'raten', 'kredite'
      UNION ALL SELECT 'erstattung', 'erstattung'
      UNION ALL SELECT 'umbuchungen', 'umbuchung'
      UNION ALL SELECT 'transfer', 'umbuchung'
      UNION ALL SELECT 'sparen', 'umbuchung'
      UNION ALL SELECT 'lohn', 'gehalt'
      UNION ALL SELECT 'gehalt & lohn', 'gehalt'
      UNION ALL SELECT 'versicherung', 'versicherungen'
      UNION ALL SELECT 'abo', 'abos'
      UNION ALL SELECT 'abonnements', 'abos'
      UNION ALL SELECT 'verträge & abos', 'abos'
      UNION ALL SELECT 'geschenke', 'sonstiges.geschenke'
      UNION ALL SELECT 'lebensmittel & getränke', 'lebensmittel'
      UNION ALL SELECT 'auto & mobilität', 'mobilitaet'
      UNION ALL SELECT 'freizeit & hobby', 'freizeit'
      UNION ALL SELECT 'bargeldabhebung', 'bargeld'
      UNION ALL SELECT 'sonstige einnahme', 'sonstige_einnahme'
      UNION ALL SELECT 'sonstige ausgaben', 'sonstiges') a
JOIN kategorie k ON k.kennung = a.kennung;

-- ── Regeln ──────────────────────────────────────────────────────────────────
-- „Wenn …, dann Kategorie“. Höherer Vorrang gewinnt; bei Gleichstand die genauere Art
-- (IBAN vor Gegenpartei vor Stichwort), dann das längere Muster, dann die ältere Regel.
CREATE TABLE regel (
    id           INTEGER PRIMARY KEY,
    art          TEXT NOT NULL CHECK (art IN ('stichwort', 'gegenpartei', 'iban')),
    muster       TEXT NOT NULL,
    kategorie_id INTEGER NOT NULL REFERENCES kategorie(id),
    vorrang      INTEGER NOT NULL DEFAULT 0,
    aktiv        INTEGER NOT NULL DEFAULT 1,
    -- Wie die Regel entstand: von Hand, aus „künftig immer so“, aus einem Regelvorschlag, Beispiel.
    herkunft     TEXT NOT NULL DEFAULT 'hand' CHECK (herkunft IN ('hand', 'korrektur', 'vorschlag', 'beispiel')),
    erstellt     TEXT NOT NULL
);

-- ── Umsätze: Herkunft der Zuordnung, Gegenseite, Umbuchungen ────────────────
-- Woher die Kategorie stammt. 'hand' wird von der Automatik nie überschrieben.
-- 'automatik' = Umbuchung oder Bargeld erkannt, 'uebernommen' = Text aus Export/alter Datei,
-- 'vorschlag' = aus früheren Buchungen derselben Gegenpartei (noch zu bestätigen).
ALTER TABLE umsatz ADD COLUMN kategorie_herkunft TEXT
    CHECK (kategorie_herkunft IN ('hand', 'regel', 'automatik', 'uebernommen', 'vorschlag'));
ALTER TABLE umsatz ADD COLUMN regel_id INTEGER REFERENCES regel(id);
-- IBAN der Gegenseite, falls die Quelle sie kennt (für Regeln und Umbuchungen).
ALTER TABLE umsatz ADD COLUMN gegen_iban TEXT;
-- Wie das Umbuchungspaar entstand: 'automatik', 'hand' oder 'geloest' (von Hand getrennt, nie wieder automatisch).
ALTER TABLE umsatz ADD COLUMN umbuchung_herkunft TEXT
    CHECK (umbuchung_herkunft IN ('automatik', 'hand', 'geloest'));
CREATE INDEX umsatz_datum ON umsatz(datum);

-- ── Aufteilen ───────────────────────────────────────────────────────────────
-- Ein aufgeteilter Umsatz zählt in Summen nur über seine Teile.
-- Die Teile haben dasselbe Vorzeichen wie der Umsatz und ergeben ihn centgenau.
CREATE TABLE umsatz_teil (
    id           INTEGER PRIMARY KEY,
    umsatz_id    INTEGER NOT NULL REFERENCES umsatz(id),
    betrag_cent  INTEGER NOT NULL,
    kategorie_id INTEGER REFERENCES kategorie(id),
    person_id    INTEGER REFERENCES person(id),
    notiz        TEXT NOT NULL DEFAULT '',
    sortierung   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX umsatz_teil_umsatz ON umsatz_teil(umsatz_id);

-- ── Textkategorien vorhandener Umsätze überführen ───────────────────────────
-- Reihenfolge: Name einer Hauptkategorie, andere Schreibweise, eindeutiger Name einer Unterkategorie.
UPDATE umsatz
SET kategorie_id = COALESCE(
        (SELECT k.id FROM kategorie k
         WHERE k.eltern_id IS NULL AND lower(k.name) = lower(trim(umsatz.kategorie))),
        (SELECT t.kategorie_id FROM kategorie_text t WHERE t.text = lower(trim(umsatz.kategorie))),
        (SELECT CASE WHEN COUNT(*) = 1 THEN MIN(k.id) END FROM kategorie k
         WHERE k.eltern_id IS NOT NULL AND lower(k.name) = lower(trim(umsatz.kategorie)))),
    kategorie_herkunft = 'uebernommen'
WHERE kategorie_id IS NULL AND kategorie IS NOT NULL AND trim(kategorie) <> ''
  AND COALESCE(
        (SELECT k.id FROM kategorie k
         WHERE k.eltern_id IS NULL AND lower(k.name) = lower(trim(umsatz.kategorie))),
        (SELECT t.kategorie_id FROM kategorie_text t WHERE t.text = lower(trim(umsatz.kategorie))),
        (SELECT CASE WHEN COUNT(*) = 1 THEN MIN(k.id) END FROM kategorie k
         WHERE k.eltern_id IS NOT NULL AND lower(k.name) = lower(trim(umsatz.kategorie)))) IS NOT NULL;
