# Entscheidungen

Getroffene Festlegungen mit Grund. Neue Einträge oben.

## Schritt 1 · AP2 Eingang (30.11.2026)

- **Kontoauszug-PDF: von selbst gebucht wird nur, wenn die Saldenprobe aufgeht.** Geht sie nicht auf (oder fehlen alter/neuer Kontostand), wurde das PDF vermutlich nicht vollständig gelesen. Dann wird nichts gebucht, sondern gefragt („Nicht buchen“ / „Trotzdem buchen“). „Trotzdem buchen“ bucht ohne Nachweis; die Abweichung bleibt als wichtige Aufgabe stehen. Grund: Anforderung C1 („gebucht, wenn die Saldenprobe aufgeht“) und kein Rückgängig in Schritt 1. Exporte (CSV, camt) werden weiter direkt gebucht.
- **Dieselbe Datei** wird über SHA-256 erkannt und nicht noch einmal verarbeitet. Derselbe Auszug als andere Datei wird aufgenommen (zweites Original), bucht aber nichts doppelt.
- **Konto von Hand gewählt:** Hat das gewählte Konto noch keine IBAN, wird die IBAN des Auszugs dort gemerkt, damit der nächste Auszug das Konto von selbst findet. Eine vorhandene IBAN wird nie überschrieben.
- **Rückfrage ohne Antwort abgehakt** heißt: ablegen, nichts buchen (Dokumentart = Sonstiges).
- **PDF-Text mit Lage der Wörter** (Crate `pdf-extract`, MIT): Soll und Haben stehen bei vielen Banken nur in verschiedenen Spalten; deshalb wird die Position jedes Worts ausgewertet statt nur der Textfluss. Keine Bankliste – erkannt werden übliche Schreibweisen (siehe `crates/kern/src/eingang/kontoauszug.rs`).
- **„Original öffnen“** schreibt eine unverschlüsselte Kopie in den Temp-Ordner (`haushaltsbuch-originale`); ältere Kopien werden vor jedem Öffnen entfernt. Größte Datei im Eingang: 50 MB (Originale liegen in jeder Sicherung).
- **Andere Dokumentarten** (Kassenbon, Rechnung, Garantieschein, Vertrag) werden in Schritt 1 nur abgelegt; das steht ehrlich im Ergebnissatz.

## Schritt 0 (30.11.2026)

- **Technik:** Tauri 2 (Rust-Kern + Oberfläche in WebView2), SQLite mit SQLCipher-Verschlüsselung. Grund: eine kleine Windows-Installation ohne lokalen Webserver oder offenen Port, Rechnen in einer typstrengen Sprache, gut von KI-Assistenten pflegbar.
- **Eine Datei je Haushalt** (`haushalt.hhb`), Passphrase nur im Kopf der Nutzer. Ohne Passphrase keine Wiederherstellung – darauf weist das Programm beim Anlegen hin.
- **Sperre statt gleichzeitiger Bearbeitung:** Nur ein PC bearbeitet; ein zweiter Start darf ansehen oder nach Rückfrage übernehmen. Lebenszeichen jede Minute, nach 3 Minuten ohne Lebenszeichen gilt die Sperre als vermutlich veraltet.
- **Sicherung als AES-256-ZIP** mit Datenbank und allen Tabellen als CSV, damit die Daten auch ohne das Programm lesbar bleiben (7-Zip). Aufbewahrung 7 tägliche, 4 wöchentliche, 12 monatliche.
- **Beispielhaushalt** mit festem Stichtag 30.11.2026, damit seine Zahlen stabil bleiben und Bildvergleiche funktionieren.
- **Zugangsdaten** (FinTS-Produktnummer, KI-Schlüssel) trägt jeder Nutzer selbst ein; sie liegen nur verschlüsselt in der Haushaltsdatei und nie in Sicherungs-CSVs oder im Code.
- **Lizenz** GPL-3.0-or-later; Repository zunächst privat.
- **Tauri auf 2.12 festgehalten** (Rust `tauri = "~2.12"`, npm `@tauri-apps/api` und `@tauri-apps/cli` `~2.12`): Tauri 2.13 nutzt eine neuere GTK-Bibliothek als das Dialog-Plugin, das lässt sich unter Linux (Tests in GitHub Actions) nicht zusammen bauen. Rust- und npm-Seite müssen dieselbe Unterversion haben, sonst bricht der Installer-Bau ab. Anheben, sobald `tauri-plugin-dialog` nachzieht – immer beide Seiten zusammen.
- **Bildvergleich mit kleiner Toleranz** (0,2 % der Pixel): Verschiedene Chrome-Versionen glätten Schrift minimal anders (gemessen bis 0,13 %).
