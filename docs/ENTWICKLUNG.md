# Entwickeln

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/kern` | Rust: Haushaltsdatei (SQLite mit SQLCipher), Rechnen, Sicherung, Sperre, Beispielhaushalt. Alle Fachlogik. |
| `app/src-tauri` | Rust: Programmfenster (Tauri 2). Reicht Befehle an den Kern weiter, hält die Sperre frisch, sucht nach Updates. |
| `app/src` | TypeScript/React: Oberfläche. Zeigt nur an, rechnet nichts. |
| `app/src/vertrag.ts` | Schnittstelle zwischen Oberfläche und Kern. |
| `werkzeuge/` | Commit-Prüfer, Versionsnummer, Release-Dateien, Prüfung der Dateinamen. |

Die Regeln für jede Änderung stehen in [`AGENTS.md`](../AGENTS.md).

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
git config core.hooksPath .githooks     # Commit-Prüfer vor jedem Commit (siehe unten)
cd app
npm install
npm run tauri dev                       # Programm mit Live-Neuladen starten
```

Der erste Bau dauert einige Minuten.

## Commit-Prüfer und private Wortliste

Das Repository ist öffentlich. Vor jedem Commit prüft `werkzeuge/geheimnis-pruefung.mjs` (eingeschaltet mit `git config core.hooksPath .githooks`) die vorgemerkten Dateien, ihre Namen **und den Commit-Text** auf:

- gültige IBANs (erfundene IBANs deshalb immer mit Prüfziffer `00` schreiben, z. B. `DE00 1234 5678 9012 3456 78`),
- Schlüssel und Zugangsdaten (API-Schlüssel, Tokens, private Schlüssel, der private Signaturschlüssel des Updaters),
- Wörter aus Ihrer **privaten Wortliste**.

Die private Wortliste enthält, was nur Sie kennen und nie öffentlich werden darf: echte Namen der Familie, Straße und Ort, Arbeitgeber, Bank, Kunden- und Vertragsnummern, Händler aus Ihren Kontoauszügen. Sie liegt **außerhalb des Repositorys**, damit sie nie versehentlich mit eingecheckt wird:

1. Datei `~/.haushaltsbuch-privat.txt` (unter Windows `%USERPROFILE%\.haushaltsbuch-privat.txt`), oder
2. Umgebungsvariable `HHB_PRIVAT_WORTE` – entweder der Pfad zu einer Datei oder die Wörter selbst, mit `;` getrennt.

Gibt es beide, gelten beide (dazu eine ältere `.geheim-liste.txt` im Repository, falls vorhanden; sie ist in `.gitignore`). Aufbau der Datei: je Zeile ein Eintrag, `#` leitet einen Kommentar ein. Vorlage: `.geheim-liste.beispiel.txt`.

```text
# Familie
Erika Beispiel
# Anschrift
Musterweg 5
Beispielstadt
# Arbeitgeber, Kundennummern (Teile genügen)
Beispiel-Werke
4711*
```

- Ein Eintrag passt als **ganzes Wort**, Groß-/Kleinschreibung egal; `ä` passt auch auf `ae` usw., ein Leerzeichen auch auf mehrere.
- `*` steht für beliebige Buchstaben oder Ziffern: `Muster*` passt auf „Musterweg“ und „Mustermann“.
- Die Ausgabe nennt nur Datei, Zeile und die **Nummer** des Eintrags, nie das Wort selbst.

```powershell
node werkzeuge/geheimnis-pruefung.mjs --liste    # Welche Listen werden gelesen, wie viele Einträge?
node werkzeuge/geheimnis-pruefung.mjs --alle     # Ganzes Repository prüfen (z. B. nach dem Anlegen der Liste)
```

Im Notfall (falscher Treffer) lässt sich ein Commit mit `git commit --no-verify` erzwingen – besser den Eintrag genauer fassen. Die Tests des Prüfers: `node --test werkzeuge/*.test.mjs` (laufen auch in GitHub Actions).

## Testen

```text
cargo test --workspace                  # Kern und Programmfenster
cargo clippy --workspace --all-targets
node --test werkzeuge/*.test.mjs        # Commit-Prüfer, Versionsnummer, Release-Dateien
cd app && npm run test:ui               # Oberfläche: Abläufe, „gleiche Zahl = gleicher Wert“, Bildvergleich
```

