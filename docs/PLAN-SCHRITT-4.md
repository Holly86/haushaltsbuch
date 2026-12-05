# Schritt 4 · Einstellen, vergleichen, erklären, Fremdwährung, Notfallfassung

Ziel: Nach Schritt 4 lässt sich alles, was Haushalte verschieden handhaben, im Programm einstellen. Verträge und Versicherungen werden mit belegten Marktdaten verglichen, Maßnahmen gemeinsam gerechnet und ihre Wirkung gemessen. Die KI erklärt Zahlen in Sätzen, und jeder automatische Schritt lässt sich zurücknehmen. Fremdwährungskonten haben belegte Kurse. Für den Notfall gibt es eine Ansichtsfassung ohne Installation.

Grundlage: `docs/PLAN-SCHRITT-1.md` bis `docs/PLAN-SCHRITT-3.md` (Arbeitsweise, Dateizuständigkeit, gemeinsame Bausteine gelten weiter) und `AGENTS.md`.

## Annahmen für Schritt 4 (bitte widersprechen, wenn falsch)

| Thema | Festlegung |
|---|---|
| Einstellungen | Jede Einstellung hat genau einen Ort. Was einen eigenen Bereich hat (KI, Paperless, Bankzugang, Sicherung), bleibt dort; alle übrigen stehen unter Einstellungen › Berechnung, gruppiert nach Bereich, mit Klartext-Anzeige (Beträge in Euro, Tage, Prozent). |
| Darstellung | Hell, dunkel oder wie Windows (Standard); Schriftgröße normal oder groß. Gilt je PC (nicht in der Haushaltsdatei), damit zwei PCs verschieden aussehen dürfen. |
| Marktdaten | Zinsen und Tarife werden **von Hand** mit Quelle, Abrufdatum und Gültigkeit eingetragen (oder aus einem eingefügten Text mit KI-Hilfe gelesen – Werte muss der Mensch bestätigen). Keine automatische Websuche aus dem Programm. Abgelaufene Konditionen gelten als „veraltet“ und werden nicht mehr verglichen. |
| Versicherungen vergleichen | Beiträge auf ein Jahr umgerechnet; Leistung, Selbstbehalt, Ausschlüsse, Kündigungsfrist nebeneinander. Fehlen Tarifdaten: „Angebot erforderlich“, nie ein geschätzter Beitrag. |
| KI erklärt | Die KI formuliert nur aus dem Rechenweg, den der Kern liefert; jede Zahl in der Antwort muss im Rechenweg stehen, sonst wird die Erklärung verworfen. Ohne KI gibt es den Rechenweg wie bisher. |
| Rückgängig | Jeder automatische Schritt (Regel, KI, Abgleich) steht im Protokoll und lässt sich dort zurücknehmen, wo es fachlich geht (Kategorie, Kauf, Zahlung verknüpft, Bargeld, Forderung …). Gebuchte Kontoauszüge werden nicht über „Rückgängig“ gelöscht. |
| Kurse | Kurs je Währung und Tag mit Beleg: von Hand (Quelle, Datum) oder aus einem Export, der die Umrechnung zeigt (z. B. Wechsel bei Revolut). Summen in Euro nutzen den letzten belegten Kurs bis zum Stichtag und sagen, welcher; ohne Kurs bleibt das Konto ehrlich „nicht enthalten“. |
| Notfallfassung | Eine einzelne HTML-Datei, mit der Haushalts-Passphrase verschlüsselt (AES-GCM, Schlüssel per PBKDF2), entschlüsselt im Browser ohne Netz. Inhalt: Stand und Zu erledigen, Konten, Buchungen der letzten 12 Monate, Verträge mit Fristen, Kontakte der Verträge, Rücklagen. Nur ansehen. |
| Microsoft Store | Vorbereitet (Datenschutzerklärung, Installationsort schreibgeschützt geprüft, Paketierungs-Notizen), nicht eingereicht. |

## Arbeitspakete

