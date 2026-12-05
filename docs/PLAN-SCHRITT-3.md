# Schritt 3 · Steuern, Betriebe, Bankabruf, Paperless, Nebenkosten

Ziel: Nach Schritt 3 sammelt der Haushalt das ganze Jahr, was steuerlich zählt – privat je Person und für zwei Betriebe mit EÜR –, und übergibt es je Jahr als Paket an WISO. Umsätze kommen auf Wunsch direkt von der Bank (FinTS), Dokumente aus Paperless-ngx. Nebenkostenabrechnungen werden geprüft. Die restlichen KI-Aktionen sind angeschlossen.

Grundlage: `docs/PLAN-SCHRITT-1.md` und `docs/PLAN-SCHRITT-2.md` (Arbeitsweise, Dateizuständigkeit, gemeinsame Bausteine gelten weiter) und `AGENTS.md`.

## Annahmen für Schritt 3 (bitte widersprechen, wenn falsch)

| Thema | Festlegung |
|---|---|
| Steuer berechnen | Das Programm berechnet **keine** Einkommensteuer und keine Erstattung. Es sammelt, summiert je Formularposition, belegt und zeigt Lücken. Steuerberatung ist nicht im Umfang (Teil J). |
| Betriebe | Beliebig viele, gleich ausgestattet; im Beispiel zwei erfundene: Tom (Fotografie, Kleinunternehmer) und Lena (Grafikdesign, Regelbesteuerung ab 01.07.2026). |
| Umsatzsteuer | Status je Betrieb und Jahr mit Wirksamkeitsdatum. Bei Regelbesteuerung Netto/USt getrennt (19 %, 7 %, 0 %), Zahllast als Übersicht. Es wird nichts an das Finanzamt übermittelt. |
| Abschreibung | Linear, monatsgenau; geringwertige Wirtschaftsgüter sofort (Grenze als Einstellung, Standard 800 € netto). Sammelposten nicht. |
| Jahreswechsel | Regelmäßig wiederkehrende Zahlungen bis 10 Tage um den Jahreswechsel werden **nicht** still verschoben, sondern als Prüffall gezeigt (Nutzer entscheidet das Jahr). |
| Steuerrücklage | Geplante oder festgesetzte Steuer trägt der Mensch ein (Bescheid, eigene Schätzung); ein Vorschlag „x % des Gewinns“ ist Einstellung, Standard aus. Umgesetzt mit den Rücklagentöpfen aus Schritt 2 (Art „steuern“). |
| WISO | Kein direkter Import in WISO: Paket je Jahr als Tabellen (CSV, Semikolon, UTF-8) in einem ZIP plus Druckfassung im Programm (Drucken über das Fenster). |
| Bankabruf | FinTS 3.0 mit PIN/TAN, **nur lesend** (Salden, Umsätze). Die Produktregistrierungsnummer trägt jeder Nutzer selbst ein (Einstellung, geheim). Die PIN wird bei jedem Abruf abgefragt und nicht gespeichert. TAN: Freigabe in der App (entkoppelt) und Eingabe einer TAN. Kein Segment für Überweisungen oder Lastschriften im Code. Tests nur gegen eine simulierte Bank. |
| PSD2 | Je Konto einschaltbar, Standard aus. Nur über einen Dienst, bei dem der Nutzer **selbst** eine Anwendung registriert (Schlüssel in den Einstellungen). Teil J schließt einen Aggregator als festen Fremddienst aus – darum nur als freiwillige Option, nie voreingestellt. Tests nur gegen einen simulierten Dienst. |
| Paperless-ngx | REST-Zugang mit Token (lesender Benutzer empfohlen), Abstand als Einstellung (Standard 15 Minuten), nur Dokumente ab dem Einschalten; Paperless-Text und E-Rechnungsdaten (XRechnung, ZUGFeRD) vor eigener Texterkennung; je Dokumentversion einmal; ohne Verbindung still später nachholen. |
| Nebenkosten | Für Mieter. Fristen nach BGB (Abrechnung 12 Monate nach Ende des Zeitraums, Einwand 12 Monate nach Zugang); nicht umlagefähig u. a. Verwaltung, Instandhaltung, Bankgebühren, Kabel-TV ab 01.07.2024; Vergleichswerte je m² als Einstellung mit Quelle. Einwand als Entwurf, nichts wird versendet. |

