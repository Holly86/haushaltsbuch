# Schritt 2 · Vorausplanen, abschließen, absichern

Ziel: Nach Schritt 2 schließt der Haushalt Monate centgenau ab und weiß, welches Geld wirklich frei ist (Rücklagen, Szenarien). Verträge und Lastschriften werden überwacht, Käufe haben ihre Fristen, und die KI hilft, wo Regeln nicht reichen – mit Schwärzen, Budget und Rückfrage.

Grundlage: `docs/PLAN-SCHRITT-1.md` (Arbeitsweise, Dateizuständigkeit, gemeinsame Bausteine gelten weiter) und `AGENTS.md`.

## Annahmen für Schritt 2 (bitte widersprechen, wenn falsch)

| Thema | Festlegung |
|---|---|
| Saldenprobe falsch | PDF-Auszug wird nicht still gebucht, Rückfrage „Nicht buchen / Trotzdem buchen“ (wie Schritt 1) |
| Budgets | zählen vorgeschlagene Kategorien weiter mit; der Monatsabschluss weist Vorschläge getrennt aus |
| KI-Anbieter | OpenAI-kompatible Schnittstelle, Schlüssel und Modell trägt jeder Nutzer selbst ein; standardmäßig **aus** |
| Schwärzen misslingt | Einstellung je Nutzer: „ungeschwärzt senden“ / „abbrechen, von Hand bearbeiten“ (Standard) / „nicht verarbeiten“ |
| Texterkennung (Scans, Fotos) | lokal mit der Texterkennung von Windows; ohne sie Rückfrage wie bisher |
| Marktdaten (Zinsen, Tarife) | nur von Hand eingetragen mit Quelle und Datum; automatische Recherche später |
| Schreiben | Entwürfe als Text zum Kopieren/Speichern; das Programm verschickt nie etwas |
| Steuern, Betrieb/EÜR, Bankabruf, Paperless | Schritt 3 |

## Arbeitspakete

| Paket | Inhalt | Wer | Abnahmefälle |
|---|---|---|---|
| AP0 | Fundament: Schema-Plätze v8–v12, Module und Haken, Schreiben-Baustein, Suche-Platz, Reiter Monatsabschluss, offene Punkte aus Schritt 1 | Zusammenführung | – |
| P1 | **Planen**: Rücklagentöpfe (zweckgebunden ≠ frei), Szenarien „Was wäre wenn“, „Leisten wir uns das?“, Sparziele/Notfallreserve, Vermögensverlauf | Unteragent (Fable) | 15, 16 (allgemein), 12, 20 bleiben grün |
| P2 | **Monatsabschluss**: je Konto Anfang + Bewegungen = Ende mit Nachweis, offene Zeiträume, fehlende Auszüge/Belege, geführter Abschluss, Nachträge als Differenz | Unteragent (Opus) | 17 |
| P3 | **Verträge und Wächter**: Verträge/Kredite/Versicherungen/Abos, Tilgungsplan, Varianten, Erstattungen, frei werdende Raten, Fristen; Wächter neue Lastschrift, doppelte Abbuchung, Preiserhöhung; Schreiben | Unteragent (Fable) | 10, 11, 13 |
| P4 | **Besitz und Energie**: Käufe mit Fristen und Belegen, Kauf ↔ Zahlung, Mängel-Schreiben, Suche über alles (Strg K); Zähler, Tarife, Ablesungen, Hochrechnung | Unteragent (Opus) | 3 |
| P5 | **KI und Automatik**: Anbindung, Schwärzen, Budget, Protokoll, Schwellen je Aktion (vorsichtig/ausgewogen/mutig), Statistik, gesammeltes Kategorisieren, Dokumentart einschätzen, Texterkennung (Windows) | Unteragent (Fable) | 18, 4 (mit KI) |
| AP6 | Zusammenführen, Prüfen, Push | Zusammenführung | alle |

## Wem welche Datei gehört