| Paket | Inhalt | Wer | Abnahmefälle |
|---|---|---|---|
| AP0 | Fundament: Schema-Plätze v19–v23, Art je Einstellung (`einstellungen::Art`), Module `kurse`, `notfall`, Plätze für Befehle/Vertrag/Vorschau/Beispiel | Zusammenführung | – |
| T1 | **Einstellungen**: Reiter Haushalt (Name, Personen, Bundesland), Berechnung (alle übrigen Einstellungen, getippt, Seitenpanel, Standard wiederherstellen), Darstellung (hell/dunkel/Windows, Schriftgröße); Wahl-Listen für Auswahl-Einstellungen | Unteragent (Opus) | – |
| T2 | **Verträge+**: Versicherungsvergleich, Markt (Konditionen mit Quelle/Gültigkeit), Maßnahmen gemeinsam rechnen (Jahreszahlung + Sondertilgung, niedrigster Saldo, sich ausschließende Varianten), Wirkung messen (geplant vs. realisiert, Prognosefehler getrennt) | Unteragent (Fable) | 12 (mit Sondertilgung) |
| T3 | **KI erklärt, Rückgängig**: „Erklären“ am Rechenweg, Szenario-Vorschläge (Programm rechnet), Protokoll mit Zurücknehmen, Korrektur führt abhängige Schritte neu aus, Zeitraum nachträglich kategorisieren, Kontoauszug per KI lesen, wenn die lokale Erkennung scheitert | Unteragent (Opus) | 18 bleibt grün |
| T4 | **Fremdwährung, Bank, Suche**: Kurse mit Beleg, Euro-Gegenwert, Summen ehrlich; photoTAN-/QR-Grafik im TAN-Dialog; PSD2-Konten in der Abruf-Karte; Suche nach Betrieben, Rechnungen, Steuerfällen, Nebenkosten; „fehlt“ statt „0,00 €“ in der Steuermappe | Unteragent (Fable) | – |
| T5 | **Notfallfassung und Betrieb**: verschlüsselte Ansichtsfassung, Updates ohne Datenverlust (Prüfung, Programmversion, „Was ist neu“), Vorbereitung Microsoft Store, Datenschutzerklärung | Unteragent (Opus) | – |
| AP6 | Zusammenführen, Prüfen, Push | Zusammenführung | alle |

## Wem welche Datei gehört

| | T1 Einstellungen | T2 Verträge+ | T3 KI | T4 Fremdwährung/Bank/Suche | T5 Notfall |
|---|---|---|---|---|---|
| Kern | `einstellungen.rs` (außer den Blöcken T2–T5), `erfassen/konten.rs` nur Personen falls nötig | `vertraege.rs`, `vertraege/`, `waechter.rs`, `plan/szenario.rs` | `ki.rs`, `ki/`, `kategorien/` nur „Zeitraum kategorisieren“ | `kurse.rs` (+ Ordner), `rechnen.rs` und `ansicht.rs` nur Fremdwährung, `bankabruf/` (TAN-Grafik), `psd2.rs`, `suche.rs`, `steuermappe/` nur Anzeige „fehlt“ | `notfall.rs` (+ Ordner), `sicherung.rs` nur Anzeige |
| Schema | `v19.sql` | `v20.sql` | `v21.sql` | `v22.sql` | `v23.sql` |
| Beispiel | `beispiel/einstellungen.rs` | `beispiel/vertraege.rs` | `beispiel/ki.rs` | `beispiel/kurse.rs` | `beispiel/notfall.rs` |
| Vorschaudaten | `vorschau_daten/einstellungen.rs` | `…/vertraege.rs` | `…/ki.rs` | `…/kurse.rs` | `…/notfall.rs` |
| Befehle | `befehle/einstellungsseite.rs` | `befehle/vertraege.rs` | `befehle/ki.rs` | `befehle/kurse.rs`, `befehle/bankabruf.rs`, `befehle/paperless.rs` (PSD2) | `befehle/notfall.rs` |
| Vertrag/Vorschau TS | `…/einstellungen.ts` | `…/vertraege.ts` | `…/ki.ts` | `…/kurse.ts`, `…/bankabruf.ts`, `…/paperless.ts`, `vorschau/besitz.ts` (Suche) | `…/notfall.ts` |
| Oberfläche | `seiten/Einstellungen.tsx`, `app/src/einstellungen/` (neu), `oberflaeche.css` nur Schriftgröße/Thema-Variablen | `seiten/Vertraege.tsx`, `app/src/vertraege/`, `app/src/plan/WasWaere*` | `seiten/Ki.tsx`, `app/src/ki/`, `teile/Rechenweg.tsx` | `app/src/kurse/` (neu), `app/src/bankabruf/`, `app/src/psd2/`, `teile/Suche.tsx`, Konten-/Start-Darstellung der Währung | `seiten/Sicherung.tsx`, `app/src/notfall/` (neu), `app/src-tauri/tauri.conf.json`, `docs/` |
| Markierte Plätze | Block T1 in `src-tauri/src/lib.rs` | Blöcke T2 | Blöcke T3 | Blöcke T4 | Blöcke T5 |