## Arbeitspakete

| Paket | Inhalt | Wer | Abnahmefälle |
|---|---|---|---|
| AP0 | Fundament: Schema-Plätze v13–v18, steuerliche Zuordnung (`steuern.rs`, gemeinsam), Module und Haken, Bereich Steuern mit Reitern, Plätze in Eingang, Konten-Panel, Besitz, KI; Dokumentarten „Steuerbeleg“ und „Nebenkostenabrechnung“ | Zusammenführung | 7, 14 (Kern der Zuordnung) |
| S1 | **Steuermappe** je Person und Jahr: Fälle sammeln (auch ohne Bankbewegung), Arten und Formularpositionen, Prüfliste, Erfassungsliste je Person | Unteragent (Opus) | 14, 7 (privat) |
| S2 | **Betriebe, EÜR und WISO**: Wirtschaftsjahr, USt-Status, Einnahmen/Ausgaben nach Zufluss/Abfluss, Forderungen, Verbindlichkeiten, Anlagen mit AfA, Kredite, Einlagen/Entnahmen, privat bezahlte Betriebsausgaben, Steuerrücklage, Vorschau; Übergabepaket je Jahr, Jahresstand und Nachträge | Unteragent (Fable) | 5, 7, 15, 16 |
| S3 | **Bankabruf FinTS**: Bankzugang je Konto, Dialog, Salden und Umsätze (camt bevorzugt, MT940 als Rückfall), TAN, simulierte Bank | Unteragent (Opus) | 1 (mit Abruf statt Export) |
| S4 | **Paperless-ngx und PSD2**: regelmäßiges Abholen, E-Rechnungen, Versionen; PSD2-Zugang je Konto | Unteragent (Fable) | – |
| S5 | **Nebenkosten und KI-Aktionen**: Abrechnung prüfen und Einwand entwerfen; sieben KI-Aktionen anschließen; offene Punkte aus Schritt 2 (Suche Verträge, Fremdwährung, Herkunft „ki“) | Unteragent (Opus) | 18 bleibt grün |
| AP6 | Zusammenführen, Prüfen, Push | Zusammenführung | alle |

## Wem welche Datei gehört

| | S1 Steuermappe | S2 Betriebe/WISO | S3 Bankabruf | S4 Paperless/PSD2 | S5 Nebenkosten/KI |
|---|---|---|---|---|---|
| Kern | `steuermappe.rs` (+ `steuermappe/`) | `betrieb.rs`, `uebergabe.rs` (+ Ordner) | `bankabruf.rs` (+ `bankabruf/`); `import/camt.rs` nur Ergänzungen für camt.052 | `paperless.rs`, `psd2.rs` (+ Ordner) | `nebenkosten.rs` (+ Ordner), `ki.rs`, `ki/`, `suche.rs`, `ansicht.rs` nur Fremdwährung |
| Schema | `v14.sql` | `v15.sql` | `v16.sql` | `v17.sql` | `v18.sql` |
| Beispiel | `beispiel/steuermappe.rs` | `beispiel/betrieb.rs` | `beispiel/bankabruf.rs` | `beispiel/paperless.rs` | `beispiel/nebenkosten.rs` |
| Vorschaudaten | `vorschau_daten/steuermappe.rs` | `…/betrieb.rs` | `…/bankabruf.rs` | `…/paperless.rs` | `…/nebenkosten.rs` (+ `…/ki.rs`) |
| Befehle | `befehle/steuermappe.rs` | `befehle/betrieb.rs` | `befehle/bankabruf.rs` | `befehle/paperless.rs` | `befehle/nebenkosten.rs`, `befehle/ki.rs` |
| Vertrag/Vorschau TS | `vertrag/steuermappe.ts`, `vorschau/steuermappe.ts` | `…/betrieb.ts` | `…/bankabruf.ts` | `…/paperless.ts` | `…/nebenkosten.ts`, `…/ki.ts` |
| Oberfläche | `app/src/steuern/Steuermappe.tsx` (+ eigene Dateien unter `app/src/steuermappe/`) | `app/src/steuern/Betriebe.tsx`, `Uebergabe.tsx` (+ `app/src/betrieb/`) | `app/src/bankabruf/` | `app/src/paperless/`, `app/src/psd2/` | `app/src/nebenkosten/`, `seiten/Ki.tsx` (außer Reiter Paperless), `app/src/ki/`, `teile/Suche.tsx` |
| Markierte Plätze | Block `── S1 …` in `src-tauri/src/lib.rs` und `einstellungen.rs` | Block S2 | Block S3 | Block S4; dazu darf S4 in `src-tauri/src/lib.rs` einen Faden für das regelmäßige Abholen starten | Block S5 |
| Bilder | `app/tests/ui/steuermappe.spec.ts` | `…/betrieb.spec.ts` | `…/bankabruf.spec.ts` | `…/paperless.spec.ts` | `…/nebenkosten.spec.ts` (+ `ki.spec.ts`) |

