# Schritt 1 · Daten rein, Geld im Griff

Ziel: Am Ende von Schritt 1 kommt ein Haushalt ohne Excel durch den Monat. Kontoauszüge und Exporte landen über den Eingang ohne Doppelte im richtigen Konto. Buchungen haben Kategorien. Offenes steht in **einer** Liste „Zu erledigen“, und die Vorschau zeigt, ob das Geld bis zum nächsten Gehalt reicht.

Reihenfolge laut Anforderungen: Dokument rein → Konto/Buchungen → Start „Zu erledigen“ → Liquidität.

## Annahmen für Schritt 1 (bitte widersprechen, wenn falsch)

| Thema | Festlegung in Schritt 1 | Später |
|---|---|---|
| Originale | liegen verschlüsselt **in der Haushaltsdatei** (Tabelle `dokument`) und in jeder Sicherung unter `originale/` | – |
| Kontoauszug-PDF | nur PDFs **mit Textebene**, beliebige Bank über allgemeine Erkennung + Saldenprobe | Scans/Fotos per Texterkennung (Windows-eigene OCR), Paperless |
| Exporte | camt.053 (XML), allgemeines CSV mit Spaltenerkennung, Profile für Finanzguru, finanzblick, DKB, Sparkasse, Commerzbank, N26, Revolut | weitere nach echten (geschwärzten) Beispieldateien |
| KI | in Schritt 1 **aus**: alles muss ohne KI funktionieren (Regeln, Muster, Rückfragen) | Teil E |
| Bankabruf FinTS/PSD2 | nicht in Schritt 1 | eigener Schritt |
| Belegarten außer Auszug/Export | werden aufgenommen und mit Rückfrage „Welche Art?“ abgelegt | Besitz, Betrieb, Verträge |
| Rücklagen, Budgets, Szenarien | nicht in Schritt 1 | Schritt 2 |
| Feiertage für Bankarbeitstage | gerechnet je Bundesland (Einstellung `kalender.bundesland`, Standard NI) | – |

## Arbeitspakete

| AP | Inhalt | Wer | Abnahmefälle |
|---|---|---|---|
| AP0 | Fundament: gemeinsame Tabellen, Kontoauszug-Struktur, Aufgaben, Haken, Dateigerüste | Zusammenführung | – |
| AP1 | Import von Exporten und **dieselbe Buchung über mehrere Quellen** erkennen | Unteragent (Opus) | 1 (erweitert) |
| AP2 | **Eingang**: Datei rein, Original speichern, Art erkennen, Kontoauszug-PDF lesen und buchen | Unteragent (Fable) | 1, 2, 4 (Dokumentart) |
| AP3 | **Buchungen**: Liste mit Filter, Kategorien, Regeln, Aufteilen, Umbuchungen | Unteragent (Opus) | 6, 7 |
| AP4 | **Zu erledigen**, **+ Neu** (von Hand erfassen), **Konten und Banken** verwalten | Unteragent (Opus) | 4 (Ein-Klick-Antwort) |
| AP5 | **Monatsplan** und **Liquidität** (Vorschau, frei bis zum Eingang, Engpass) | Unteragent (Fable) | 8, 9, 12, 20 |
| AP6 | Zusammenführen, Vorschaudaten, Bildvergleich, unabhängige Prüfung, Push | Zusammenführung | alle oben |

AP1–AP5 laufen gleichzeitig, jedes in einer eigenen Arbeitskopie (git worktree, eigener Zweig).

## Wem welche Datei gehört

Jedes Paket ändert **nur seine eigenen Dateien**. Gemeinsame Dateien haben markierte Plätze je Paket; dort nur **hinzufügen**, nichts Bestehendes umbauen.