Bildvergleich bewusst aktualisieren: `npx playwright test --update-snapshots`, danach die neuen Bilder ansehen und mit einchecken.

## Prompts prüfen mit dem lokalen Modell

Alle Anweisungen an die KI liegen als Dateien unter `crates/kern/prompts/<name>.md` (Kopf mit Name, Version, Zweck, Ausgabeschema, Temperatur und Antwortlänge; darunter Rolle, Aufgabe, Eingabe, Ausgabe, Regeln, Beispiele). Zu jedem Prompt gibt es erfundene Fälle in `crates/kern/prompts/faelle/<name>.json`: Eingabe, erwartete Felder und eine Beispielantwort. **In diese Dateien gehören nur erfundene Daten.**

Der Prüfstand schickt die Fälle an ein Modell und zählt je Antwort: *lesbar* (JSON gefunden, auch hinter Denk-Text oder im Codeblock), *Schema* (Pflichtfelder da, Arten passen), *Zahlen* (jede Zahl der Antwort steht in der Eingabe), *Felder* (erwartete Felder getroffen) und die Dauer.

```powershell
# Anbindung nur über Umgebungsvariablen – nie im Code, nie in einer Datei des Repositorys.
$env:HHB_KI_ADRESSE = "http://localhost:11434/v1"   # Ollama; LM Studio: http://localhost:1234/v1
$env:HHB_KI_MODELL  = "deepseek-r1:14b"
# $env:HHB_KI_SCHLUESSEL = "…"                      # nur bei einem Anbieter im Internet
# $env:HHB_KI_ZEITLIMIT  = "600"                    # Sekunden je Auftrag (Standard 300)

cargo run -p kern --bin hhb -- ki-pruefen                                  # alle Prompts, je Fall einmal
cargo run -p kern --bin hhb -- ki-pruefen --prompt kategorisieren --wiederholen 5
cargo run -p kern --bin hhb -- ki-pruefen --ausgabe pruefung-deepseek.json  # Einzelheiten als JSON
cargo run -p kern --bin hhb -- ki-pruefen --attrappe                       # ohne Modell: eingebauter Test-Server
```

Die Ausgabe ist eine Tabelle je Prompt und die Datei `ki-pruefung.json` (im Arbeitsordner; nicht einchecken) mit jedem einzelnen Auftrag und seinen Beanstandungen – ohne die Antworten selbst und ohne Schlüssel.

```text
Prompt                 Aufträge  lesbar  Schema  Zahlen    Felder   Dauer Ø
kategorisieren v2            10   10/10   10/10   10/10     38/40   6210 ms
erklaeren v2                 10   10/10   10/10    9/10     10/10   3870 ms
Summe                        20   20/20   20/20   19/20     48/50
```

So liest man das: *lesbar* unter 100 % heißt meist „Antwort abgeschnitten“ oder „nur nachgedacht“ (Wartezeit oder Kontextlänge des Modells erhöhen). *Schema* oder *Felder* niedrig: Der Prompt ist für dieses Modell nicht eindeutig genug – Regel schärfen oder ein Beispiel ergänzen, **Version im Kopf erhöhen**, Zeile in `docs/ENTSCHEIDUNGEN.md` ergänzen und erneut laufen lassen (`--wiederholen 5` zeigt, wie stabil es ist). *Zahlen* unter 100 %: Das Modell rechnet oder erfindet – das Programm verwirft solche Antworten ohnehin, aber eine schärfere Regel spart Aufträge. Ein neuer Prompt braucht einen Eintrag in `ki/prompts.rs` und `ki/pruefstand.rs` und mindestens einen Fall; die Tests (`cargo test -p kern --lib ki::pr`) prüfen jede Beispielantwort sauber, unordentlich, ungültig und mit einer erfundenen Zahl.

Wie das Programm selbst schickt der Prüfstand einem lokalen Modell die Temperatur des Prompts, aber keine Antwortlänge (Denk-Modelle zählen ihr Nachdenken mit); einem Anbieter im Internet beides.

