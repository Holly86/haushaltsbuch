# Regeln für die Arbeit an diesem Programm

Dieses Programm wird mit KI-Assistenten (Claude, Codex) gepflegt. Diese Datei gilt für jeden, der Code ändert – Mensch oder KI. Sie ist kurz gehalten; bei Zweifeln gilt die Anforderungsdatei.

## Worum es geht

Ein privates Haushaltsbuch für Windows: Konten, Buchungen, Liquidität, Verträge, Steuern eines Haushalts. Die Daten liegen verschlüsselt in einer Datei des Haushalts. Das Programm wird später auch anderen angeboten (GitHub, Lizenz GPL-3.0).

- Anforderungen: Die ausführliche Anforderungsdatei (`../Haushaltsbuch - Anforderungen Neustart.md`) liegt außerhalb des Repositorys und ist nicht öffentlich. Wer sie nicht hat, arbeitet nach dieser Datei und `docs/`.
- Aufbau: `crates/kern` (Rust: Daten, Rechnen, Sicherung – hier liegt die ganze Fachlogik), `app/src-tauri` (Programmfenster, reicht nur weiter), `app/src` (Oberfläche in React/TypeScript, zeigt nur an).
- Schnittstelle Oberfläche ↔ Kern: `app/src/vertrag.ts` und `app/src-tauri/src/befehle.rs`. Ändert sich ein Befehl, werden beide im selben Schritt angepasst.

## Unverhandelbar

1. **Keine echten Daten.** Kontoauszüge, Namen, IBAN, Beträge, Adressen echter Menschen gehören nicht in Code, Tests, Beispiele, Commit-Texte oder Screenshots. Nur erfundene Daten (Beispielhaushalt „Tom und Lena“). Der Commit-Prüfer (`.githooks/pre-commit`) sucht nach gültigen IBANs und Schlüsseln.
2. **Keine Zugangsdaten im Code.** API-Schlüssel, Tokens, Passwörter trägt jeder Nutzer selbst in den Einstellungen ein; sie liegen nur verschlüsselt in seiner Haushaltsdatei. Auch keine „Test-Schlüssel“ im Repository.
3. **Keine echten Handlungen.** Das Programm löst nie selbst Zahlungen, Vertragsänderungen oder Steuerabgaben aus. Es schlägt vor und formuliert; ausführen tut der Mensch.
4. **Geld nur in Cent.** Beträge sind `kern::Cent` (ganze Zahl). Keine Fließkommazahlen für Geld – nirgends, auch nicht in TypeScript.
5. **Eine Wahrheit je Zahl.** Jede angezeigte Zahl wird an genau einer Stelle in `crates/kern/src/rechnen.rs` (oder einem Nachbarmodul dort) berechnet und hat einen Rechenweg. Die Oberfläche rechnet und formatiert nichts; sie zeigt die fertigen Texte aus dem Kern. Jede angezeigte Kennzahl trägt `data-kennzahl="<schlüssel>"`, der Test „gleiche Zahl = gleicher Wert“ prüft das.
6. **Ehrlich über den Datenstand.** Fehlt ein Nachweis, steht „vorläufig“ dabei. Lieber eine Lücke zeigen als eine erfundene Zahl. Platzhalterseiten zeigen keine Fantasiezahlen.

## Gestaltung (verbindlich)