| | AP1 Import | AP2 Eingang | AP3 Buchungen | AP4 Aufgaben/Erfassen | AP5 Plan/Liquidität |
|---|---|---|---|---|---|
| Kern-Module (`crates/kern/src/`) | `import.rs` (+ `import/`) | `eingang.rs` (+ `eingang/`) | `kategorien.rs` (+ `kategorien/`) | `erfassen.rs` (+ `erfassen/`) | `plan.rs`, `prognose.rs` (+ Ordner), `ansicht::start` nur Kennzahl ergänzen |
| Datenbank | `schema/v3.sql` | `schema/v4.sql` | `schema/v5.sql` | `schema/v6.sql` | `schema/v7.sql` |
| Beispielhaushalt | `beispiel/import.rs` | `beispiel/eingang.rs` | `beispiel/kategorien.rs` | `beispiel/aufgaben.rs` | `beispiel/plan.rs` |
| Vorschaudaten | `vorschau_daten/import.rs` | `…/eingang.rs` | `…/kategorien.rs` | `…/aufgaben.rs` | `…/plan.rs` |
| Tauri-Befehle | `befehle/import.rs` | `befehle/eingang.rs` | `befehle/buchungen.rs` | `befehle/aufgaben.rs` | `befehle/plan.rs` |
| Vertrag (TS) | `vertrag/import.ts` | `vertrag/eingang.ts` | `vertrag/buchungen.ts` | `vertrag/aufgaben.ts` | `vertrag/plan.ts` |
| Vorschau (TS) | `vorschau/import.ts` | `vorschau/eingang.ts` | `vorschau/buchungen.ts` | `vorschau/aufgaben.ts` | `vorschau/plan.ts` |
| Seiten/Teile (TS) | `teile/ImportZuordnung.tsx` | `seiten/Eingang.tsx`, `teile/Ablage.tsx` | `seiten/Buchungen.tsx`, `seiten/KategorienUndRegeln.tsx` | `teile/ZuErledigen.tsx`, `teile/NeuDialog.tsx`, `seiten/KontenUndBanken.tsx`, `teile/Seitenleiste.tsx` (Zähler) | `seiten/Plan.tsx`, `seiten/Vorschau.tsx` |
| Neue Unterordner frei | `app/src/import/` | `app/src/eingang/` | `app/src/buchungen/` | `app/src/aufgaben/` | `app/src/plan/` |

Gemeinsame Dateien mit markierten Plätzen (nur in der eigenen Zeile/dem eigenen Block ergänzen):
- `app/src-tauri/src/lib.rs` – Befehlsliste, Block `// ── APn … ──`
- `crates/kern/src/einstellungen.rs` – `DEFINITIONEN`, Block `// ── APn … ──`
- `crates/kern/Cargo.toml`, `app/package.json` – neue Abhängigkeiten nur, wenn nötig; im Bericht nennen
- `app/src/stil/oberflaeche.css` – **nicht ändern**; eigene Stile in `app/src/<paket>/<name>.css` und dort importieren. Fehlt ein allgemeiner Baustein, im Bericht vorschlagen.

**Nicht ändern** (gehört AP0/AP6): `datei.rs`, `auszug.rs` (außer AP1, siehe unten), `aufgaben.rs`, `buchungen.rs`, `rechnen.rs`, `sicherung.rs`, `beispiel/mod.rs`, `vertrag.ts`, `vorschau.ts`, `App.tsx`, `Geld.tsx`, `Einstellungen.tsx`, `bereiche.ts`, `api.ts`, `ansicht.ts`, Bildvergleichs-Bilder anderer Pakete.

## Gemeinsame Bausteine aus AP0

