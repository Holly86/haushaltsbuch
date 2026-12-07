# Datenschutzerklärung – Haushaltsbuch

Stand: 07.12.2026 · gilt für das Programm „Haushaltsbuch“ (Windows), Version siehe Einstellungen › Daten und Sicherung.

Kurz: Das Haushaltsbuch ist ein Programm für den eigenen PC. Es hat **kein Benutzerkonto, keinen Server und keine Telemetrie**. Ihre Daten bleiben auf Ihrem PC und an den Orten, die Sie selbst wählen. Nur wenn Sie einen der unten genannten Dienste ausdrücklich einschalten, spricht das Programm mit diesem Dienst – und nur mit ihm.

## Wer ist verantwortlich?

Das Programm wird als freie Software (GPL-3.0) angeboten. Die Entwickler betreiben **keinen Dienst**, an den das Programm Daten schickt, und erhalten keine Daten von Ihnen. Für die Daten in Ihrer Haushaltsdatei sind Sie selbst verantwortlich. Wer das Programm im Microsoft Store anbietet, trägt dort seinen Namen und eine Kontaktadresse für Datenschutzfragen ein.

## Was das Programm speichert – und wo

| Was | Wo | Schutz |
|---|---|---|
| Haushaltsdatei (Konten, Buchungen, Verträge, Belege im Original, Einstellungen) | `Dokumente\Haushaltsbuch\haushalt.hhb` – im Programm unter Einstellungen › Daten und Sicherung sichtbar und mit „Ordner öffnen“ erreichbar | vollständig verschlüsselt (SQLCipher, AES-256) mit Ihrer Haushalts-Passphrase |
| Sperrdatei „gerade geöffnet“ (PC-Name, Windows-Benutzer, Uhrzeit) | neben der Haushaltsdatei | nicht verschlüsselt, enthält keine Haushaltsdaten |
| Zugangsdaten (KI-Schlüssel, Paperless-Token) | nur in der Haushaltsdatei | verschlüsselt; nie im Klartext angezeigt, nie in CSV-Dateien der Sicherung |
| Sicherungen | Ordner, den Sie wählen (USB-Stick, NAS) | ZIP mit AES-256 und Ihrer Passphrase |
| Ansichtsfassung (Notfall-HTML) | Ort, den Sie beim Speichern wählen; auf Wunsch neben der Sicherung | AES-256-GCM, Schlüssel aus Ihrer Passphrase (PBKDF2, 600.000 Durchläufe) |
| Zum Ansehen geöffnete Belege | Windows-Ordner für temporäre Dateien | unverschlüsselt, solange Sie sie ansehen; Windows räumt den Ordner auf |
| Beispielhaushalt (erfundene Daten) | Programmdaten-Ordner des Benutzers (`%LOCALAPPDATA%\de.haushaltsbuch.app`) | wird beim Schließen gelöscht |
| Technischer Zwischenspeicher der Programmoberfläche (WebView2), Darstellung je PC (hell/dunkel, Schriftgröße) | ebenda | für Haushaltsdaten nicht vorgesehen; die Oberfläche holt alle Zahlen bei Bedarf aus der verschlüsselten Datei |

Die Passphrase selbst wird **nirgends gespeichert**. Ohne sie lassen sich Haushaltsdatei, Sicherung und Ansichtsfassung nicht lesen – auch nicht von den Entwicklern.

## Wohin Daten gehen – nur auf Ihren Wunsch

Jede Verbindung nach außen hat einen eigenen Schalter und ist ab Werk **aus** – mit zwei Ausnahmen, die beide nichts aus dem Haushalt senden: die Suche nach Updates und der Abruf der Durchschnittszinsen der Bundesbank (siehe unten).