| | P1 Planen | P2 Abschluss | P3 Verträge | P4 Besitz | P5 KI |
|---|---|---|---|---|---|
| Kern | `plan.rs`, `plan/`, `prognose.rs`, `prognose/` (neue Unterordner frei) | `abschluss.rs` (+ `abschluss/`) | `vertraege.rs`, `waechter.rs` (+ Ordner); `import/camt.rs`, `import/profile.rs`, `import/zuordnung.rs` nur für die IBAN der Gegenseite | `besitz.rs`, `energie.rs`, `suche.rs` (+ Ordner) | `ki.rs` (+ `ki/`) |
| Schema | `v8.sql` | `v9.sql` | `v10.sql` | `v11.sql` | `v12.sql` |
| Beispiel | `beispiel/plan.rs` | `beispiel/abschluss.rs` | `beispiel/vertraege.rs` | `beispiel/besitz.rs` | `beispiel/ki.rs` |
| Vorschaudaten | `vorschau_daten/plan.rs` | `…/abschluss.rs` | `…/vertraege.rs` | `…/besitz.rs` | `…/ki.rs` |
| Befehle | `befehle/plan.rs` | `befehle/abschluss.rs` | `befehle/vertraege.rs` | `befehle/besitz.rs` | `befehle/ki.rs` |
| Vertrag/Vorschau TS | `vertrag/plan.ts`, `vorschau/plan.ts` | `…/abschluss.ts` | `…/vertraege.ts` (+ `vertrag/import.ts` Rolle `gegen_iban`) | `…/besitz.ts` | `…/ki.ts` |
| Seiten | `seiten/Plan.tsx`, `seiten/Vorschau.tsx`, `app/src/plan/` | `seiten/Monatsabschluss.tsx`, `app/src/abschluss/` | `seiten/Vertraege.tsx`, `app/src/vertraege/` | `seiten/Besitz.tsx`, `teile/Suche.tsx`, `app/src/besitz/` | `seiten/Ki.tsx`, `app/src/ki/` |
| Markierte Plätze | Block `── P1 …` in `lib.rs`, `einstellungen.rs`; `ansicht::start` nur Kennzahlen | Block P2 | Block P3 | Block P4 | Block P5 |

**Nicht ändern** (AP0/AP6): `datei.rs`, `auszug.rs`, `aufgaben.rs`, `buchungen.rs`, `rechnen.rs`, `sicherung.rs`, `eingang.rs`, `dokumente.rs`, `schreiben.rs`, `beispiel/mod.rs`, `vertrag.ts`, `vorschau.ts`, `App.tsx`, `Geld.tsx`, `Einstellungen.tsx`, `oberflaeche.css`, Module und Bilder aus Schritt 1, die einem anderen Paket gehören. Braucht ein Paket dort etwas: im Bericht beschreiben.

## Gemeinsame Bausteine (neu in AP0)

- **Haken nach dem Buchen**: `buchungen::nach_dem_buchen` ruft jetzt zusätzlich `vertraege::nach_dem_buchen` (P3) und `besitz::nach_dem_buchen` (P4). Haken müssen mehrfach aufrufbar sein.
- **Dokumente an Bereiche**: Legt der Eingang ein Dokument mit einer Art ab (`kassenbon`, `rechnung`, `garantieschein`, `vertrag`, …), ruft er `dokumente::abgelegt` → `besitz::dokument_abgelegt` und `vertraege::dokument_abgelegt`. Rückgabe ist ein Satz für die Oberfläche; mehrfach aufrufbar ohne Doppeltes.
- **KI vor der Rückfrage**: Erkennt der Eingang die Art nicht, fragt er zuerst `ki::dokumentart_einschaetzen` (P5). `None` → Rückfrage wie bisher.
- **Aufgaben**: Arten `abschluss.*`, `vertraege.*`/`waechter.*`, `besitz.*`/`energie.*`, `ki.*` landen in `<modul>::aufgabe_beantwortet`.
- **Schreiben entwerfen**: `kern::schreiben::entwerfen(...) -> Schreiben` und `teile/SchreibenEntwurf.tsx` (zeigen, kopieren, als Datei speichern über `schreiben_speichern`). Fakten kommen aus den Daten; nichts wird versendet.
- **Suche**: `teile/Suche.tsx` öffnet „Suchen · Strg K“ (P4 füllt sie).
- **IBAN der Gegenseite**: `AuszugUmsatz.gegen_iban` wird gespeichert (`umsatz.gegen_iban`); camt/CSV füllen sie ab P3.
- **Sprünge**: `springen({seite, reiter, id})`; Buchungen öffnen `?id=` im Seitenpanel, der Eingang scrollt zum Dokument.

