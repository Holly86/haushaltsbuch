# Entscheidungen

Getroffene Festlegungen mit Grund. Neue Einträge oben.

## Schritt 1, AP5 · Monatsplan und Liquidität (30.11.2026)

Annahmen, die die Anforderungen offen lassen – bitte widersprechen, wenn falsch:

- **Plan ↔ Ist automatisch:** gleiches Konto und gleiche Richtung, Datum ±7 Tage, Betrag ±10 % vom Plan oder vom offenen Rest. Passt der Erkennungstext des Postens (oder bei Umbuchungen der Name des anderen Kontos), zählt auch eine Teilzahlung oder ein geänderter Preis bis 150 % des Plans. Von Hand lässt sich alles zuordnen und lösen; von Hand Gelöstes ordnet die Automatik nicht wieder zu. Nach jeder Änderung am Plan werden die automatischen Zuordnungen neu gebildet.
- **Termin erledigt:** sobald eine Zahlung innerhalb der Toleranz liegt oder die Summe mindestens 90 % des Plans erreicht. Die Abweichung (Ist − Plan) bleibt sichtbar.
- **Budget:** zählt die Ausgaben seiner Kategorie (samt Unterkategorien) **auf seinem Konto**, nicht auf allen Konten – sonst würde z. B. Bargeld doppelt abgezogen (einmal beim Abheben, einmal beim Ausgeben). Was schon einen festen Posten erfüllt, zählt nicht ins Budget. In der Vorschau wird der Rest gleichmäßig auf die übrigen Tage des Monats verteilt.
- **Umbuchung im Plan:** ein Posten mit zwei Seiten (Abgang, Zugang); jede Seite wird von ihrer eigenen Buchung erfüllt.
- **Überfällig:** Ein fester, noch offener Termin wird 14 Tage lang für „heute“ erwartet, danach nicht mehr (im Monatsblatt bleibt er als überfällig stehen).
- **Summe „Haushaltskonten“:** alle aktiven Haushaltskonten außer Krediten. Rücklagen (zweckgebundenes Geld) kommen erst in Schritt 2 und sind noch nicht abgezogen.
- **Nächster sicherer Eingang:** die nächste fest geplante Einnahme (Gehalt, Kindergeld …); für ein einzelnes Konto auch der Zugang einer geplanten Umbuchung. „Frei“ ist der kleinste Stand der Linie „mit Sicherheit“ bis zum Tag davor, minus Mindestreserve (Summe) bzw. Untergrenze je Konto (neue Einstellung `plan.untergrenze_je_konto_cent`, Standard 0).
- **Engpass:** nur Girokonto, Tagesgeld, Betriebskonto. Vorschlag aufgerundet auf volle 50 €; Quelle ist ein Giro- oder Tagesgeldkonto, das in den ganzen 90 Tagen genug über seiner Untergrenze bleibt (Giro vor Tagesgeld). Eine Aufgabe je Konto und Engpasstag; „Anders lösen“ meldet denselben Engpass nicht erneut.
- **Bankarbeitstage:** nicht Samstag, Sonntag, Feiertag des Bundeslands, 24.12. und 31.12. Eine Überweisung braucht einen Bankarbeitstag. Feiertage nur einzelner Gemeinden zählen nicht; Mariä Himmelfahrt zählt für ganz Bayern.
- **Fester „Heute“-Tag** des Beispielhaushalts steht in der Datei (`plan.fester_tag`), damit auch `nach_dem_buchen` ohne Datumsangabe richtig prüft.
- **Rückfrage beim Ändern in der Tabelle** steht wie im Mockup direkt unter der Zeile, nicht mittig; mittig fragt nur das Löschen.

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
