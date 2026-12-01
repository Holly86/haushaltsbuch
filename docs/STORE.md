# Microsoft Store – Vorbereitung

Stand: 01.12.2026 (Schritt 4 · T5). **Nichts ist eingereicht.** Diese Datei hält fest, was geprüft ist, was Tauri kann und welche Schritte vor einer Einreichung fehlen.

## Zwei Wege in den Store

| Weg | Was Tauri kann | Was fehlt |
|---|---|---|
| **A · Win32-Installer verlinken** (EXE/MSI als „App mit Installer“ im Partner Center) | Tauri baut NSIS-`setup.exe` und MSI. Der Store verlangt: Installer offline (WebView2 eingebettet), still installierbar, signiert, Updates selbst erledigt. | Code-Signatur-Zertifikat; Ablage des Installers unter einer festen HTTPS-Adresse; Updates (Tauri-Updater oder neue Version im Partner Center). |
| **B · MSIX-Paket** | Tauri erzeugt **kein** MSIX. Möglich über Microsofts `winapp`-Werkzeug (Paketmanifest `Package.appxmanifest`, `winapp pack`) oder das MSIX Packaging Tool aus dem fertigen Programm. Der Store signiert MSIX selbst. | Paketmanifest pflegen (Name, Herausgeber, Version vierstellig), je Architektur ein Paket (x64, Arm64), Test unter Windows 11. |

**Empfehlung:** zuerst Weg A (geringster Aufwand, derselbe Installer wie auf GitHub). Weg B erst, wenn Paket-Identität gebraucht wird (z. B. Benachrichtigungen) – das Programm braucht sie heute nicht.

Quellen: Tauri-Dokumentation „Microsoft Store“ (v2.tauri.app/distribute/microsoft-store), Microsoft „winapp CLI – Tauri“ (learn.microsoft.com, windows/apps/dev-tools/winapp-cli/guides/tauri).

## Geprüft: schreibgeschützter Installationsort

Im Store (und bei MSIX ohnehin) ist der Programmordner schreibgeschützt. Das Programm schreibt **nichts** neben die EXE. Geprüft im Quelltext (Schreibzugriffe in `crates/kern/src` und `app/src-tauri/src`, Suche nach `fs::write`, `File::create`, `create_dir`, `OpenOptions`, `current_exe`, `resource_dir`, `current_dir`):

| Wohin | Wer | Pfad |
|---|---|---|
| Haushaltsdatei, Sperrdatei, SQLite-Hilfsdateien | `sitzung.rs`, `datei.rs`, `sperre.rs` | `Dokumente\Haushaltsbuch\` (oder `HHB_DATEI` für Tests) |
| Beispielhaushalt | `sitzung.rs` | `app_local_data_dir()` = `%LOCALAPPDATA%\de.haushaltsbuch.app\beispiel-<Prozess>` (beim Schließen gelöscht) |
| Belege zum Ansehen | `befehle/eingang.rs` | `%TEMP%` |
| Sicherung, Ansichtsfassung neben der Sicherung | `sicherung.rs`, `notfall.rs` | Ordner, den der Mensch wählt |
| Entwürfe, WISO-Übergabe, Ansichtsfassung | `befehle/schreiben.rs`, `befehle/betrieb.rs`, `befehle/notfall.rs` | Speichern-Dialog |
| WebView2-Profil | Tauri | `%LOCALAPPDATA%\de.haushaltsbuch.app\EBWebView` |

Es gibt keinen Zugriff auf `current_exe`, `resource_dir` oder das Arbeitsverzeichnis. Unter MSIX werden Schreibzugriffe auf `%LOCALAPPDATA%` in den Paketordner umgeleitet – das betrifft nur Beispielhaushalt und WebView2, nicht die Haushaltsdaten. `Dokumente` wird nicht umgeleitet: Der Haushalt sieht seine Datei weiter an der gewohnten Stelle („Der Haushalt weiß, wo seine Daten liegen“).

**Bei jeder neuen Funktion prüfen:** Schreibt sie eine Datei, dann nur in einen dieser Orte. Nie neben die EXE, nie relativ zum Arbeitsverzeichnis.

## Eingestellt (app/src-tauri)

- `tauri.conf.json`: `bundle.publisher` = „Haushaltsbuch-Mitwirkende“. Der Store lehnt einen Herausgeber gleich dem Produktnamen ab; ohne Angabe nähme Tauri „haushaltsbuch“ aus der Kennung `de.haushaltsbuch.app`. Gesetzt **vor** der ersten Veröffentlichung, weil der Herausgeber in die Registry-Schlüssel des Installers eingeht.
- `tauri.microsoftstore.conf.json`: WebView2 als Offline-Installer (Store-Pflicht). Der normale Installer lädt WebView2 nur bei Bedarf (`downloadBootstrapper`) und bleibt klein.
- `installMode: currentUser`: keine Administratorrechte nötig, Programm unter `%LOCALAPPDATA%\Haushaltsbuch`.
- Programmversion: eine Quelle (`Cargo.toml` des Arbeitsbereichs). Ein Test (`notfall::neuigkeiten`) prüft, dass `tauri.conf.json` dieselbe Version trägt.

## Schritte bis zur Einreichung (Weg A)

1. Entwicklerkonto im Microsoft Partner Center anlegen (Einzelperson oder Verein), App-Namen „Haushaltsbuch“ reservieren (falls belegt: Alternativname).
2. Code-Signatur-Zertifikat beschaffen; Signatur in `bundle.windows` (`certificateThumbprint`/`signCommand`) eintragen – **nicht** ins Repository, nur in der Bauumgebung (Geheimnis der CI).
3. Store-Symbole erzeugen: `npx tauri icon <quelle.png>` (erzeugt auch die Store-Logos).
4. Bauen: `npm run tauri build -- --no-bundle`, dann `npm run tauri bundle -- --bundles nsis --config src-tauri/tauri.microsoftstore.conf.json`.
5. Installer unter fester HTTPS-Adresse ablegen (z. B. GitHub-Release mit Versionsnummer im Pfad).
6. Im Partner Center: Installer-Adresse, Stillinstallation `/S` (NSIS), Architektur x64, Sprache Deutsch.
7. Datenschutzerklärung: Inhalt von `docs/DATENSCHUTZ.md` unter einer öffentlichen Adresse ablegen und verlinken; Kontaktadresse für Datenschutzfragen ergänzen.
8. Store-Eintrag: Beschreibung (Deutsch), Bildschirmfotos **nur aus dem Beispielhaushalt**, Altersfreigabe-Fragebogen, Kategorie „Finanzen“.
9. Updates: neue Version mit höherer Versionsnummer bauen, Installer an neuer Adresse ablegen, im Partner Center eintragen. Was ein Update mit den Daten macht, steht in `docs/ENTSCHEIDUNGEN.md` (Schritt 4 · T5).

## Offen

- Die Tauri-Vorlage des NSIS-Deinstallers wurde nicht auf einem Windows-PC durchgespielt (siehe `docs/ENTSCHEIDUNGEN.md`). Vor der ersten Veröffentlichung einmal: installieren, Haushalt anlegen, Update installieren, deinstallieren (mit und ohne „Anwendungsdaten löschen“) – die Haushaltsdatei muss jedes Mal bleiben.
- MSIX (Weg B) ist nur beschrieben, nicht ausprobiert.