## P1 · Planen
1. **Rücklagentöpfe** (Urlaub, Reparatur, Jahresversicherung, Anschaffung, Notfall, Steuern): Ziel, Fälligkeit, Konto, schon reserviert, monatliche Zuführung, fehlender Betrag je verbleibendem Einzahltermin. Reserviertes Geld gilt in „Frei bis zum nächsten Eingang“ und im Engpass als gebunden (Rechenweg zeigt es). Eine Zahlung aus einem Topf (Umsatz zuordnen) löst die Bindung **genau einmal** (Abnahmefall 16, allgemein; die Steuerrücklage nutzt das in Schritt 3).
2. **Szenarien „Was wäre wenn“** (Mockup `WasWaere`): Eingang verschieben (z. B. Zahlung +30 Tage, Gehalt +5 Tage), Posten ausblenden, Betrag ab Monat ändern, zusätzliche Sparrate, einmalige Ausgabe. Wirkung je Konto: engster Tag, Engpass, Frei-bis-Eingang – als Sätze erklärt, Herkunft „simuliert“. Szenarien speichern, nichts am echten Plan ändern, „übernehmen“ nur ausdrücklich (Abnahmefall 15 mit erfundenem Eingang).
3. **Leisten wir uns das?**: Anschaffung einmalig oder in Raten → Ampel mit Begründung, frühester tragbarer Zeitpunkt.
4. **Sparziele und Notfallreserve**: Zieldatum aus tragbarer Rate; Reichweite der Reserve in Monaten (notwendige Ausgaben aus Plan).
5. **Vermögens- und Schuldenverlauf** (Monatsenden: Konten, Kreditkonten; Verträge aus P3 später ergänzbar).
6. Variable Ausgaben ohne Budget aus der Historie schätzen (Herkunft „geschätzt“).
7. Oberfläche: Reiter im Bereich Plan (`Monatsblatt`, `Rücklagen`, `Was wäre wenn`, `Ziele`), Kennzahlen mit Rechenweg; bestehende Bilder bewusst aktualisieren.

## P2 · Monatsabschluss
1. Je Konto und Monat: Anfangssaldo + Bewegungen = Endsaldo; Vergleich mit Nachweis (Auszug-Endsaldo); Status offen / stimmt / Differenz / kein Nachweis.
2. Getrennt sichtbar: offene Zeiträume (Lücken zwischen Nachweisen), fehlende Auszüge, Buchungen ohne Kategorie, Vorschläge, ungeklärte Umbuchungen, fehlende Belege (Ausgaben über Schwelle ohne Dokument – Einstellung).
3. **Geführter Abschluss** (Mockup `Abschluss`): Schritte bis „Monat abgeschlossen“; Differenz → Kontrollbuchung von Hand vorschlagen (nur nach Bestätigung, Quelle „hand“); abgeschlossener Monat wird gesperrt; späte Nachträge erzeugen eine sichtbare, begründete Differenz statt still Zahlen zu ändern (Abnahmefall 17).
4. Kennzahlen Einnahmen/Ausgaben/Sparquote des Monats mit Rechenweg aus `kategorien::summen` (eine Rechenstelle).
5. Oberfläche `Geld › Monatsabschluss`; Aufgaben `abschluss.*` („November abschließen“).