**Nicht ändern** (AP0/AP6): `datei.rs`, `steuern.rs`, `auszug.rs`, `aufgaben.rs`, `buchungen.rs`, `rechnen.rs`, `prognose.rs`, `plan/`, `eingang.rs`, `dokumente.rs`, `schreiben.rs`, `beispiel/mod.rs`, `vorschau_daten/mod.rs`, `vertrag.ts`, `vorschau.ts`, `App.tsx`, `seiten/Steuern.tsx`, `seiten/Eingang.tsx`, `seiten/Besitz.tsx`, `seiten/KontenUndBanken.tsx`, `seiten/Einstellungen.tsx`, `oberflaeche.css`, Bilder anderer Pakete. Braucht ein Paket dort etwas: im Bericht beschreiben – oder eine **öffentliche Funktion** des eigenen Moduls anbieten, die AP6 einhängt.

## Gemeinsame Bausteine (neu in AP0)

- **Steuerliche Zuordnung** (`kern::steuern`, Tabelle `steuer_zuordnung`): `zuordnen(h, &NeueZuordnung{umsatz_id, teil_id, ziel: Mappe|Betrieb, ziel_id, betrag, jahr, art, notiz})`, `entfernen`, `vorhandene(umsatz)`, `im_jahr(ziel, ziel_id, jahr)`, `ort_text`. Ein Betrag (ganze Buchung oder ein Teil aus der Aufteilung `umsatz_teil`) zählt **genau einmal**; ganze Buchung und Teile derselben Buchung schließen sich aus; der zählende Betrag darf kleiner sein (Arbeitslohn), nie größer. S1 und S2 nutzen das, statt eigene Tabellen für „zählt steuerlich“ zu bauen. Fälle **ohne** Bankbewegung (Bescheinigung, Kasse, privat bezahlt) speichern S1/S2 in eigenen Tabellen.
- **Haken nach dem Buchen**: zusätzlich `betrieb::nach_dem_buchen` (Forderung bezahlt → Einnahme) und `steuermappe::nach_dem_buchen` (Zahlung zu einem Fall). Mehrfach aufrufbar. `umsatz_entfernen` löscht Zuordnungen mit.
- **Dokumente an Bereiche**: `dokumente::abgelegt` ruft zusätzlich `steuermappe::dokument_abgelegt`, `betrieb::dokument_abgelegt`, `nebenkosten::dokument_abgelegt`. Neue Dokumentarten: `steuer` („Steuerbeleg oder Bescheinigung“), `nebenkosten` („Nebenkostenabrechnung“). Ausgangsrechnungen kommen als `rechnung`; `betrieb` erkennt sie am eigenen Betriebsnamen/an der eigenen Steuernummer.
- **Vorschau**: `prognose::Grundlage::laden` übernimmt `betrieb::prognose_ereignisse(h, heute, ende)` (offene Forderungen am erwarteten Tag, geplante Entnahmen als Umbuchung) – Abnahmefall 15.
- **Aufgaben**: Arten `steuermappe.*`, `betrieb.*`, `uebergabe.*`, `bankabruf.*`, `paperless.*`, `psd2.*`, `nebenkosten.*` landen in `<modul>::aufgabe_beantwortet`. Neue Aufgaben in „Zu erledigen“ bitte über eine Funktion `<modul>::aufgaben_aktualisieren(h, heute)` anbieten; AP6 hängt sie in `erfassen::zu_erledigen` ein (Etikett und Sprung im Bericht nennen).
- **Paperless regelmäßig**: `paperless::auftrag` → `abholen` (ohne Haushalt) → `eintragen` (S4 hat das frühere `regelmaessig` so geteilt). Netzwerk nie unter der Sperre des Haushalts (`Programm::stand`).
- **Oberfläche**: Bereich **Steuern** mit Reitern Steuermappe · Betriebe · Übergabe an WISO; Abschnitte `Bankzugang` und `Psd2Zugang` im Seitenpanel eines Kontos (Einstellungen › Konten und Banken); Karten `Abruf` und `PaperlessStand` im Eingang; Reiter **Nebenkosten** im Besitz; Reiter **Paperless** in KI und Automatik. Jeder Platz zeigt nichts bzw. „folgt“, solange `VERFUEGBAR = false`.

