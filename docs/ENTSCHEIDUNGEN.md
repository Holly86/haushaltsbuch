# Entscheidungen

Getroffene Festlegungen mit Grund. Neue Einträge oben.

## Schritt 1 · AP3 Buchungen, Kategorien, Regeln (30.11.2026)

- **Herkunft jeder Kategorie** steht am Umsatz (`kategorie_herkunft`): von Hand > Umbuchung/Bargeld erkannt > Regel > aus Export übernommen > Vorschlag. Von Hand Gesetztes ändert keine Automatik. Regeln dürfen übernommene Export-Kategorien und Vorschläge ersetzen.
- **Vorschlag ohne KI:** Haben die letzten (mindestens zwei, höchstens drei) Buchungen derselben Gegenpartei dieselbe Kategorie, bekommt eine neue Buchung sie als „Vorschlag“ (blau). Sie zählt in den Summen unter dieser Kategorie, wird aber als Vorschlag gezeigt, bis jemand sie übernimmt.
- **Regelarten:** „Text enthält“ (auch Teil eines Wortes), „Gegenpartei ist“ (ganze Wörter, z. B. „Elektro Brandt“ passt auf „Elektro Brandt GmbH“), „IBAN der Gegenseite“. Gewinner: höherer Vorrang, dann IBAN vor Gegenpartei vor Text, dann längeres Muster, dann ältere Regel. Eine neue oder geänderte Regel wirkt sofort auch auf vorhandene, nicht von Hand zugeordnete Buchungen.
- **Regelvorschlag** nach 3 gleichen Handzuordnungen (Einstellung `kategorien.regelvorschlag_ab`). „Nein danke“ gilt dauerhaft für diese Gegenpartei und Kategorie.
- **Umbuchungspaar:** Gegenbetrag, anderes eigenes Konto, höchstens 3 Tage Abstand (Einstellung `kategorien.umbuchung_tage`, Grenze eingeschlossen), und mindestens eine Seite zeigt auf das Konto der anderen (IBAN, Kontoname im Text, Bank eines Kreditkartenkontos bzw. „Kreditkarte“, Geldautomat/Bargeld bei einem Bargeld-Konto). Ohne Gegenstück: IBAN eines eigenen Kontos → „Umbuchung“; Geldautomat ohne Bargeld-Konto → Kategorie „Bargeld“ (zählt als Ausgabe). Von Hand gelöste Paare verbindet die Automatik nie wieder.
- **Summen:** Zeitraum nach Buchungstag, beide Grenzen eingeschlossen. Einnahmen = Posten über null, Ausgaben = Posten unter null (mit Minus angezeigt). Je Kategorie netto (eine Erstattung senkt die Kategorie). Umbuchungen (Paare und Kategorie „Umbuchung“) zählen nirgends. Aufgeteilte Buchungen zählen nur über ihre Teile.
- **Person-Filter:** Ein Teil mit Person gehört dieser Person; sonst gilt der Besitzer des Kontos („gemeinsam“, wenn er keine Person ist).
- **Zusätzliche Standardkategorien** neben den festen Kennungen: „Haushalt“ (`haushalt`) und „Persönliches“ (`persoenliches`), weil der Beispielhaushalt sie braucht. Die Textkategorie „Betrieb Lena“ des Beispiels gilt als „Sonstige Einnahmen › Nebenverdienst“, bis es Betriebe gibt.
- **Vorschau (Browser):** Buchungsliste nur mit vorbereiteten Ansichten (aktueller Monat mit je einem Filter, Vormonat ohne Filter). Textsuche und kombinierte Filter zeigen dort einen ehrlichen Hinweis; Änderungen werden nicht gespeichert.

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