## Daten beim Entwickeln

- Standard-Speicherort: `Dokumente\Haushaltsbuch\haushalt.hhb`. Zum Ausprobieren eine andere Datei: Umgebungsvariable `HHB_DATEI` setzen.
- Der **Beispielhaushalt** („Tom und Lena“, erfundene Daten, Stand 30.11.2026) wird bei jedem Öffnen frisch erzeugt und beim Schließen gelöscht. Er berührt die echte Datei nie.
- Vorschau der Oberfläche im Browser ohne Programmfenster: `cd app && npm run vorschau`, dann z. B. `http://localhost:1420/?zustand=offen&seite=konten`. Updates nachspielen: `&update=neu` (auch `aktuell`, `fehler`, `nicht-eingerichtet`, `sicherung-fehlt`).
- Ändern sich Zahlen im Beispielhaushalt: `cargo run -p kern --bin hhb -- vorschau-json app/public/vorschau-daten.json`.

## Versionsnummer

Die Version steht an **einer** Stelle: `version` unter `[workspace.package]` in der `Cargo.toml` im Hauptordner. `app/src-tauri/tauri.conf.json` und `app/package.json` (samt `package-lock.json`) tragen dieselbe Nummer, weil Installer, Updater und npm sie dort lesen. Nie von Hand in einer Datei ändern, sondern:

```powershell
node werkzeuge/version.mjs              # zeigt die Version
node werkzeuge/version.mjs setzen 0.8.1 # trägt sie überall ein (Cargo.lock folgt beim nächsten cargo-Lauf)
node werkzeuge/version.mjs pruefen      # stimmen alle überein? (läuft auch in GitHub Actions)
```

Schema: `0.<Schritt>.<Nachbesserung>` – Schritt 8 beginnt mit 0.8.0, Korrekturen danach heißen 0.8.1, 0.8.2 …

## Installer bauen

`cd app && npm run tauri build` erzeugt unter `target\release\bundle\nsis\` einen Installer für den aktuellen Benutzer (keine Administratorrechte nötig). GitHub Actions baut ihn bei jedem Push mit (Ergebnis unter „Actions“ › Lauf › „Artifacts“). Dieser Bau braucht keinen Schlüssel; er erzeugt keine Update-Dateien.

Der Installer ist nicht mit einem Code-Signatur-Zertifikat signiert; Windows SmartScreen warnt deshalb beim ersten Start („Weitere Informationen“ › „Trotzdem ausführen“). Das ist etwas anderes als die Signatur für den Updater (unten): Diese prüft das Programm selbst, bevor es ein Update installiert.

## Updates veröffentlichen

Installierte Programme suchen beim Start (abschaltbar) und auf Knopfdruck unter System › Daten und Sicherung › Updates nach `https://github.com/Holly86/haushaltsbuch/releases/latest/download/latest.json`. Gibt es eine neuere Version, zeigen sie deren Neuigkeiten; auf Klick sichern sie die Haushaltsdatei, laden den Installer, **prüfen seine Signatur** mit dem öffentlichen Schlüssel aus `tauri.conf.json` und installieren ihn.

### Einmalig: Signaturschlüssel erzeugen

```powershell
cd app
npx tauri signer generate -w "$env:USERPROFILE\.tauri\haushaltsbuch.key"
```

Das fragt nach einem Passwort und legt zwei Dateien an: `haushaltsbuch.key` (privat) und `haushaltsbuch.key.pub` (öffentlich).