**Nicht ändern** (AP0/AP6): `datei.rs`, `aufgaben.rs`, `buchungen.rs`, `eingang.rs`, `dokumente.rs`, `erfassen/zu_erledigen.rs`, `beispiel/mod.rs`, `vorschau_daten/mod.rs`, `vertrag.ts`, `vorschau.ts`, `App.tsx`, Bilder anderer Pakete. Braucht ein Paket dort etwas: öffentliche Funktion anbieten und im Bericht beschreiben.

## Gemeinsame Bausteine (neu in AP0)

- **Art je Einstellung**: `einstellungen::Definition.art` (`Text`, `Mehrzeilig`, `Zahl(einheit)`, `Betrag` in Cent, `Prozent`, `JaNein`, `Wahl(&[(wert, text)])`). Neue Einstellungen in Schritt 4 geben ihre Art an. T1 baut daraus Anzeige, Prüfung und Eingabe; die Seite rechnet und formatiert nichts selbst.
- **Module** `kurse` (T4) und `notfall` (T5), Aufgaben-Art `kurse.*`.
- Die Befehlsdatei für die Einstellungsseite heißt `befehle/einstellungsseite.rs` (in `befehle/mod.rs` ist `kern::einstellungen` schon importiert).

## T1 · Einstellungen
1. **Haushalt**: Name des Haushalts, Personen (anlegen, umbenennen; löschen nur ohne Bezüge), Bundesland (Wahl, für Feiertage).
2. **Berechnung**: alle Einstellungen ohne eigenen Bereich, gruppiert (Plan und Vorschau, Monatsabschluss, Verträge und Wächter, Besitz und Energie, Steuern und Betriebe, Bankabruf, Nebenkosten, Eingang und Kategorien). Je Zeile Titel, Wert im Klartext, „geändert“-Kennzeichen; Seitenpanel mit Erklärung, passender Eingabe, Prüfung im Kern, „Standard wiederherstellen“. Welche Einstellung woanders steht, ist im Kern festgelegt (eine Liste), nicht in der Oberfläche.
3. **Darstellung**: hell / dunkel / wie Windows, Schriftgröße normal / groß; gilt sofort, je PC gespeichert.
4. Bestehende Auswahl-Einstellungen (`sicherung.automatisch`, `kalender.bundesland`, `ki.voreinstellung`, `ki.schwaerzen_fallback`) auf `Art::Wahl` umstellen.

## T2 · Verträge+
1. **Versicherungen vergleichen**: je Versicherung Leistung, Selbstbehalt, Ausschlüsse, Kündigungsfrist, Beitrag auf ein Jahr; Vergleich mit Angeboten (von Hand, mit Quelle und Gültigkeit) nebeneinander; „Angebot erforderlich“ statt erfundener Beitrag.
2. **Markt**: Kreditzinsen (z. B. Bundesbank-Statistik, Produktseite) und Tarife mit Quelle, Abrufdatum, Gültigkeit; abgelaufene verlieren ihren Status; Vergleich mit eigenen Krediten (Grenze der Wechselkosten).
3. **Maßnahmen gemeinsam rechnen** (Abnahmefall 12 mit Sondertilgung): mehrere Maßnahmen (Jahreszahlung, Sondertilgung, Umschuldung …) gleichzeitig auf allen Konten über die Vorschau; niedrigster Saldo mit Datum; sich ausschließende Varianten gekennzeichnet.
4. **Wirkung messen**: geplante vs. realisierte Ersparnis (inkl. Wechselkosten) und Prognosefehler getrennt, je umgesetzter Maßnahme.