- Sprache: Deutsch, klar, ohne Fachjargon. Datum `30.11.2026`, Beträge `1.234,56 €`, Minus als `−`. Klartext statt Kennungen.
- Keine klassischen Textlinks. Navigation über die Seitenleiste (Menügruppen mit Unterseiten), Knöpfe, ganze Zeilen, Sprung-Knöpfe mit „→“.
- **Linie „Entwurf 2“** (seit Schritt 10 · B): warme Tinte auf gebrochenem Weiß, kantige Formen, Gliederung über Schrift und Linien statt über Kästen. Alle Farben, Schriften, Größen, Abstände, Schatten und Zeiten stehen als Variablen in `app/src/stil/farben-und-masse.css`; im übrigen CSS stehen keine festen Farbwerte.
- Aufbau: feste **Kopfleiste** oben (Marke, Haushalt, Kontext der Seite, „Suchen oder fragen“ mit Strg K, „+ Neu“, Haushaltsmenü), links die **Seitenleiste** mit auf- und zuklappbaren Menügruppen (`app/src/bereiche.ts`) – hell bzw. Tinte wie die Seite, Gruppenköpfe in der Titelschrift, die offene Seite mit rotem Quadrat –, rechts die Seite. Die Seite zeigt keine Reiter-Zeile; Reiter nur als kleiner Umschalter innerhalb einer Seite (Wörter, das gewählte mit rotem Strich).
- **Schriften** (liegen bei, `app/src/stil/schriften`, OFL – nie aus dem Netz laden): Bricolage Grotesque für Überschriften und große Zahlen, Instrument Sans für Text, JetBrains Mono für Beträge in Tabellen, Tastenkürzel und Etiketten. Kleinschrift mindestens 12 px; Großbuchstaben-Etiketten nur für echte Beschriftungen, nicht für Sätze.
- **Wenig gleichzeitig offen.** Lange Inhalte in aufklappbare Abschnitte (`teile/Abschnitt.tsx`, zu mit Kurzzeile „Titel · Status · Kennzahl“). Erklärsätze hinter ein „?“ (`teile/Hilfe.tsx`). Eine Kennzahl ist selbst anklickbar und öffnet den Rechenweg (`teile/Kennzahl.tsx`); kein eigener Knopf „Wie gerechnet?“ in Kacheln.
- **Hinweise in drei Stufen** (ein Baustein, `teile/Hinweis.tsx`): *Achtung* bleibt immer sichtbar; *Hinweis* ist eine Zeile mit „Mehr“ und „Verstanden“ (blendet je Haushalt aus, Schlüssel in `kern::hinweise::VERZEICHNIS`); *Erklärung* steht nur hinter „?“. Höchstens ein sichtbarer Erklärsatz je Seite. „vorläufig“ ist ein Zeichen an der Zahl mit Kurzinfo (`teile/Vorlaeufig.tsx`), kein Kasten. Nebenaktionen (Export …) stehen in einem Menü (`teile/MehrMenue.tsx`) statt als Reihe gesperrter Knöpfe.
- **Module** (Betrieb, Energie, Nebenkosten …) lassen sich ausblenden (System › Haushalt). Die Liste und was dazugehört steht nur in `kern::module`; neue Unterseiten, Aufgabenarten und „+ Neu“-Einträge eines Moduls dort eintragen.
- **Befehlsleiste** („Suchen oder fragen“, Strg K oder „/“): Suche, feste Befehle und Fragen in einem Fenster. Die Befehle stehen nur in `kern::befehlsleiste::BEFEHLE` (Name, Parameter mit Typ, Ziel); ein neuer Befehl wird dort eingetragen. Was Daten ändert, zeigt erst die Vorschau des Kerns, wird mit „Übernehmen“ ausgeführt und lässt sich über die Meldung zurücknehmen (Rückweg im Kern). Die KI wählt höchstens einen Befehl aus der Liste; Beträge und Tage stammen immer aus der Eingabe des Menschen.
- **Bearbeiten, Anlegen, Einstellungen und tiefere Ansichten im Dialog** (mittig, `teile/Dialog.tsx`; `Seitenpanel` öffnet ebenfalls als Dialog). Die Liste bleibt dahinter stehen. Echte Rückfragen ebenfalls mittig.
- **Rot** (`--rot`, `#C4122F`) ist die Marke: der **eine** Hauptknopf einer Seite oder eines Dialogs, „hier geht es weiter“ (Sprung-Knöpfe mit „→“, gewählte Seite, gewählter Umschalter) und der harte Schatten. Rot warnt nie und wertet nie – auch nicht in Diagrammen („teurer“). **Bernstein** (`--achtung`) ist die einzige Warn- und Achtungsfarbe, auch für Fehler. „Gut“ und „Info“ tragen keine Farbe: Tinte, unterschieden durch gefülltes oder leeres Quadrat.
- **Knöpfe** (`teile/Knopf.tsx`, Klassen `.knopf…`): Hauptknopf rot gefüllt, zweite Stufe mit Tinte gefüllt (`knopf--dunkel`), dritte umrandet, Text-Aktion ohne Rahmen (`knopf--text`, mit `knopf--weiter` rot). Kantig; beim Überfahren versetzt mit hartem Schatten – **nur bei Knöpfen**. Ruhend haben nur Fenster über der Seite (Dialog, Menü, Kalender) den harten Schatten. Gibt es ein Tastenkürzel, steht es im Knopf (`kuerzel`). Klickziele mindestens 44 px (kleine Knöpfe vergrößern nur ihre Klickfläche).
- Eingabefelder getönt mit Tintenstrich unten (`--flaeche-feld`), damit Änderbares sofort auffällt. Tabellen: Kopf als Etikett mit kräftiger Linie, Zeilen dicht (etwa 40 px), Beträge rechtsbündig in JetBrains Mono, sortierbar wo sinnvoll (`teile/Sortieren.tsx`).
- **Beträge**: Buchungen, Stände und feste Posten mit Cent; Schätzungen in ganzen Euro mit „etwa“; Budgets ohne Cent, wenn sie glatt sind („850 €“), sonst genau („850,50 €“) – überall, über `plan::plan_anzeige`. Die Texte kommen fertig aus dem Kern.
- **Diagramme** nehmen Achsen, Raster, Schrift und Farben aus `stil/diagramm.css` (`--dg-*`): Balken in Tinte, Rot nur als Zeiger (Hervorhebung, Vergleichsmarke), Warnen nur in Bernstein, laufende Zeiträume schraffiert.
- **Hineinsehen, Aktionen, Erklären** (seit Schritt 10 · B2a): Ein Wert im Drill-down führt per Klick tiefer (`kern::auswertung::drill`; die Zeilen einer Ebene ergeben genau ihre Summe); Aktionen stehen im Menü an der Zeile („…“ und Rechtsklick, `auswertung/AktionsMenue.tsx`) – welche es gibt, sagt der Kern. „Erklären lassen“ zeigt immer die Belege des Programms; die KI formuliert nur, jede ihrer Zahlen wird gegen die Belege geprüft, klein steht dabei „Zahlen vom Programm, Text von der KI“. Ein **Budget** ändert sich nur über `kern::plan::budget`: erst Vorschau (zeigt die Wirkung), dann „Übernehmen“, danach Meldung mit „Rückgängig“.
- **Bewegung** (`stil/bewegung.css`, `teile/bewegung.ts`): ruhig, 150–400 ms, auslaufend – Dialoge blenden mit leichter Skalierung ein, Abschnitte klappen weich auf, Abschnitte einer Seite erscheinen gestaffelt, „Verstanden“ blendet aus, Abgehaktes gleitet weg. **Zahlen zählen nie hoch**; die fertige Zahl aus dem Kern blendet nur ein. `prefers-reduced-motion` schaltet alles ab.
- Filter einer Seite (Zeitraum, Person, Betrieb, Jahr) stehen als Kontext in der Kopfleiste (`<ImKopf>`), nicht als eigene Filterzeile.
- Hell und dunkel; schmales Fenster ohne seitliches Überlaufen (Seitenleiste dann über ☰); Tastaturbedienung, Kontraste mindestens 4,5:1, Beschriftungen.
- Feste Menügruppen: Überblick (Start, Eingang), Geld, Plan, Verträge, Besitz, Steuern, System; dazu Hilfe. Jede Aufgabe hat **genau einen Ort**. Neue Funktion → Unterseite oder Abschnitt in einer bestehenden Gruppe; keine neuen Gruppen durch Anbauen.
- Offenes landet in **einer** Liste „Zu erledigen“ auf dem Start. Ein Vorgang hat einen Status, den alle Ansichten teilen. Rangfolge und Bündelung gleichartiger Punkte legt der Kern fest (`erfassen::zu_erledigen::Rang`, `buendeln`); der Start zeigt die fünf wichtigsten.