| Dienst | Schalter | Was gesendet wird | An wen |
|---|---|---|---|
| **KI-Anbieter** (z. B. ein Sprachmodell über eine OpenAI-kompatible Schnittstelle) | KI und Automatik › Anbindung: „KI verwenden“ (Standard: nein) | nur der einzelne Auftrag (z. B. Buchungstext zum Kategorisieren, Ausschnitt eines Dokuments), vorher **geschwärzt**: IBAN, Namen der Haushaltsmitglieder, Anschrift und eigene Begriffe werden ersetzt. Jeder Auftrag steht mit Kosten im Protokoll. Ein Monatsbudget begrenzt die Nutzung. | den Anbieter und die Adresse, die Sie eintragen, mit Ihrem eigenen Schlüssel |
| **Paperless-ngx** (eigener Dokumentenserver) | KI und Automatik › Paperless: „Dokumente aus Paperless abholen“ (Standard: nein) | Abfrage neuer Dokumente mit Ihrem Token; das Programm liest dort nur | Ihren eigenen Server |

Darüber hinaus:

- **Keine Telemetrie, keine Absturzberichte, keine Werbung, keine Nutzungsstatistik.**
- **Suche nach Updates:** Nach dem Öffnen des Haushalts fragt das Programm einmal bei GitHub die Datei `latest.json` des neuesten Releases ab (Schalter: System › Daten und Sicherung › Updates › „Beim Start nach Updates suchen“, Standard: ja; „Nach Updates suchen“ fragt auf Knopfdruck). Gesendet wird dabei nichts aus dem Haushalt – es ist ein gewöhnliches Herunterladen; GitHub sieht wie bei jedem Abruf Ihre IP-Adresse und die Programmkennung. Installiert wird nur auf Ihren Klick, nach einer Sicherung der Haushaltsdatei und nur, wenn die Signatur des Updates stimmt.
- **Durchschnittszinsen der Deutschen Bundesbank** (ab Version 0.9.0): Gibt es im Haushalt einen laufenden Kredit oder Ratenkauf mit Zins, holt das Programm höchstens einmal im Monat die öffentlichen Durchschnittszinsen der MFI-Zinsstatistik von `api.statistiken.bundesbank.de` (Schalter: System › Einstellungen › Berechnung › „Marktzinsen der Bundesbank automatisch abrufen“, Standard: ja; „Marktzinsen abrufen“ unter Verträge › Vergleichen fragt auf Knopfdruck). Gesendet werden nur die Schlüssel der öffentlichen Zeitreihen – kein Betrag, kein Zins, kein Name aus dem Haushalt. Die Bundesbank sieht wie bei jedem Abruf Ihre Internet-Adresse. Ohne Kredit mit Zins und im Beispielhaushalt geht nichts von selbst ins Netz.
- Die Oberfläche lädt nichts aus dem Internet (Schriften und Bilder sind im Programm enthalten). Die Ansichtsfassung verbietet sich per Inhaltsrichtlinie jeden Netzzugriff.
- Der Installer kann beim ersten Einrichten die Microsoft-Edge-WebView2-Laufzeit von Microsoft herunterladen, falls sie auf dem PC fehlt (bei Windows 10/11 meist schon vorhanden). Das ist ein Vorgang des Installers, nicht des Programms.
- Das Programm löst nie selbst Zahlungen, Vertragsänderungen oder Steuerabgaben aus. Entwürfe (z. B. Kündigungen) speichern Sie selbst; verschickt wird nichts.

## Ihre Rechte

Da die Daten nur bei Ihnen liegen, üben Sie Auskunft, Berichtigung und Löschung direkt im Programm bzw. an der Haushaltsdatei aus:

- **Auskunft/Übertragbarkeit:** jede Sicherung enthält alle Tabellen als CSV (ohne Geheimnisse) und alle Belege im Original; lesbar mit 7-Zip und der Passphrase.
- **Löschen:** Haushaltsdatei, Sicherungen und Ansichtsfassungen sind gewöhnliche Dateien; löschen Sie sie im Windows-Explorer. Das Deinstallieren des Programms löscht sie **nicht** (siehe `docs/ENTSCHEIDUNGEN.md`, Schritt 4 · T5).
- Für Daten, die Sie an einen eingeschalteten Dienst gesendet haben (z. B. den KI-Anbieter), gelten dessen Datenschutzbestimmungen; wenden Sie sich an diesen Anbieter.

## Änderungen

Ändert sich, was das Programm speichert oder sendet, steht das in „Was ist neu“ (Einstellungen › Daten und Sicherung) und in dieser Datei.
