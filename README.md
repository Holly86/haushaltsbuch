# Haushaltsbuch

Ein privates Haushaltsbuch für Windows. Es zeigt jeden Morgen, was zu erledigen ist, wie viel Geld auf welchem Konto liegt und ob es bis zum nächsten Gehalt reicht.

**Stand:** Schritt 0 – Grundgerüst. Verschlüsselte Haushaltsdatei, Sperre gegen gleichzeitiges Öffnen, Sicherung und Rücksicherung, Kontenübersicht mit Rechenweg, Beispielhaushalt mit erfundenen Daten. Bankabruf, Eingang, Planung, Verträge und Steuern folgen in den nächsten Schritten.

## Grundsätze

- **Deine Daten bleiben bei dir.** Alles liegt in einer verschlüsselten Datei (`haushalt.hhb`) auf deinem PC. Ohne Passphrase ist sie nicht lesbar – auch für niemanden sonst. Die Passphrase lässt sich nicht wiederherstellen.
- **Keine echten Handlungen.** Das Programm überweist nichts, kündigt nichts und gibt keine Steuererklärung ab. Es schlägt vor; du entscheidest und handelst.
- **Jede Zahl ist nachvollziehbar.** Ein Klick auf „Wie gerechnet?“ zeigt den Rechenweg.
- **Sicherungen kannst du ohne das Programm öffnen.** Sie sind normale ZIP-Dateien mit AES-256-Verschlüsselung (zum Beispiel mit 7-Zip und deiner Passphrase). Darin liegen die Datenbank und alle Tabellen als CSV.

## Für eigene Bankzugänge

Wer das Programm für sich nutzt, richtet eigene Zugänge ein. Im Programm stehen **keine** Zugangsdaten:

- **FinTS (direkt zur Bank):** Die Produktnummer beantragt jeder selbst kostenlos bei der Deutschen Kreditwirtschaft und trägt sie unter *Einstellungen › Konten und Banken* ein.
- **PSD2-Dienst** (für Banken ohne FinTS): pro Konto einschaltbar, standardmäßig aus; Zugang ebenfalls selbst einrichten.
- **Import aus Apps** wie Finanzguru oder finanzblick per CSV.

## Entwickeln

Siehe [docs/ENTWICKLUNG.md](docs/ENTWICKLUNG.md) und die Regeln in [AGENTS.md](AGENTS.md).

## Lizenz

GNU General Public License, Version 3 oder später – siehe [LICENSE](LICENSE).