- **`auszug::Auszug`** – Zwischenform jedes Auszugs/Exports (Konto-Hinweis, Zeitraum, Anfangs-/Endsaldo, Umsätze). **`auszug::buchen(h, konto_id, &Auszug, &Herkunftsangabe)`** schreibt Umsätze: Dubletten per Fingerabdruck mit Anzahl (Abnahmefall 1), Saldenprobe, Nachweis, Aufgabe bei Abweichung. AP1 darf die Erkennung in `auszug.rs` verfeinern (Signaturen bleiben).
- **`auszug::konto_finden`** – Konto über IBAN (ohne Prüfziffer-Prüfung) oder Name.
- **`buchungen::nach_dem_buchen(h, &ids)`** – nach **jedem** Buchen aufrufen (Auszug, Export, von Hand). Ruft `kategorien::nach_dem_buchen` (AP3) und `plan::nach_dem_buchen` (AP5).
- **`aufgaben`** – `melden` (Schlüssel verhindert Doppelte), `erledigen`, `erledigen_per_schluessel`, `offene`, `beantworten`. Die `art` beginnt mit dem Modul (`eingang.dokumentart`, `import.konto_zuordnen`, `kategorien.regelvorschlag`, `plan.engpass` …); `beantworten` gibt die Antwort an `<modul>::aufgabe_beantwortet` weiter und erledigt die Aufgabe danach.
- **`import::erkennen` / `import::lesen`** – Gerüst, das AP2 schon aufruft; AP1 füllt es.
- Tabellen aus `schema/v2.sql`: `kategorie` (mit fester `kennung` für Standardkategorien), `dokument` (Original als BLOB, Hash eindeutig), `herkunft`, `aufgabe`; neue Spalten an `konto` und `umsatz`.
- Oberfläche: `datenGeaendert()` aus `ansicht.ts` nach jeder Änderung aufrufen – alle offenen Ansichten laden neu (gleiche Zahl überall). `useAnsicht(befehl)` für Befehle ohne Argumente. Reiter mit `VERFUEGBAR = true` in der eigenen Seitendatei freischalten.
- Sicherung nimmt automatisch **alle Tabellen** und alle Originale mit. Geheimnisse gehören nur in `einstellung` mit `geheim = 1`.

Feste Kennungen der Standardkategorien (legt AP3 an, andere dürfen sich darauf verlassen):
`gehalt`, `kindergeld`, `unterhalt`, `erstattung`, `sonstige_einnahme`, `wohnen`, `energie`, `lebensmittel`, `mobilitaet`, `versicherungen`, `kredite`, `abos`, `kinder`, `gesundheit`, `freizeit`, `bargeld`, `umbuchung`, `sonstiges`.

## AP1 · Import und Dubletten

1. `import::erkennen`/`lesen` für: **camt.053** (XML, ISO 20022), **allgemeines CSV** (Trennzeichen, Zeichensatz UTF-8/Windows-1252, Kopfzeile, deutsche Zahlen und Daten selbst erkennen), Profile nach Kopfzeile: **Finanzguru**, **finanzblick**, **DKB**, **Sparkasse (CSV-CAMT)**, **Commerzbank**, **N26**, **Revolut** (je Währung ein Auszug). Exporte mit mehreren Konten → je Konto ein `Auszug`.
2. Unbekanntes CSV: Spaltenvorschlag zurückgeben (Datum, Betrag, Gegenpartei, Zweck, ggf. Konto) und zum Bestätigen anbieten (`teile/ImportZuordnung.tsx`, wird von AP2 im Eingang gezeigt). Bestätigte Zuordnung je Kopfzeile merken (`schema/v3.sql`).
3. **Dieselbe Buchung aus mehreren Quellen** (Bank-CSV, Finanzguru, PDF-Auszug) nur einmal: gleiches Konto und Betrag, Datum ±3 Tage (Buchungstag/Wertstellung), ähnlicher Text; Vormerkung wird durch die gebuchte ersetzt; ein Kontoauszug macht vorhandene Umsätze zu „nachgewiesen“. Zwei echte gleiche Käufe bleiben zwei. In `auszug::buchen` verfeinern.
4. Konto nicht gefunden → Aufgabe `import.konto_zuordnen` mit Ein-Klick-Antworten (vorhandene Konten + „Neues Konto“). Nach der Antwort wird gebucht.
5. Tests: je Format eine **erfundene** Beispieldatei in `crates/kern/tests/daten/` (IBANs mit Prüfziffer `00`), Abnahmefall 1 über drei Quellen, Kodierung, Vormerkungen.

## AP2 · Eingang