## S1 · Steuermappe
1. Mappe je **Person und Jahr** (Personen aus `person`). Fall = Art, Betrag (zählend), Datum, Beschreibung, Beleg(e), Zahlung (optional, über `steuern::zuordnen`), Status (vollständig / fehlt etwas).
2. Arten mit Formularposition (Klartext, z. B. „Haushaltsnahe Dienstleistungen und Handwerkerleistungen · Anlage Haushaltsnahe Aufwendungen“): Handwerkerleistungen (nur Arbeitskosten), haushaltsnahe Dienstleistungen, Spenden, Arbeitsmittel, Fahrt- und Reisekosten, Versicherungen (Bescheinigung), Erstattungen, Sonstiges. Liste als Daten im Kern, nicht in der Oberfläche.
3. **Abnahmefall 14**: Handwerkerrechnung 480 € → Buchung bleibt 480 € Ausgabe; Mappe zählt 180 € Arbeit. Ohne Angabe des Arbeitsanteils: Prüfpunkt „Arbeitskosten fehlen“, keine geschätzte Zahl.
4. **Abnahmefall 7 (privat)**: Anteil einer aufgeteilten Buchung in die Mappe, ohne Doppelzählung (Fehlertext aus `steuern`).
5. **Bescheinigungen ohne Bankbewegung** (Spendenquittung, Versicherungsbescheinigung): aus dem Eingang (Art `steuer`) oder von Hand.
6. **Prüfliste**: fehlender Beleg, fehlender Arbeitsanteil, Zahlung bar (bei Handwerkern nicht begünstigt – Hinweis, keine Entscheidung), Bescheinigung erwartet aber nicht da (z. B. Versicherung mit Beitrag im Jahr, aber ohne Bescheinigung).
7. Vorschläge: Buchungen mit passender Kategorie (z. B. Spenden, Handwerker) erscheinen als „Vielleicht steuerlich?“ mit „übernehmen“/„nicht steuerlich“ – nie still übernommen.
8. **Erfassungsliste je Person** als öffentliche Funktion für S2/Übergabe: Formular, Position, Summe, Einzelposten, Belege, offene Fragen (`steuermappe::erfassungsliste(h, person_id, jahr)`).
9. Oberfläche Reiter Steuermappe: Person/Jahr wählen, Summen je Position mit Rechenweg (`data-kennzahl`), Fälle, Prüfliste, Fall im Seitenpanel.