## P3 · Verträge und Wächter
1. **Verträge** (Kredit, Ratenkauf inkl. 0 %, Versicherung, Abo, Sonstiges): Anbieter, Referenz, Konditionen mit Gültigkeit, Rate, Rhythmus, erste/letzte Fälligkeit, Schlussrate, Belastungskonto, Kündigungsfrist, Dokument(e); abgezahlte bleiben mit Historie. Vertrag erzeugt bzw. verknüpft seinen Planposten (über die Funktionen in `plan`), damit Vorschau und Monatsblatt ihn kennen.
2. **Tilgungsplan** (Zins/Tilgung/Gebühren je Rate, centgenau) und Varianten zum Stichtag: weiterzahlen, sondertilgen, ablösen – mit Grenze, bis zu welchen Wechselkosten es sich lohnt; Ergebnis als Kennzahlen mit Rechenweg.
3. **Vertrag ↔ Abbuchung** (Abnahmefall 10: 468 € laut Vertrag, 504 € belastet → 36 € prüfbar, auch bei Teilabbuchungen und Erstattungen).
4. **Erstattungen/Forderungen** (Abnahmefall 11: 150 € Anspruch, 90 € eingegangen → 60 € offen; ein Eingang reduziert nie zweimal, auch nicht nach erneutem Import).
5. **Frei werdende Raten** nach bestätigter Schlussrate → Vorschlag: Reserve, nächster Kredit, frei.
6. **Fristen**: Kündigung, Zinsbindung, Ende 0-%-Phase, Angebotsgültigkeit – mit Datum, Dokument als Fundstelle; Aufgabe vor Ablauf.
7. **Wächter**: neue Lastschrift (Gläubiger-ID/Mandat erstmals), doppelte Abbuchung (mit Frist zur Rückgabe: 8 Wochen ab Belastung), Preiserhöhung bei wiederkehrenden Zahlungen (Abnahmefall 13: 39,99 → 44,99 € = +60 €/Jahr). Je Hinweis „Schreiben entwerfen“ oder „ist in Ordnung“.
8. **IBAN der Gegenseite** aus camt (Dbtr/Cdtr-Konto) und CSV-Profilen (Spalte IBAN/Kontonummer der Gegenseite, Rolle `gegen_iban` in der Spaltenzuordnung).
9. Oberfläche **Verträge** (Mockup `Vertrag`): Liste, Seitenpanel, Tilgungsplan, Varianten, Wächter-Hinweise.

## P4 · Besitz und Energie
1. **Käufe/Gegenstände**: Händler, Datum, Preis, Positionen, Seriennummer, Belege (Dokumente), Garantieschein; Fristen: Widerruf online 14 Tage, Gewährleistung 24 Monate, Beweislastumkehr 12 Monate, Herstellergarantie. Aufgaben vor Ablauf.
2. **Kassenbon/Rechnung → Kauf** (`besitz::dokument_abgelegt`): Betrag, Datum, Händler aus dem Text lesen (PDF mit Text; Fotos über Texterkennung aus P5 oder Rückfrage), Kauf „wartet auf Zahlung“; `besitz::nach_dem_buchen` verknüpft die passende Zahlung selbst (Abnahmefall 3: „Sofa 899 €“).
3. **Mängel melden**: Schreiben an den Händler.
4. **Suche über alles** (Strg K): Buchungen, Dokumente (Text), Verträge, Gegenstände, Seiten – Sprung zum Treffer.
5. **Energie-Check**: Zähler (Strom, Gas, Wasser), Tarif (Arbeitspreis, Grundpreis, Abschlag), Ablesungen von Hand, Hochrechnung bis Abrechnungsende → voraussichtliche Nachzahlung/Erstattung; Aufgabe nur bei deutlicher Abweichung (Einstellung).
6. Oberfläche **Besitz** (Mockup `Besitz`) mit Reitern Gegenstände, Belege, Energie.

