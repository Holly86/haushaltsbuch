# Haushaltsbuch

Ein Haushaltsbuch für Windows, das mitdenkt: Es liest Kontoauszüge und Exporte Ihrer Bank, ordnet die Buchungen selbst zu, plant voraus und zeigt jeden Morgen, was zu erledigen ist – wie viel Geld auf welchem Konto liegt, ob es bis zum nächsten Gehalt reicht, welche Frist abläuft und welcher Vertrag sich ändern ließe.

Alle Daten bleiben auf Ihrem PC, in einer verschlüsselten Datei. Eine KI hilft auf Wunsch beim Zuordnen und Erklären – auch ein Modell auf dem eigenen Rechner. Gerechnet wird immer im Programm, nachvollziehbar bis zur einzelnen Buchung.

![Start mit dem Beispielhaushalt: Kontostände, frei bis zum nächsten Eingang, Engpass mit Vorschlag, Fristen](app/tests/ui/bilder/start.png)

*Alle Bilder zeigen den eingebauten Beispielhaushalt „Tom und Lena“ mit erfundenen Daten.*

## Ihre Daten bleiben bei Ihnen

- **Nur lokal, verschlüsselt.** Alles liegt in einer Haushaltsdatei auf Ihrem PC (oder einem Ordner Ihrer Wahl), verschlüsselt mit AES-256 (SQLCipher) und Ihrer Passphrase. Ohne Passphrase ist sie für niemanden lesbar – auch nicht für die Entwickler. Die Passphrase lässt sich nicht wiederherstellen.
- **Kein Konto, kein Server, keine Telemetrie.** Das Programm schickt nichts an die Entwickler. Nach außen spricht es nur mit Diensten, die Sie selbst einschalten (KI-Anbieter, Paperless-ngx), und – abschaltbar – mit GitHub, um nach einer neuen Version zu suchen. Dabei wird nichts aus dem Haushalt gesendet.
- **KI ist freiwillig.** Ohne KI funktioniert alles Rechnen, Planen und Zuordnen über Regeln und eingebautes Händlerwissen. Mit KI wählen Sie den Anbieter selbst – auch ein lokales Modell (z. B. Ollama oder LM Studio auf dem eigenen PC oder im Heimnetz), dann verlässt nichts Ihr Netz. An Anbieter im Internet geht nur der einzelne Auftrag, vorher geschwärzt (IBAN, Namen, Anschrift); jeder Auftrag steht mit Kosten im Protokoll.
- **Keine echten Handlungen.** Das Programm überweist nichts, kündigt nichts und gibt keine Steuererklärung ab. Es schlägt vor und formuliert; ausführen tun Sie.
- **Sicherungen ohne das Programm lesbar.** Eine Sicherung ist ein ZIP-Archiv mit AES-256 und Ihrer Passphrase (zu öffnen z. B. mit 7-Zip), darin die Datenbank, alle Tabellen als CSV und alle Belege im Original. Dazu gibt es eine verschlüsselte „Ansichtsfassung“ als HTML-Datei für den Notfall.

Ausführlich: [docs/DATENSCHUTZ.md](docs/DATENSCHUTZ.md).

## Was es kann

| Bereich | Funktionen |
|---|---|
| **Überblick** | Start mit „Zu erledigen“ (Engpässe, Fristen, neue Lastschriften, Rückfragen), Eingang für Kontoauszüge, Belege und Exporte, Auswertungen mit Fragen in eigenen Worten („Was haben wir dieses Jahr für Tanken ausgegeben?“) |
| **Geld** | Konten (Giro, Tagesgeld, Kreditkarte, Bargeld, Fremdwährung), Buchungen mit automatischer Kategorie, Aufteilen, Umbuchungen zwischen eigenen Konten, Vorschau der Kontostände mit Engpass-Warnung, Monatsabschluss centgenau |
| **Plan** | Monatsblatt mit Budgets, Rücklagen für Jahreszahlungen, „Was wäre wenn“, Sparziele |
| **Verträge** | Verträge aus den Buchungen erkennen, Fristen und Kündigungsentwürfe, Versicherungen und Kredite vergleichen, Wächter für Preisänderungen, Erstattungen |
| **Besitz** | Gegenstände mit Garantie und Rückgabefrist, Belege, Zählerstände (auch per Foto), Nebenkostenabrechnung prüfen |
| **Steuern** | Steuermappe je Person und Jahr, Betriebe mit Einnahmen-Überschuss-Rechnung, Übergabe an WISO |
| **System** | KI und Automatik (Regeln, Schwellen, Protokoll, Rücknahme), Anbindungen (KI, Paperless-ngx, beobachteter Ordner), Sicherung, Updates |