## S2 · Betriebe, EÜR und Übergabe an WISO
1. **Betrieb** (Tabelle `betrieb`, Name, Inhaber = Person, Tätigkeit, Steuernummer optional, Wirtschaftsjahr = Kalenderjahr als Standard), **USt-Status je Jahr** mit Wirksamkeitsdatum (Kleinunternehmer / Regelbesteuerung), Konten und Kasse (Konten mit Art `betrieb` oder zugeordnet).
2. **Einnahmen/Ausgaben nach Zufluss/Abfluss**: Rechnungs-, Leistungs- und Zahlungsdatum getrennt; EÜR-Jahr = Zahlungsjahr; Jahreswechsel-Ausnahme als Prüffall (siehe Annahmen). Netto/USt getrennt bei Regelbesteuerung.
3. **Forderungen** (Abnahmefall 5): Ausgangsrechnung → Forderung mit Fälligkeit; Zahlungseingang um den Fälligkeitstag → EÜR-Einnahme, Forderung erledigt (über `nach_dem_buchen`, auch bei Teilzahlung; ein Eingang zählt nie zweimal). **Verbindlichkeiten** entsprechend.
4. **Anlagen** mit linearer AfA, GWG-Grenze (Einstellung), Abgang; Anlagenverzeichnis je Jahr.
5. **Kredite** (Zins/Tilgung getrennt – Zins ist Betriebsausgabe; Tilgungsplan aus `vertraege` nutzen, wenn verknüpft), **Einlagen und Entnahmen**, **privat bezahlte Betriebsausgaben** (Buchung auf Privatkonto, Teil der EÜR; Abnahmefall 7: 25/15 €-Teile über `steuern::zuordnen`).
6. **Steuerrücklage je Betrieb** (Abnahmefall 16): geplante/festgesetzte Steuer, Fälligkeit, reserviertes Geld über einen Rücklagentopf (Art „steuern“, `plan::ruecklagen`); nur der ungebundene Teil ist frei; die Steuerzahlung aus der Rücklage löst die Bindung genau einmal.
7. **Vorschau** (Abnahmefall 15): `prognose_ereignisse` liefert offene Forderungen am erwarteten Zahlungstag und geplante Entnahmen; verschiebt sich eine Kundenzahlung um 30 Tage, ändern sich engster Tag und vorgeschlagene Entnahme (Entnahme = was der Betrieb über seine Reserve hinaus abgeben kann; Rechenweg).
8. **Übergabe an WISO** (`uebergabe.rs`): Paket je Jahr – private Erfassungsliste je Person (aus S1, `steuermappe::erfassungsliste`; solange S1 fehlt, leer mit Hinweis), je Betrieb Journal, EÜR-Summen nach Zeilen der Anlage EÜR (Klartext), Anlagenverzeichnis, Belegindex, Einzelposten; Status je Posten (offen, in WISO vorhanden, abgeglichen); **Jahresstand bestätigen** (Fassung mit Prüfsumme, reproduzierbar), Nachträge → neue Fassung mit Differenzliste; Export als ZIP mit CSV-Dateien, Druckfassung.
9. Oberfläche Reiter Betriebe (Liste der Betriebe, je Betrieb Jahr: Kennzahlen Einnahmen/Ausgaben/Gewinn/USt/Rücklage mit Rechenweg; Journal; Forderungen; Anlagen) und Reiter Übergabe an WISO.