## T3 · KI erklärt, Rückgängig
1. **Erklären** am Rechenweg (Knopf nur bei eingeschalteter KI): Satz aus Titel, Zeilen und Ergebnis; Gegenprüfung der Zahlen; Kosten/Protokoll wie alle KI-Aufträge.
2. **Szenario-Vorschläge** in Klartext („Wenn das Gehalt fünf Tage später kommt …“) → die KI schlägt Parameter vor, das Programm rechnet (Plan › Was wäre wenn).
3. **Protokoll mit Zurücknehmen** für automatische Schritte; **Korrektur** einer erkannten Angabe führt abhängige Schritte neu aus.
4. **Zeitraum nachträglich kategorisieren** (gesammelt, ein Auftrag).
5. **Kontoauszug per KI lesen**, wenn die lokale Erkennung scheitert (Saldenprobe bleibt die Sicherung; ohne stimmende Saldenprobe Rückfrage).

## T4 · Fremdwährung, Bank, Suche
1. **Kurse** (Tabelle in `v22.sql`): Währung, Tag, Kurs (ganzzahlig skaliert, z. B. Millionstel), Quelle; von Hand oder aus Exporten mit Umrechnung erkannt; Euro-Gegenwert mit Rechenweg; „Auf allen Konten“ mit umgerechneten Konten und Kursangabe.
2. **TAN-Grafik**: photoTAN/QR-Bild aus der Bankantwort im TAN-Dialog anzeigen (Flicker-Code darf „nicht unterstützt“ bleiben).
3. **PSD2-Konten** in der gemeinsamen Karte „Umsätze abrufen“.
4. **Suche** nach Betrieben, Rechnungen, Steuerfällen, Nebenkostenabrechnungen.
5. **Steuermappe**: fehlender Betrag als „fehlt“ statt „0,00 €“ (Kern).

## T5 · Notfallfassung und Betrieb
1. **Ansichtsfassung** (Einstellungen › Daten und Sicherung): Schnappschuss als eine HTML-Datei, verschlüsselt, lesbar ohne Installation; Hinweis, dass sie den Stand von heute zeigt; automatisch mit jeder Sicherung (Einstellung).
2. **Updates ohne Datenverlust**: Installer überschreibt nur das Programm (prüfen, festhalten), Programmversion und „Was ist neu“ sichtbar, Haushaltsdatei aus älteren Ständen öffnet sich (Test mit Datei von Stand 1).
3. **Microsoft Store vorbereiten**: Datenschutzerklärung (`docs/DATENSCHUTZ.md`), schreibgeschützter Installationsort (keine Schreibzugriffe neben das Programm), Paketierungs-Notizen.

## Ergebnis (01.12.2026)

Alle fünf Pakete sind zusammengeführt. Rust-Tests, Clippy, 227 Oberflächentests mit Bildvergleich grün; alle 226 Befehle zwischen Oberfläche und Kern gegengeprüft. Abnahmefall 12 jetzt auch mit Sondertilgung; 18 bleibt grün.

Beim Zusammenführen eingehängt:
- Orte der neuen Einstellungen (Markt, Maßnahmen, Kurse) unter Einstellungen › Berechnung.
- Darstellung (hell/dunkel/Windows, Schriftgröße) wird vor dem ersten Zeichnen angewendet; die Diagrammlinien im Plan folgen ihr.
- Der Eingang lässt die KI einen Kontoauszug lesen, wenn die lokale Erkennung nichts findet – die Saldenprobe entscheidet.
- Plan › Was wäre wenn: Frage in Klartext, die KI schlägt ein Szenario vor, das Programm rechnet.
- KI-Protokoll nennt „Marktkondition aus Text lesen“ im Klartext.

Offen:
- Drei Einstellungen sind an ihrem eigenen Ort noch nicht änderbar (`sicherung.automatisch`, `ki.zeitlimit_sekunden`, `psd2.erinnern_tage_vorher`); „Notwendige Budgets“ zeigt Kennungen statt Kategorienamen.
- Installieren/Update/Deinstallieren und MSIX auf einem echten Windows-PC durchspielen (`docs/STORE.md`).
- Bankabruf, PSD2, Paperless weiter nur gegen simulierte Gegenstellen geprüft; chipTAN-Flickercode nicht unterstützt.
- Wirkung messen beziffert bei Sondertilgung/Ablösen die am Ende wegfallenden Raten noch nicht.
- KI-Kontoauszug nur aus Text (Bilder gehen nicht an die KI); Zahlwörter („drei“) prüft die Gegenprüfung nicht.
- Beispielhaushalt ohne Fremdwährungskonto und ohne Betriebskonto (sonst ändern sich die festgeschriebenen Stände).
