# Entscheidungen

Getroffene Festlegungen mit Grund. Neue Einträge oben.

## Schritt 2 · P5 KI und Automatik (30.11.2026)

Annahmen, die die Anforderungen offen lassen – bitte widersprechen, wenn falsch:

- **Standard ist aus.** Bereit ist die KI erst mit „ein“, Modell und Schlüssel (ein Dienst auf diesem PC, `http://localhost…`, braucht keinen Schlüssel). Adressen müssen sonst mit `https://` beginnen. Es gibt kein voreingestelltes Modell.
- **Anbindung:** `POST <adresse>/chat/completions` mit `response_format: json_object` (Crate `ureq` mit rustls, kein OpenSSL zur Laufzeit). Tests sprechen nie mit einem echten Anbieter: Attrappe über `ki::mit_anbieter` oder ein Testserver auf 127.0.0.1.
- **Kosten** werden in Tausendstel Cent (ganze Zahl) je Auftrag gespeichert, weil ein Auftrag oft weniger als 1 Cent kostet; die Monatssumme wird auf ganze Cent **aufgerundet**. Preise trägt der Nutzer in Cent je 1 Million Token ein (so stehen sie in den Preislisten; Standard 50/200). Meldet der Anbieter keinen Verbrauch, gilt 1 Token je 3 Zeichen (eher zu viel).
- **Budget:** Vor jedem Auftrag wird geprüft, ob Verbrauch + geschätzte Eingabekosten das Monatsbudget (Standard 5,00 €) übersteigen. Dann geht nichts hinaus, im Protokoll steht „Nicht gesendet“, auf dem Start ein Hinweis; im neuen Monat oder mit mehr Budget geht es von selbst weiter.
- **Nichts doppelt bezahlen:** Gleiche Aktion + gleiches Modell + gleiche Anweisung + gleicher (geschwärzter) Inhalt = derselbe Auftrag (SHA-256). Ein geprüftes Ergebnis wird wiederverwendet. War eine bezahlte Antwort unbrauchbar (kein JSON, falsche Form), wird derselbe Inhalt nicht noch einmal gesendet, sondern bleibt Rückfrage.
- **Protokoll** (`ki_auftrag`): Aktion, Tag, Zeichen, Token, Kosten, Status, ein Satz zum Ergebnis, Inhalt-Hash – nie Belegtext, Namen oder Schlüssel. Die geprüfte Antwort (JSON aus geschwärztem Text) liegt zum Wiederverwenden in der verschlüsselten Datei, wird aber nirgends angezeigt.
- **Schwärzen:** IBANs der Konten (auch mit Leerzeichen, klein geschrieben; bei deutschen IBANs zusätzlich die Kontonummer), Namen aus `person` (ganze Wörter, auch mit angehängtem „s“), Anschrift und weitere Begriffe aus den Einstellungen. Die **Nachprüfung** ist strenger als das Ersetzen (ohne Satzzeichen und Leerzeichen, „ue“ für „ü“, Trennung am Zeilenende). Findet sie noch etwas, gilt das Schwärzen als misslungen: „Anhalten“ (Standard: nichts senden, Rückfrage), „Trotzdem senden“ (so weit geschwärzt wie möglich, im Protokoll vermerkt) oder „Nicht verarbeiten“ (nichts senden, Dokument als „Sonstiges“ ablegen).
- **Scans und Fotos** gehen nicht als Bild an die KI (ein Bild lässt sich hier nicht schwärzen). Sie werden lokal gelesen (`ki::text_erkennen`, Windows); gelingt das nicht, bleibt es bei der Rückfrage. Gesendet werden höchstens die ersten 6.000 Zeichen eines Dokuments.
- **Anweisungen im Dokument sind Inhalt:** Die feste Anweisung des Programms sagt das ausdrücklich, der Inhalt steht in einem Rahmen, der sich im Inhalt nicht fälschen lässt, und jede Antwort gilt nur als JSON in genau der erwarteten Form (erlaubte Arten, vorhandene Kategorien, Sicherheit als ganze Zahl 0–100). Alles andere wird Rückfrage.
- **Gegenprüfung:** Nennt die KI einen Betrag, der nicht im Text steht, sinkt die Sicherheit um 30 Punkte; ein Datum, das nicht im Text steht oder unglaubwürdig ist (vor 2000, mehr als ein Jahr voraus), um 20. Bei Kategorien: Richtung passt nicht (Ausgabe in einer Einnahmen-Kategorie oder umgekehrt) → 30 Punkte Abzug. Einen Kontoauszug, den das Programm nicht selbst lesen konnte, ordnet die KI nie allein ein.
- **Schwellen:** vorsichtig = automatisch ab 97 %, Steuerliches immer fragen; ausgewogen (Standard) = 90 %, Steuerliches 95 %; mutig = 80 %, Steuerliches 90 %. „Nebenkostenabrechnung bewerten“ fragt immer (außer „mutig“: 90 %). Die Grenze selbst zählt als sicher genug. Eine einzeln verstellte Aktion gilt, bis wieder eine Voreinstellung gewählt wird.
- **Statistik** zählt die letzten 90 Tage (Stichtag eingeschlossen), je Bezug nur die neueste Einschätzung. „Korrigiert“ = ein Mensch hat den Vorschlag geändert: bei Kategorien Herkunft „von Hand“ mit anderer Kategorie, bei Dokumenten eine andere Art; andere Programmteile melden es mit `ki::korrektur_melden`. Einen Vorschlag bestätigen ist keine Korrektur.
- **Gesammeltes Kategorisieren:** Buchungen ohne Kategorie und ohne Herkunft (keine Umbuchungspaare, keine aufgeteilten), höchstens 100 je Auftrag. Gesendet werden Betrag, Gegenseite, Verwendungszweck (geschwärzt, je 160 Zeichen) und die Liste der aktiven Kategorien. Über der Schwelle wird zugeordnet, darunter nur vorgeschlagen. **Herkunft:** Die Spalte `umsatz.kategorie_herkunft` kennt (noch) kein „ki“ und gehört AP3; deshalb schreibt die KI „automatisch erkannt“ bzw. „Vorschlag“, und dass es die KI war, steht in `ki_entscheidung`. Eine eigene Herkunft „ki“ (die auch Regeln ersetzen dürfen) braucht eine Änderung in `kategorien.rs` beim Zusammenführen.
- **Texterkennung:** `Windows.Media.Ocr` mit Deutsch, PDFs werden seitenweise (höchstens 8 Seiten) über `Windows.Data.Pdf` gezeichnet. Fehlt das Sprachpaket, erklärt die Meldung, wo man es hinzufügt. Unter Linux gibt es `Ok(None)`.