Umsätze kommen über **Kontoauszüge** (PDF, sie belegen den Kontostand), **Exporte** aus Bank oder Finanz-App (CSV, camt, Excel), einen **beobachteten Ordner**, **Paperless-ngx** oder **von Hand**. Einen direkten Bankabruf gibt es bewusst nicht. Jede Zahl lässt sich anklicken und zeigt ihren Rechenweg; fehlt ein Nachweis, steht „vorläufig“ dabei.

![Vorschau der Kontostände für 90 Tage mit Engpass und Vorschlag](app/tests/ui/bilder/vorschau.png)

![Auswertung „Ausgaben nach Kategorie“](app/tests/ui/bilder/auswertung-ring.png)

![Verträge mit Fristen und Wächtern](app/tests/ui/bilder/vertraege.png)

## Installieren

1. Unter [Releases](https://github.com/Holly86/haushaltsbuch/releases/latest) die Datei `Haushaltsbuch_<Version>_x64-setup.exe` herunterladen.
2. Starten. Installiert wird für den aktuellen Benutzer, ohne Administratorrechte. Windows SmartScreen warnt beim ersten Mal, weil der Installer nicht mit einem Zertifikat signiert ist: „Weitere Informationen“ › „Trotzdem ausführen“.
3. Beim ersten Start einen Haushalt anlegen (Name und Passphrase) – oder erst den **Beispielhaushalt** ansehen; er wird beim Schließen wieder gelöscht und berührt Ihre Daten nicht.

Voraussetzung: Windows 10 oder 11 (64 Bit). WebView2 ist dort meist schon vorhanden; sonst lädt der Installer es von Microsoft.

**Updates:** Das Programm sucht nach dem Öffnen des Haushalts einmal nach einer neuen Version (abschaltbar unter System › Daten und Sicherung › Updates). Installiert wird nur auf Klick: Vorher sichert es die Haushaltsdatei, dann prüft es die Signatur des Updates und startet neu. Die Haushaltsdatei bleibt, wo sie ist, und wird beim ersten Öffnen auf den neuen Stand gebracht.

![Updates unter System › Daten und Sicherung](app/tests/ui/bilder/update-verfuegbar.png)

## Entwickeln

Das Programm besteht aus einem Rust-Kern (`crates/kern`: Daten, Rechnen, Sicherung – die ganze Fachlogik), dem Programmfenster mit [Tauri 2](https://tauri.app) (`app/src-tauri`) und einer Oberfläche in React/TypeScript (`app/src`), die nur anzeigt.

```text
cargo test --workspace          # Kern und Programmfenster
cd app && npm install
npm run vorschau                # Oberfläche im Browser mit dem Beispielhaushalt
npm run tauri dev               # Programm starten (Windows)
```

Einrichten, Tests, Commit-Prüfer, Versionen und Veröffentlichen: [docs/ENTWICKLUNG.md](docs/ENTWICKLUNG.md). Die verbindlichen Regeln für jede Änderung – auch für KI-Assistenten – stehen in [AGENTS.md](AGENTS.md); getroffene Entscheidungen in [docs/ENTSCHEIDUNGEN.md](docs/ENTSCHEIDUNGEN.md), Neuigkeiten je Version in [docs/WAS-IST-NEU.md](docs/WAS-IST-NEU.md).

Beiträge sind willkommen. Bitte nur erfundene Daten in Code, Tests, Bildern und Commit-Texten – nie echte Kontoauszüge, Namen oder IBANs.

## Lizenz

Freie Software unter der GNU General Public License, Version 3 oder später – siehe [LICENSE](LICENSE).

Mitgelieferte Schriften (`app/src/stil/schriften`, jeweils SIL Open Font License 1.1, Lizenztexte liegen im selben Ordner): Bricolage Grotesque (© The Bricolage Grotesque Project Authors), Instrument Sans (© The Instrument Sans Project Authors), JetBrains Mono (© The JetBrains Mono Project Authors). Das Programm lädt keine Schriften aus dem Netz.