## So wird gearbeitet

- **Kleine, lauffähige Schritte.** Jeder Schritt endet mit grünen Tests und einem Programm, das startet.
- **Tests zuerst** für alles, was rechnet. Randfälle gezielt: heute, Wochenende, Monatswechsel, Stichtag inklusive.
- Abnahmefälle aus der Anforderungsdatei (Teil F5) werden als Tests mit dem Beispielhaushalt umgesetzt; Testname nennt die Nummer.
- Bei zweideutigen Anforderungen **nachfragen** statt still annehmen. Getroffene Annahmen in `docs/ENTSCHEIDUNGEN.md` festhalten.
- Einstellungen statt fester Werte, wo Haushalte verschieden sind (`crates/kern/src/einstellungen.rs`, jede mit Standardwert und Erklärung).
- Datenbank ändern nur über eine neue Datei `crates/kern/src/schema/vN.sql` und `SCHEMA_STAND` erhöhen. Alte Dateien müssen sich weiter öffnen lassen.
- Die KI rechnet keine Beträge. Ohne KI muss alles Rechnen weiter funktionieren.

## Befehle

```text
cargo test --workspace                      # alle Rust-Tests
HHB_NETZ_VERBOTEN=1 cargo test --workspace  # dasselbe; bricht ab, wenn ein Test ins Internet will
cargo clippy --workspace --all-targets      # muss ohne Warnung durchlaufen
cargo fmt --all
cd app && npm run test:ui                   # Oberflächentests mit Bildvergleich
cd app && npm run vorschau                  # Oberfläche im Browser mit Beispieldaten
cd app && npm run tauri dev                 # Programm starten (Windows)
cargo run -p kern --bin hhb -- vorschau-json app/public/vorschau-daten.json
```

Vor jedem Commit: Tests, Clippy, Format grün; Bildvergleich nur bewusst aktualisieren und die neuen Bilder ansehen.