## P5 · KI und Automatik
1. **Anbindung** (OpenAI-kompatibel, Schlüssel geheim in den Einstellungen, Modell, Monatsbudget, Kosten je Auftrag, Protokoll aller Aufträge ohne Belegtexte). Standard: aus. Keine echten Aufrufe in Tests (Testserver/Attrappe).
2. **Schwärzen** vor dem Senden: eigene IBANs, Personennamen, Anschrift (Einstellung) → Platzhalter; Prüfung, dass nichts davon im gesendeten Text bleibt. Misslingt es: Verhalten nach Einstellung (siehe Annahmen).
3. **Schwellen je Aktion** (Dokumentart, Kategorie, Kauf anlegen, Zahlung verknüpfen …): „automatisch ab x %“, „immer fragen“, „aus“; Voreinstellungen vorsichtig/ausgewogen (Standard, ~90 %, Steuerliches 95 %)/mutig. Statistik je Aktion (automatisch, nachgefragt, korrigiert).
4. **Dokumentart einschätzen** (`ki::dokumentart_einschaetzen`) mit Sicherheitswert und Gegenprüfung (Betrag steht im Text, Datum plausibel). **Gesammeltes Kategorisieren**: Buchungen ohne Kategorie in einem Auftrag, Ergebnis als Vorschlag oder automatisch je Schwelle.
5. **Texterkennung lokal** für Scans/Fotos über Windows (`Windows.Media.Ocr`, nur unter `cfg(windows)`; unter Linux ehrlich „nicht verfügbar“) – von Eingang (Kontoauszug) und Besitz (Kassenbon) nutzbar über eine Funktion `ki::text_erkennen`.
6. **Ausfall/Budget erreicht** (Abnahmefall 18): alles Rechnen läuft weiter, Dokumente werden zur Rückfrage, kein Auftrag doppelt bezahlt (Auftrag je Inhalt-Hash einmal).
7. Oberfläche **KI und Automatik** (Mockup `KI`): Anbindung, Budget, Schwellen, Statistik, Protokoll.

## Danach (Schritt 3, Vorschlag)
Steuermappe je Person und Jahr, zwei EÜR-Bereiche mit Umsatzsteuerstatus, Forderungen und Anlagen, gemischte Belege steuerlich einmal, Steuerrücklage, WISO-Paket (Abnahmefälle 5, 7, 14, 16); Bankabruf FinTS/PSD2; Paperless; Nebenkostenabrechnung prüfen; Marktdaten mit Quellen.

## Ergebnis (30.11.2026)

Alle fünf Pakete sind zusammengeführt. Rust-Tests, Clippy, 126 Oberflächentests mit Bildvergleich grün; alle 130 Befehle zwischen Oberfläche und Kern gegengeprüft (Namen, Argumente, Registrierung).

Beim Zusammenführen eingehängt:
- Abgeschlossene Monate: Erfassen prüft `abschluss::buchen_pruefen`; späte Auszüge werden über `abschluss::nach_dem_buchen` zu Nachträgen.
- „Zu erledigen“ aktualisiert auch Aufgaben von Abschluss, Besitz, Energie und Vertragsfristen; Etiketten und „→“-Sprünge für Monat, Kauf, Zähler, Vertrag.
- Lokale Texterkennung (Windows) im Eingang (Scans, Fotos von Kontoauszügen) und im Besitz (Kassenbon-Fotos).
- `buchungen::umsatz_entfernen` räumt auch Belegvermerke auf und setzt Käufe wieder auf „wartet“.

Offen für Schritt 3 (zusätzlich zur Liste oben):
- Die Windows-Texterkennung ist nur im Windows-Bau übersetzt, noch nicht an echten Scans geprüft.
- Kategorie-Herkunft „ki“ fehlt in der Werteliste (KI schreibt „automatik“/„vorschlag“, Nachweis in `ki_entscheidung`); Werteliste beim nächsten Schema-Stand erweitern.
- Sieben der neun KI-Aktionen sind noch nicht angeschlossen (Kauf anlegen, Zahlung verknüpfen …).
- Abnahmefall 12 gemeinsam mit einer Sondertilgung (Verträge × Vorschau) und „Entnahmen“ aus Fall 15 (Betrieb).
- Suche: Gruppe „Verträge“ ergänzen.
- Fremdwährungskonten zeigen in Konten/Start noch „€“.
