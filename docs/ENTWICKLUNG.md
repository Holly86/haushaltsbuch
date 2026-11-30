# Entwickeln

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/kern` | Rust: Haushaltsdatei (SQLite mit SQLCipher), Rechnen, Sicherung, Sperre, Beispielhaushalt. Alle Fachlogik. |
| `app/src-tauri` | Rust: Programmfenster (Tauri 2). Reicht Befehle an den Kern weiter, hält die Sperre frisch. |
| `app/src` | TypeScript/React: Oberfläche. Zeigt nur an, rechnet nichts. |
| `app/src/vertrag.ts` | Schnittstelle zwischen Oberfläche und Kern. |
| `werkzeuge/` | Geheimnis-Prüfung für Commits. |

## Einrichten unter Windows (einmalig)

In einer PowerShell:

```powershell
winget install --id Git.Git
winget install --id Rustlang.Rustup
winget install --id OpenJS.NodeJS.LTS
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id StrawberryPerl.StrawberryPerl
winget install --id NASM.NASM
```

Perl und NASM braucht nur der allererste Bau der verschlüsselten Datenbank (SQLCipher mit eingebautem OpenSSL); danach ist alles zwischengespeichert. WebView2 ist in Windows 10/11 bereits enthalten.

Danach im Repository:

```powershell
git config core.hooksPath .githooks     # Geheimnis-Prüfung vor jedem Commit
copy .geheim-liste.beispiel.txt .geheim-liste.txt   # echte Namen eintragen, die nie in den Code dürfen
cd app
npm install
npm run tauri dev                       # Programm mit Live-Neuladen starten
```

Der erste Bau dauert einige Minuten.

## Testen

```text
cargo test --workspace                  # Kern und Programmfenster
cargo clippy --workspace --all-targets
cd app && npm run test:ui               # Oberfläche: Abläufe, „gleiche Zahl = gleicher Wert“, Bildvergleich
```

Bildvergleich bewusst aktualisieren: `npx playwright test --update-snapshots`, danach die neuen Bilder ansehen und mit einchecken.

## Daten beim Entwickeln

- Standard-Speicherort: `Dokumente\Haushaltsbuch\haushalt.hhb`. Zum Ausprobieren eine andere Datei: Umgebungsvariable `HHB_DATEI` setzen.
- Der **Beispielhaushalt** („Tom und Lena“, erfundene Daten, Stand 30.11.2026) wird bei jedem Öffnen frisch erzeugt und beim Schließen gelöscht. Er berührt die echte Datei nie.
- Vorschau der Oberfläche im Browser ohne Programmfenster: `cd app && npm run vorschau`, dann z. B. `http://localhost:1420/?zustand=offen&seite=konten`.
- Ändern sich Zahlen im Beispielhaushalt: `cargo run -p kern --bin hhb -- vorschau-json app/public/vorschau-daten.json`.

## Installer bauen

`cd app && npm run tauri build` erzeugt unter `target\release\bundle\nsis\` einen Installer für den aktuellen Benutzer (keine Administratorrechte nötig). GitHub Actions baut ihn bei jedem Push mit (Ergebnis unter „Actions“ › Lauf › „Artifacts“).

Der Installer ist nicht signiert; Windows SmartScreen warnt deshalb beim ersten Start („Weitere Informationen“ › „Trotzdem ausführen“). Eine Signatur ist für die Weitergabe an andere später geplant.