## S3 · Bankabruf FinTS
1. **Einstellungen**: Produktregistrierungsnummer (geheim, Pflicht vor dem ersten Abruf, Erklärung, wo man sie bekommt: Registrierung bei der Deutschen Kreditwirtschaft), Bankenliste mit FinTS-Adresse ist **Eingabe** (BLZ + Adresse), keine eingebaute Bankenliste mit Zugangsdaten.
2. **Bankzugang je Konto** (Seitenpanel): BLZ, FinTS-Adresse, Benutzerkennung (gespeichert, verschlüsselt in der Haushaltsdatei), Konto aus der Kontenliste der Bank wählen; `konto.zugang = 'fints'`.
3. **Dialog** FinTS 3.0 PIN/TAN: Anonym/Synchronisierung, Dialoginitialisierung, BPD/UPD, TAN-Verfahren wählen (Einstellung je Zugang), HKSAL (Saldo), HKCAZ (camt.052) wenn die Bank es kann, sonst HKKAZ (MT940, eigener Leser), Aufsetzpunkte, Dialogende. HKTAN Prozess 4; entkoppelt (Freigabe in der App, Abfragen mit Abstand und Abbruch) und TAN-Eingabe. Nur lesende Geschäftsvorfälle.
4. **Buchen** über `auszug::buchen` mit Herkunft `abruf`; Dubletten wie beim Import erkannt; Saldo der Bank als Nachweis (Stufe gebucht, nicht „nachgewiesen“ – der Auszug bleibt der Nachweis).
5. **Simulierte Bank** für Tests (lokaler Server in den Tests, erfundene Daten, Fehlerfälle: falsche PIN, TAN abgelaufen, Bank verlangt anderes Verfahren, Aufsetzpunkt).
6. Oberfläche: Abschnitt Bankzugang (Seitenpanel Konto), Karte „Umsätze abrufen“ im Eingang (je Konto zuletzt abgerufen, ein Hauptknopf), PIN- und TAN-Rückfrage **mittig**, Ergebnis als Satz. Ohne Produktnummer: Karte erklärt das und springt zu den Einstellungen.

## S4 · Paperless-ngx und PSD2
1. **Paperless**: Adresse, Token (geheim), Abstand; „Verbindung prüfen“; Einschalten merkt den Zeitpunkt – abgeholt wird nur, was danach dazukommt. Je Dokument und Version (id + Prüfsumme/Änderungszeit) genau einmal; Ergebnis über den Eingang (`eingang::aufnehmen` o. ä. mit Quelle „paperless“, Text aus Paperless statt eigener Texterkennung; Tags/Dokumenttyp als Hinweis auf die Art).
2. **E-Rechnungen**: XRechnung (XML) und ZUGFeRD/Factur-X (XML im PDF) lesen → Betrag, Datum, Aussteller, Rechnungsnummer strukturiert (auch für Dateien, die direkt in den Eingang kommen – als öffentliche Funktion `paperless::erechnung_lesen` o. ä.; AP6 hängt sie im Eingang ein).
3. **Nicht erreichbar**: kein Fehler, „zuletzt erreicht am …“, späteres Nachholen; Aufgabe erst nach einer Einstellung (Standard 3 Tage).
4. **PSD2** je Konto (Standard aus): Dienst-Adresse, Anwendungs-Kennung und Schlüssel des Nutzers (geheim), Zustimmung über den Browser der Bank (Weiterleitung, der Mensch bestätigt), Gültigkeit (90/180 Tage) mit Aufgabe vor Ablauf, Umsätze/Salden über `auszug::buchen` Herkunft `abruf`. Tests gegen simulierten Dienst.
5. Oberfläche: Reiter Paperless (KI und Automatik), Zeile im Eingang, Abschnitt PSD2 im Konto-Panel.

