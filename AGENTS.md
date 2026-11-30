# Regeln für die Arbeit an diesem Programm

Dieses Programm wird mit KI-Assistenten (Claude, Codex) gepflegt. Diese Datei gilt für jeden, der Code ändert – Mensch oder KI. Sie ist kurz gehalten; bei Zweifeln gilt die Anforderungsdatei.

## Worum es geht

Ein privates Haushaltsbuch für Windows: Konten, Buchungen, Liquidität, Verträge, Steuern eines Haushalts. Die Daten liegen verschlüsselt in einer Datei des Haushalts. Das Programm wird später auch anderen angeboten (GitHub, Lizenz GPL-3.0).

- Anforderungen: `../Haushaltsbuch - Anforderungen Neustart.md` (liegt bewusst **nicht** im Repository, weil sie echte Namen enthält). Wer sie nicht hat, arbeitet nach dieser Datei und `docs/`.
- Aufbau: `crates/kern` (Rust: Daten, Rechnen, Sicherung – hier liegt die ganze Fachlogik), `app/src-tauri` (Programmfenster, reicht nur weiter), `app/src` (Oberfläche in React/TypeScript, zeigt nur an).
- Schnittstelle Oberfläche ↔ Kern: `app/src/vertrag.ts` und `app/src-tauri/src/befehle.rs`. Ändert sich ein Befehl, werden beide im selben Schritt angepasst.

## Unverhandelbar

1. **Keine echten Daten.** Kontoauszüge, Namen, IBAN, Beträge, Adressen echter Menschen gehören nicht in Code, Tests, Beispiele, Commit-Texte oder Screenshots. Nur erfundene Daten (Beispielhaushalt „Tom und Lena“). Der Commit-Prüfer (`.githooks/pre-commit`) sucht nach gültigen IBANs und Schlüsseln.
2. **Keine Zugangsdaten im Code.** FinTS-Produktnummer, API-Schlüssel, Passwörter trägt jeder Nutzer selbst in den Einstellungen ein; sie liegen nur verschlüsselt in seiner Haushaltsdatei. Auch keine „Test-Schlüssel“ im Repository.
3. **Keine echten Handlungen.** Das Programm löst nie selbst Zahlungen, Vertragsänderungen oder Steuerabgaben aus. Es schlägt vor und formuliert; ausführen tut der Mensch.
4. **Geld nur in Cent.** Beträge sind `kern::Cent` (ganze Zahl). Keine Fließkommazahlen für Geld – nirgends, auch nicht in TypeScript.
5. **Eine Wahrheit je Zahl.** Jede angezeigte Zahl wird an genau einer Stelle in `crates/kern/src/rechnen.rs` (oder einem Nachbarmodul dort) berechnet und hat einen Rechenweg. Die Oberfläche rechnet und formatiert nichts; sie zeigt die fertigen Texte aus dem Kern. Jede angezeigte Kennzahl trägt `data-kennzahl="<schlüssel>"`, der Test „gleiche Zahl = gleicher Wert“ prüft das.
6. **Ehrlich über den Datenstand.** Fehlt ein Nachweis, steht „vorläufig“ dabei. Lieber eine Lücke zeigen als eine erfundene Zahl. Platzhalterseiten zeigen keine Fantasiezahlen.

## Gestaltung (verbindlich)

- Sprache: Deutsch, klar, ohne Fachjargon. Datum `30.11.2026`, Beträge `1.234,56 €`, Minus als `−`. Klartext statt Kennungen.
- Keine klassischen Textlinks. Navigation über Knöpfe, Reiter, ganze Zeilen, Sprung-Knöpfe mit „→“.
- Rot (`#c4122f`) nur für „Achtung“ und den **einen** Hauptknopf eines Bereichs.
- Eingabefelder weiß. Bearbeiten im Seitenpanel, die Liste bleibt sichtbar. Echte Rückfragen mittig.
- Hell und dunkel; schmales Fenster ohne seitliches Überlaufen; Tastaturbedienung, Kontraste, Beschriftungen.
- Wenige Bereiche (Start, Eingang, Geld, Plan, Verträge, Besitz, Steuern; dazu KI und Automatik, Einstellungen). Jede Aufgabe hat **genau einen Ort**. Neue Funktion → erst prüfen, in welchen bestehenden Bereich sie gehört; keine neuen Menüpunkte durch Anbauen.
- Offenes landet in **einer** Liste „Zu erledigen“ auf dem Start. Ein Vorgang hat einen Status, den alle Ansichten teilen.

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
cargo clippy --workspace --all-targets      # muss ohne Warnung durchlaufen
cargo fmt --all
cd app && npm run test:ui                   # Oberflächentests mit Bildvergleich
cd app && npm run vorschau                  # Oberfläche im Browser mit Beispieldaten
cd app && npm run tauri dev                 # Programm starten (Windows)
cargo run -p kern --bin hhb -- vorschau-json app/public/vorschau-daten.json
```

Vor jedem Commit: Tests, Clippy, Format grün; Bildvergleich nur bewusst aktualisieren und die neuen Bilder ansehen.