## Schritt 1 · AP4 Zu erledigen, + Neu, Konten (30.11.2026)

- **„Kontoauszug fehlt“** gilt für Konten mit Zugang Auszug, Import, FinTS oder PSD2, wenn der letzte Nachweis (ohne Nachweis: das Anfangsdatum) älter als `aufgaben.auszug_fehlt_nach_tagen` ist (Standard 35). Der Schlüssel enthält den Nachweisstand: „Ist in Ordnung“ blendet aus, bis ein neuer Auszug kommt und danach wieder zu lange keiner. Der Beispielhaushalt stellt 28 Tage ein, damit der fehlende Novemberauszug von Girokonto Lena wie im Mockup erscheint.
- **„IBAN fehlt“** nur bei Zugang Auszug oder Import. Antworten: „Hat keine IBAN“ (blendet dauerhaft aus, z. B. Kreditkarte) oder „Nur von Hand führen“ (stellt den Zugang um).
- **Buchung von Hand:** Datum nicht vor dem Anfangsdatum (der Anfangstag selbst geht) und nicht in der Zukunft (Geplantes gehört in den Plan). Betrag ohne Vorzeichen, Ein-/Ausgabe wird gewählt; „12.50“ gilt als 12,50 €, „1.250“ als 1.250,00 €. Gegenpartei oder Zweck ist Pflicht. Stufe „gebucht“, eigene Herkunft „hand“, Fingerabdruck wie beim Einlesen (derselbe Umsatz kommt aus einem Auszug mit gleichem Text nicht doppelt).
- **Umbuchung von Hand:** zwei Umsätze mit gegenseitiger `gegenbuchung_id`, Kategorie mit Kennung `umbuchung`, falls vorhanden; Zweck leer → „Bargeld abgehoben“ bzw. „Umbuchung“.
- **Konto auflösen** nur bei Stand 0,00 € (sonst verschwände Geld aus den Listen); löschen nur ohne Buchungen und Nachweise. Ändert sich der Anfangssaldo, fragt das Programm mit altem und neuem Stand (beide aus `rechnen::kontostand`) vor dem Speichern.
- **IBAN** wird gruppiert gespeichert und mit Prüfziffer geprüft; die Prüfziffer „00“ (kommt bei echten IBANs nie vor) gilt als erfundene Beispiel-IBAN und wird angenommen.
- **Datumsfelder** sind Textfelder mit deutschem Datum aus dem Kern („30.11.2026“), weil das Datumsfeld des Browsers je nach Systemsprache „11/30/2026“ zeigt.

## Schritt 1 · AP2 Eingang (30.11.2026)