1. `eingang::aufnehmen(h, inhalt, dateiname)` → Original speichern (SHA-256; dieselbe Datei zweimal = Hinweis „schon da“), Art erkennen, verarbeiten, Ergebnis am Dokument speichern.
2. Art ohne KI: Export (→ `import`), **Kontoauszug-PDF** (Textebene lesen), sonst Rückfrage `eingang.dokumentart` mit Ein-Klick-Antworten (Kontoauszug, Kassenbon, Rechnung, Garantieschein, Vertrag/Versicherung, Sonstiges) – Abnahmefall 4.
3. **Kontoauszug beliebiger Bank** aus PDF-Text: IBAN, Zeitraum, alter/neuer Kontostand (übliche Schreibweisen, Soll/Haben, S/H, „−“), Umsatzzeilen mit Folgezeilen. Nur buchen, wenn das Konto gefunden ist; die Saldenprobe entscheidet über „nachgewiesen“ (Abnahmefall 2). Mindestens drei erfundene Layouts als Test-PDFs (Erzeuger-Skript in `werkzeuge/testdaten/`).
4. Oberfläche **Eingang** nach Mockup `Eingang`: Ablegen per Ziehen **auf jeder Seite** (`teile/Ablage.tsx`, im Programm über Tauri-Ereignis mit Dateipfaden, in der Vorschau über den Browser), „Dateien wählen“, Liste der Dokumente mit Status und Ergebnissatz, Rückfragen direkt an der Zeile, „Original öffnen“ (temporäre Datei, Standardprogramm).
5. Konto unbekannt → Aufgabe wie AP1 (`eingang.konto_zuordnen`).

## AP3 · Buchungen, Kategorien, Regeln

1. Standardkategorien (Liste oben, mit Unterkategorien) beim Anlegen und per Migration für bestehende Dateien; Textkategorien des Beispielhaushalts in `kategorie_id` überführen; nichts doppelt anlegen.
2. **Regeln** (Stichwort/Gegenpartei/IBAN → Kategorie), angewendet in `kategorien::nach_dem_buchen`; „künftig immer so“ beim Korrigieren; nach 3 gleichen Handzuordnungen Regelvorschlag als Aufgabe `kategorien.regelvorschlag`.
3. **Umbuchungen** zwischen eigenen Konten automatisch als Paar (`gegenbuchung_id`), auch Kreditkartenausgleich und Bargeldabhebung; zählen nicht als Ausgabe (Abnahmefall 6).
4. **Aufteilen** auf Kategorien/Personen, centgenau (Abnahmefall 7, `Cent::aufteilen`).
5. Summen je Kategorie und Zeitraum mit Rechenweg (für AP5 und den späteren Monatsabschluss).
6. Oberfläche **Geld › Buchungen** nach Mockup `Buchungen` (Filter Konto/Zeitraum/Kategorie/Person/Text, Suche, Seitenpanel zum Ändern), **Einstellungen › Kategorien und Regeln**. Eine Sammelaufgabe „n Buchungen ohne Kategorie“.

## AP4 · Zu erledigen, + Neu, Konten und Banken

1. Karte **Zu erledigen** auf dem Start: wichtige rot, Fälligkeit, Ein-Klick-Antworten (`aufgaben::beantworten`), Sprung zum Bezug („→“), erledigt verschwindet. Zähler in der Seitenleiste.
2. Selbst erzeugte Aufgaben: Konto ohne Nachweis seit über 35 Tagen („Kontoauszug fehlt“), Konto ohne IBAN bei Zugang Auszug/Import.
3. **+ Neu** von überall: Buchung (auch Bargeld), Umbuchung zwischen eigenen Konten (Bargeldabhebung), Konto. Weitere Einträge sichtbar als „folgt“. Nach dem Buchen `buchungen::nach_dem_buchen`.
4. **Einstellungen › Konten und Banken** nach Mockup `Bankzugang`/`Quellen`: Liste, anlegen, ändern (Name, Bank, IBAN, Art, Besitzer, Währung, Zugang, Anfangsdatum/-saldo, Haushaltskonto), auflösen (bleibt für alte Buchungen). FinTS/PSD2 als „folgt“.

## AP5 · Monatsplan und Liquidität

