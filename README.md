# Haushaltsbuch

Ein privates Haushaltsbuch für Windows. Es zeigt jeden Morgen, was zu erledigen ist, wie viel Geld auf welchem Konto liegt und ob es bis zum nächsten Gehalt reicht.

**Stand:** Schritt 0 – Grundgerüst. Verschlüsselte Haushaltsdatei, Sperre gegen gleichzeitiges Öffnen, Sicherung und Rücksicherung, Kontenübersicht mit Rechenweg, Beispielhaushalt mit erfundenen Daten. Eingang, Planung, Verträge und Steuern folgen in den nächsten Schritten.

## Grundsätze

- **Deine Daten bleiben bei dir.** Alles liegt in einer verschlüsselten Datei (`haushalt.hhb`) auf deinem PC. Ohne Passphrase ist sie nicht lesbar – auch für niemanden sonst. Die Passphrase lässt sich nicht wiederherstellen.
- **Keine echten Handlungen.** Das Programm überweist nichts, kündigt nichts und gibt keine Steuererklärung ab. Es schlägt vor; du entscheidest und handelst.
- **Jede Zahl ist nachvollziehbar.** Ein Klick auf „Wie gerechnet?“ zeigt den Rechenweg.
- **Sicherungen kannst du ohne das Programm öffnen.** Sie sind normale ZIP-Dateien mit AES-256-Verschlüsselung (zum Beispiel mit 7-Zip und deiner Passphrase). Darin liegen die Datenbank und alle Tabellen als CSV.

## Woher die Umsätze kommen

Das Programm spricht nicht selbst mit der Bank. Umsätze kommen über:

- **Kontoauszüge** (PDF) – sie belegen den Kontostand.
- **Exporte** aus Bank oder App (CSV, camt, Excel), z. B. aus Finanzguru oder finanzblick.
- den **beobachteten Ordner**, **Paperless-ngx** oder **von Hand**.

Zugänge (KI-Schlüssel, Paperless-Token) richtet jeder selbst ein; im Programm stehen **keine** Zugangsdaten.

## Entwickeln

Siehe [docs/ENTWICKLUNG.md](docs/ENTWICKLUNG.md) und die Regeln in [AGENTS.md](AGENTS.md).

## Lizenz

GNU General Public License, Version 3 oder später – siehe [LICENSE](LICENSE).