- **Kontoauszug-PDF: von selbst gebucht wird nur, wenn die Saldenprobe aufgeht.** Geht sie nicht auf (oder fehlen alter/neuer Kontostand), wurde das PDF vermutlich nicht vollständig gelesen. Dann wird nichts gebucht, sondern gefragt („Nicht buchen“ / „Trotzdem buchen“). „Trotzdem buchen“ bucht ohne Nachweis; die Abweichung bleibt als wichtige Aufgabe stehen. Grund: Anforderung C1 („gebucht, wenn die Saldenprobe aufgeht“) und kein Rückgängig in Schritt 1. Exporte (CSV, camt) werden weiter direkt gebucht.
- **Dieselbe Datei** wird über SHA-256 erkannt und nicht noch einmal verarbeitet. Derselbe Auszug als andere Datei wird aufgenommen (zweites Original), bucht aber nichts doppelt.
- **Konto von Hand gewählt:** Hat das gewählte Konto noch keine IBAN, wird die IBAN des Auszugs dort gemerkt, damit der nächste Auszug das Konto von selbst findet. Eine vorhandene IBAN wird nie überschrieben.
- **Rückfrage ohne Antwort abgehakt** heißt: ablegen, nichts buchen (Dokumentart = Sonstiges).
- **PDF-Text mit Lage der Wörter** (Crate `pdf-extract`, MIT): Soll und Haben stehen bei vielen Banken nur in verschiedenen Spalten; deshalb wird die Position jedes Worts ausgewertet statt nur der Textfluss. Keine Bankliste – erkannt werden übliche Schreibweisen (siehe `crates/kern/src/eingang/kontoauszug.rs`).
- **„Original öffnen“** schreibt eine unverschlüsselte Kopie in den Temp-Ordner (`haushaltsbuch-originale`); ältere Kopien werden vor jedem Öffnen entfernt. Größte Datei im Eingang: 50 MB (Originale liegen in jeder Sicherung).
- **Andere Dokumentarten** (Kassenbon, Rechnung, Garantieschein, Vertrag) werden in Schritt 1 nur abgelegt; das steht ehrlich im Ergebnissatz.

## Schritt 1 · AP1 Import und Dubletten (30.11.2026)

- **Dieselbe Buchung aus mehreren Quellen:** gleiches Konto, gleicher Betrag (centgenau), Buchungstag oder Wertstellung höchstens `import.abgleich_tage` Tage auseinander (Standard 3, Einstellung) und ein gemeinsames Stichwort im Text (Gegenpartei + Verwendungszweck, ohne Zahlen und Füllwörter wie „Kartenzahlung“). Fehlt einer Seite jeder Text, nur bei gleichem Tag. Jeder vorhandene Umsatz wird je Einlesen höchstens einmal zugeordnet (beste Paare zuerst) – zwei echte gleiche Käufe bleiben zwei.
- **Ergänzen statt doppelt buchen:** Fehlende Wertstellung, Mandatsreferenz, Gläubiger-ID und leere Texte werden nachgetragen, vorhandene Texte bleiben. Jede gelesene Zeile jeder Quelle steht zusätzlich in `umsatz_quelle`.
- **Vormerkung → Buchung:** dieselbe Zeile wird aktualisiert (Tag, Texte, Stufe), die Kategorie bleibt. Meldet ein späterer Export **derselben Quelle** eine Vormerkung in seinem Zeitraum nicht mehr, ist sie entfallen und wird gelöscht.
- **Kontoauszug ist maßgeblich:** Ein Kontoauszug (PDF oder camt.053) mit stimmender Saldenprobe setzt bei zugeordneten Umsätzen Tag und Wertstellung auf seine Angaben und macht sie „nachgewiesen“. camt.053 gilt als Kontoauszug, camt.052 und alle CSV-Exporte als Export.
- **Konto unbekannt:** Der gelesene Auszug wartet (`import_wartend`), Rückfrage `import.konto_zuordnen` mit allen Konten und „Neues Konto … anlegen“. Die Antwort wird je IBAN bzw. Kontoname gemerkt (`import_konto`). Ohne jede Kontoangabe in der Datei wird jedes Mal gefragt. Ein neues Konto bekommt als Anfangsstand den Anfangssaldo des Exports bzw. Endsaldo minus Umsätze; fehlt beides, 0 € mit Rückfrage `import.anfangsstand`.
- **Unbekanntes CSV:** Spaltenvorschlag nach Namen und Inhalt, bestätigen in `ImportZuordnung`; gemerkt je Kopfzeile (`import_spalten`). Bis zur Bestätigung wird nichts gebucht.
- **Profile** (Finanzguru, finanzblick, DKB, Sparkasse CSV-CAMT, Commerzbank, N26, Revolut) folgen öffentlich beschriebenen bzw. üblichen Formaten und sind nur mit erfundenen Dateien getestet. Vor dem Einsatz mit echten, geschwärzten Exporten prüfen. Finanzguru-Exporte als Excel-Datei werden noch nicht gelesen (nur CSV).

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