1. **Planposten** (`schema/v7.sql`): Name, Konto, Kategorie, Richtung, Betrag, Rhythmus (monatlich, vierteljährlich, halbjährlich, jährlich, einmalig), Fälligkeitstag, ab/bis, Betragsänderung ab Datum, Ausnahme für einen Monat (ändert Folgemonate nur nach ausdrücklicher Übernahme), Gehaltsmerkmal je Person.
2. **Plan ↔ Ist** in `plan::nach_dem_buchen`: gebuchte Zahlungen erfüllen Planposten ganz oder teilweise; offen bleibt nur der Rest.
3. **Prognose** in `prognose.rs`: 90 Tage tageweise je Konto und 12 Monatsendstände, **real** (Gehalt 100 %) und **mit Sicherheit** (Einstellung `rechnen.gehaelter_prozent`, Standard 90 %). Start = `rechnen::kontostand` (Abnahmefall 20). Ein gebuchter Eingang ersetzt beide Erwartungen (8).
4. **Frei bis zum nächsten Eingang** (Mindestreserve `rechnen.mindestreserve_cent`; Eingang am selben Tag zählt nicht als vorher frei, 9) als Kennzahl auf dem Start; **niedrigster Saldo mit Datum** (12); **Engpass** mit Umbuchungsvorschlag (Quelle, Ziel, Betrag, spätester Termin in Bankarbeitstagen) als Aufgabe `plan.engpass`. Herkunft jedes Werts sichtbar (gebucht, geplant, geschätzt).
5. Oberfläche **Plan** (Monatsblatt, in der Tabelle bearbeitbar, Mockup `Monatsblatt`) und **Geld › Vorschau** (Mockup `Vorschau`). Beispiel-Plan zu den Beispielumsätzen (Gehälter, Miete, Strom, Versicherung jährlich …).

## Regeln für alle Pakete

- `AGENTS.md` gilt vollständig (keine echten Daten, nur Cent, eine Rechenstelle, Rechenweg, Deutsch ohne Jargon, Gestaltungsregeln).
- Tests zuerst für alles, was rechnet; Abnahmefälle als Tests mit Nummer im Namen.
- Fertig heißt: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run build`, `npm run test:ui` grün; neue Bildvergleiche für die eigenen Seiten angesehen; Commit(s) auf dem eigenen Zweig; kurzer Bericht.
- Bei gleichzeitiger Arbeit: `CARGO_TARGET_DIR=/home/claude/cargo-ziel`, eigener `VORSCHAU_PORT`, `PW_WORKERS=1`.

## Danach (Schritt 2, Vorschlag)

Rücklagen und Budgets, Monatsabschluss, Verträge und Wächter (Abnahmefälle 10, 13, 16, 17), Besitz mit Kassenbon (3), Betrieb/EÜR (5, 14), Szenarien (15), Erstattungen (11), Texterkennung für Scans und Fotos, Paperless.

## Ergebnis (30.11.2026)

Alle fünf Pakete sind zusammengeführt (Zweig `integration` → `main`). Rust-Tests, Clippy, Oberflächentests mit Bildvergleich grün; das echte Programmfenster unter Linux durchgeklickt (Start, Geld › Buchungen, Geld › Vorschau, Plan, Eingang).

Beim Zusammenführen festgelegt:
- **Ein Sicherungspunkt-Helfer** `Haushalt::schritt()` für alles, was ganz oder gar nicht passieren muss – schachtelbar (Rückfrage beantworten → buchen).
- **Exporte im Eingang** laufen über den Eingang (eine Rückfrage `eingang.konto_zuordnen` am Dokument); `import::einlesen` mit `import.konto_zuordnen` bleibt für Exporte ohne Dokument.
- **Entfernen** eines Umsatzes nur über `buchungen::umsatz_entfernen` (räumt Gegenbuchung, Quellenzeilen, Aufteilung mit ab).
- **Sprünge** „→“ über `app/src/springen.ts`; die Zielseite liest `?reiter=` und `?id=`.

Offen für Schritt 2 (zusätzlich zur Liste oben):
- Echte, geschwärzte Exporte je Bank prüfen (Profile sind nach öffentlicher Beschreibung gebaut; Finanzguru/finanzblick am unsichersten), Finanzguru-Excel.
- `AuszugUmsatz` um die IBAN der Gegenseite ergänzen (Spalte `umsatz.gegen_iban` gibt es, wird beim Einlesen noch nicht gefüllt).
- Budgets zählen auch Kategorie-**Vorschläge** mit (z. B. Bäckerei am 30.11.); entscheiden, ob nur bestätigte Kategorien zählen.
- Geld › Buchungen und Eingang lesen `?id=` noch nicht (Sprung landet auf der Seite, nicht auf dem Eintrag).
- Vorschau-Beispieldaten (`vorschau-daten.json`, ~600 KB) nicht ins fertige Programm bündeln.
- Szenarien „Was wäre, wenn“, Rücklagen, Monatsabschluss.