## S5 · Nebenkosten und KI-Aktionen
1. **Nebenkostenabrechnung** (Art `nebenkosten`, aus dem Eingang oder von Hand): Zeitraum, Zugang, Fläche/Anteil, Posten mit Betrag und Umlageschlüssel, Vorauszahlungen, Ergebnis. Text-PDF → Posten erkennen (Rückfrage/Korrektur im Seitenpanel; KI optional über Aktion „Nebenkostenabrechnung bewerten“).
2. **Bewertung**: Abrechnungsfrist eingehalten?, Einwandfrist bis …, nicht umlagefähige Posten (Liste mit Quelle, Kabel-TV ab 01.07.2024), Plausibilität je m² gegenüber Vergleichswerten (Einstellung mit Quelle und Datum), möglicher Einwandbetrag mit Rechenweg; Aufgabe vor Ablauf der Einwandfrist; **Widerspruch** über `schreiben::entwerfen`.
3. **KI-Aktionen anschließen** (je Schwelle, mit Schwärzen, Budget, Protokoll): Zahlung mit Beleg verknüpfen, Kauf und Fristen anlegen, Bargeld-Ausgabe erfassen, Garantieschein zuordnen, Betriebsausgabe (EÜR) – nur als **Vorschlag** an S2 über eine öffentliche Funktion, Rechnung an Kunden → Forderung (ebenso), Nebenkostenabrechnung bewerten. Die KI rechnet keine Beträge; Beträge kommen aus dem Text und werden gegengeprüft.
4. **Offene Punkte**: Kategorie-Herkunft „ki“ (Schema `v18.sql`: Tabelle neu aufbauen, alte Dateien öffnen), Suche mit Gruppe „Verträge“, Fremdwährungskonten zeigen ihre Währung in Konten/Start (Kern formatiert).
5. Oberfläche: Reiter Nebenkosten (Besitz), Anpassungen auf der Seite KI und Automatik.

## Ergebnis (01.12.2026)

Alle fünf Pakete sind zusammengeführt. Rust-Tests (281), Clippy, 173 Oberflächentests mit Bildvergleich grün; alle 193 Befehle zwischen Oberfläche und Kern gegengeprüft (Namen, Argumente, Registrierung). Abnahmefälle 5, 7, 14, 15, 16 als Tests; 1 und 18 bleiben grün (1 zusätzlich mit Bankabruf).

Beim Zusammenführen eingehängt:
- „Zu erledigen“ kennt Steuermappe, Betriebe/Übergabe, Paperless, PSD2, Nebenkosten (Etiketten, „→“-Sprünge; Bankabruf meldet selbst).
- E-Rechnungen (XRechnung, ZUGFeRD/Factur-X) werden im Eingang für alle Dateien erkannt und als Rechnung abgelegt.
- KI-Aktionen hängen an Dokumenten und Buchungen; bestätigte KI-Vorschläge für Forderungen und Betriebsausgaben übernimmt `betrieb::ki_uebernehmen` (Ausgabe als Verbindlichkeit, wird mit der Zahlung zur EÜR-Ausgabe).
- Eine eigene Ausgangsrechnung wird nur zur Forderung – Besitz und KI fragen dann nicht zusätzlich „Kauf anlegen?“.
- Das WISO-Paket enthält die private Erfassungsliste je Person aus der Steuermappe (dieselben Kennzahlen).
- Neue Paperless-Dokumente frischen alle Ansichten auf; Texte zu FinTS/PSD2 („folgt“) entfernt.

Offen für Schritt 4:
- **Einstellungen ohne Seite**: Viele neue Einstellungen (Steuermappe, Betriebe, FinTS-Zeiträume, Nebenkosten-Vergleichswerte) haben noch keine Oberfläche; der Reiter Einstellungen › Berechnung fehlt.
- Bankabruf und PSD2 nur gegen simulierte Gegenstellen geprüft; photoTAN/chipTAN-Grafik fehlt; PSD2-Feldnamen vor echtem Einsatz gegen die Referenz des Dienstes prüfen; PSD2-Abruf nicht in der gemeinsamen Abruf-Karte.
- Beispielbetriebe ohne eigenes Konto (sonst ändern sich die festgeschriebenen Stände): Vorschau-Ereignisse, Entnahme und Rücklagentopf nur in Tests sichtbar.
- Fehlender Arbeitsanteil zeigt „0,00 € (vorläufig)“ statt „fehlt“.
- Wechselkurse für Fremdwährungskonten; Suche nach Betrieben und Rechnungen.