1. **Öffentlicher Schlüssel:** Inhalt von `haushaltsbuch.key.pub` (eine lange Zeile) in `app/src-tauri/tauri.conf.json` bei `plugins.updater.pubkey` eintragen – an Stelle des Platzhalters `OEFFENTLICHER-SCHLUESSEL-FEHLT …`. Committen.
2. **Privater Schlüssel:** Inhalt von `haushaltsbuch.key` auf GitHub als Secret `TAURI_SIGNING_PRIVATE_KEY` anlegen, das Passwort als `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Am besten in der Umgebung `release` (*Settings › Environments › release*, legt der erste Lauf auch selbst an): Dort lassen sich eine **Freigabe von Hand** (*Required reviewers*) und *Deployment branches and tags* „nur Tags `v*`“ einstellen. Dann wartet jeder Release vor dem Signieren auf einen Klick, und kein anderer Workflow kommt an das Secret. Ohne Umgebung geht auch *Settings › Secrets and variables › Actions*.
3. Die Schlüsseldatei an einem sicheren Ort aufheben (Passwortmanager, USB-Stick). **Geht der private Schlüssel verloren, können die installierten Programme keine Updates mehr annehmen** – dann hilft nur, die neue Version einmal von Hand zu installieren (mit neuem öffentlichem Schlüssel).

Der private Schlüssel kommt **nie** ins Repository, auch nicht als Test-Schlüssel; der Commit-Prüfer lehnt ihn ab. Solange der Platzhalter in `tauri.conf.json` steht, sagt das Programm „Updates sind nicht eingerichtet“ und der Veröffentlichen-Workflow bricht mit einem Hinweis ab.

### Je Version

1. Neuigkeiten in `docs/WAS-IST-NEU.md` **oben** als eigenen Abschnitt eintragen (`## Version 0.8.1 · Kurztitel`, darunter Punkte `- …`). Genau dieser Abschnitt wird Release-Text und erscheint im Programm unter „Neu in Version …“.
2. `node werkzeuge/version.mjs setzen 0.8.1`, dann `cargo check` (aktualisiert `Cargo.lock`), committen, pushen und warten, bis „Prüfen“ grün ist.
3. Tag setzen und pushen:
   ```powershell
   git tag v0.8.1
   git push origin v0.8.1
   ```
4. Der Workflow „Veröffentlichen“ (`.github/workflows/veroeffentlichen.yml`) läuft in zwei Jobs:
   - **bauen** (Windows, ohne jedes Secret): prüft Version, Tag und Schlüssel, installiert die Abhängigkeiten mit `npm ci --ignore-scripts` und baut mit `npm run tauri build` den gewöhnlichen Installer – ohne Signatur, ohne Zwischenspeicher. Der Installer geht als Artefakt an den zweiten Job.
   - **signieren** (frischer Linux-Rechner, Umgebung `release`): installiert in einem leeren Ordner **nur** die Tauri-CLI, in genau der Fassung und mit den Prüfsummen aus `app/package-lock.json` (`node werkzeuge/version.mjs signierer <ordner>`, dann `npm ci --ignore-scripts`). Der einzige Schritt mit dem privaten Schlüssel, „Signieren“, ruft nur `tauri signer sign --app-version <Version> <installer.exe>` auf; das schreibt `<installer.exe>.sig`. Danach (ohne Schlüssel) prüft `node werkzeuge/version.mjs signatur-pruefen <installer.exe>` die Signatur gegen den öffentlichen Schlüssel aus `tauri.conf.json` – wie es das installierte Programm tun wird –, `latest-json` schreibt `latest.json` (Version, Neuigkeiten, Download-Adresse, Inhalt der `.sig`), und es entsteht ein **Release-Entwurf** mit `Haushaltsbuch_0.8.1_x64-setup.exe`, `…setup.exe.sig` und `latest.json`.
5. Entwurf auf GitHub ansehen und **veröffentlichen**. Erst ab dann finden die Programme das Update (`releases/latest` zeigt nie auf Entwürfe).

Ein zweiter Lauf zum selben Tag ersetzt nur die Dateien eines Entwurfs; ist das Release schon veröffentlicht, bricht er ab. `latest.json` lässt sich zum Nachsehen auch lokal erzeugen: `node werkzeuge/version.mjs latest-json v0.8.1 <installer.exe> Holly86/haushaltsbuch` (neben dem Installer muss seine `.sig` liegen).

**Fremde Actions** sind in beiden Workflows auf eine vollständige Commit-SHA festgelegt, die Version steht im Kommentar (`uses: actions/checkout@<sha> # v4.4.0`). Neue Fassungen schlägt Dependabot vor (`.github/dependabot.yml`); vor dem Übernehmen den Änderungsverlauf der Action ansehen. Jeder Job bekommt nur die Rechte, die er braucht (`permissions`), nur der Signier-Job darf Releases anlegen.
