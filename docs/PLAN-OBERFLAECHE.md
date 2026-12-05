# Oberfläche nach der Vorlage KITTEN

Ziel: Das Programm wird übersichtlicher, ohne dass sich Fachlogik, Rechnen oder Daten ändern. Grundlage: UI/UX-Review vom 01.12.2026 und die Vorlage KITTEN (Kopfleiste, gruppierte Seitenleiste, aufklappbare Abschnitte, „?“-Hilfen, Dialoge). Regeln: `AGENTS.md` › Gestaltung (neu gefasst), Entscheidungen: `docs/ENTSCHEIDUNGEN.md` › „Oberfläche nach der Vorlage KITTEN“.

## Was schon steht (V1 Gerüst, V2 Bausteine)

| Baustein | Datei | Benutzen so |
|---|---|---|
| Kopfleiste | `teile/Kopfleiste.tsx` | fest; nichts tun |
| Seitenleiste mit Menügruppen | `teile/Seitenleiste.tsx`, `bereiche.ts` (`MENUE`) | Unterseite = Seite + Teil (früher Reiter) |
| Teil einer Seite | `unterseite.ts` → `const [teil, wechseln] = useUnterseite(NAMEN, verfuegbar, anfang?)` | ersetzt `useState(startReiter…)` + `<Reiter>`; `wechseln('Wächter')` führt die Leiste mit |
| Dialog (Popup) | `teile/Dialog.tsx` (`titel`, `untertitel`, `breite: schmal/mittel/breit`, `fuss`, `merkmale`) | Bearbeiten, Anlegen, Einstellungen, Rechenweg, tiefe Ansichten. Hauptknopf (rot) und „Abbrechen“ in `fuss` |
| Seitenpanel | `teile/Seitenpanel.tsx` | öffnet jetzt als Dialog (`breite`, `fuss`, `untertitel` möglich); `data-seitenpanel` bleibt |
| Aufklappbarer Abschnitt | `teile/Abschnitt.tsx` (`titel`, `merken`, `offen`, `status`, `rechts`, `kurz`, `aktionen`, `flach`) | lange Seiten: Kopfzeile „▸ Titel · Pille · Kennzahl“; höchstens zwei am Anfang offen |
| „?“-Hilfe | `teile/Hilfe.tsx` (`titel`, Kinder = Text) | Erklärsätze, die heute dauernd auf der Seite stehen |
| Kennzahl-Kachel | `teile/Kennzahl.tsx` (`titel`, `wert`, `schluessel`, `untertitel`, `hilfe`, `onRechenweg`, `marke`, `ton`) | ersetzt `div.karte.kennzahl` + Knopf „Wie gerechnet?“; der Wert ist der Knopf |
| Sortierbare Tabelle | `teile/Sortieren.tsx` (`useSortierung`, `SortKopf`) | Kopf grau, Zeilen dicht; sortiert nur Reihenfolge (Text, Datum, `cent`) |
| Kontext in der Kopfleiste | `teile/ImKopf.tsx` (`<ImKopf>`, `kontextLesen/kontextSetzen`) | Monat, Person, Betrieb, Jahr der Seite oben statt eigener Filterzeile |
| Knopfstufen | CSS | `knopf--haupt` (rot, genau einer je Seite/Dialog), `knopf--dunkel` ist jetzt umrandet-fett (zweite Stufe), `knopf` normal |
| Felder | CSS | `.eingabe`, `.auswahl` getönt (`--flaeche-feld`); Knöpfe `--flaeche-knopf` |

Tests: Helfer `unterseite(page, name)` und `gruppeOeffnen(page, kennung)` in `tests/ui/hilfen.ts`. Frühere `getByRole('tab')` sind schon umgestellt. Klicks in die Liste, während ein Dialog offen ist, gehen nicht mehr – vorher `Escape`.

## Regeln für jede Seite

1. Kopf = Überschrift kommt aus dem Rahmen (Gruppe + Unterseite). Auf der Seite höchstens eine Zeile mit Aktionen, davon **eine** rot.
2. Kennzahlen als `<Kennzahl>`; der Rechenweg öffnet als Dialog beim Klick auf den Wert.
3. Lange Inhalte in `<Abschnitt>`; zu zeigt die Kurzzeile mit Status und Kennzahl. Wichtiges oben offen, der Rest zu.
4. Erklärsätze hinter `<Hilfe>` an der Beschriftung, außer sie sind die eigentliche Botschaft (Warnung, „vorläufig“, Fehler – die bleiben sichtbar).
5. Formulare ab drei Feldern und jede Einstellung im Dialog; Hauptknopf und „Abbrechen“ in der Fußleiste.
6. Reiter innerhalb einer Seite nur als kleiner Umschalter (z. B. „nach Art / Liste“); keine zweite Reiter-Ebene.
7. Tabellen dicht, Kopf hinterlegt; sortierbar, wo man sucht (Name, Datum, Betrag, Frist). Über der Tabelle: „Zeile anklicken öffnet …“ (`.karte__hinweis`).
8. Ehrlichkeit bleibt: „vorläufig“, Lücken, Fehler sichtbar, nie hinter „?“.
9. Keine Zahl in der Oberfläche rechnen oder formatieren; Texte kommen fertig aus dem Kern. Kern nur ändern, wenn ein Text gekürzt oder verschoben werden muss (dann `vertrag/*.ts` und `befehle/*.rs` im selben Schritt).

## Pakete

| Paket | Inhalt | Port |
|---|---|---|
| V3 Start und Eingang | Start: „Was braucht Aufmerksamkeit? (n)“ als kompakte Liste (Prio, Titel, Frist; aufklappen zeigt Text und Knöpfe; nur der erste offen), vier Kacheln oben (Auf allen Konten, Frei bis Eingang, Diesen Monat übrig, Offene Fristen – nur was der Kern liefert; fehlt eine Zahl, keine erfinden), Konten rechts kompakt. Eingang: Zeile „Quellen“ (Bankabruf, Paperless, Ordner) mit Status-Pillen, Einzelheiten aufklappbar; Rückfrage „Was ist das?“ mit den häufigsten Arten + „Weitere …“; Dokumentliste dicht. „+ Neu“-Dialog und Suche im neuen Dialog-Stil. | 1431 |
| V4 Geld und Plan | Konten (Tabelle sortierbar, Konto im Dialog, Umrechnung), Buchungen volle Breite, Filter Monat/Person in die Kopfleiste (`<ImKopf>`, Wert teilen mit Monatsblatt), übrige Filter hinter „Filter ▾“, Buchung öffnet Detail-Dialog (Kategorie, Aufteilen, Regel); Vorschau; Monatsabschluss in Abschnitten. Plan: Monatsblatt mit aufklappbaren Gruppen (Einnahmen, Feste Ausgaben, Budgets, Umbuchungen) mit Summenzeile, erledigte Zeilen zu; Rücklagen, Was wäre wenn, Ziele mit Kennzahl-Kacheln und Dialogen. | 1432 |
| V5 Verträge, Besitz, Steuern | Vertragsdetail: Liste links bleibt, rechts Kopf + Kennzahlen + je Abschnitt eine Zeile (Varianten, frei werdende Rate, Zahlungen, Tilgungsplan, Fristen, Stammdaten) aufklappbar; Bearbeiten und Varianten rechnen im Dialog; Vergleichen, Maßnahmen, Wächter, Erstattungen entsprechend. Besitz: Tabellen dicht und nach Frist sortierbar, Energie-Zähler als aufklappbare Karten, Nebenkosten in Abschnitten. Steuern: Steuermappe Person/Jahr in die Kopfleiste; Betriebe: Betrieb und Jahr in die Kopfleiste, Journal/Forderungen/Anlagen/Rücklage als Abschnitte statt dritter Reiter-Ebene; Übergabe an WISO. | 1433 |
| V6 System | Gruppe System neu ordnen (in `bereiche.ts`, nur Gruppe „system“ und `HILFE`): KI und Automatik (Automatik, Protokoll), **Anbindungen** (KI-Anbindung und Kosten, Paperless, Ordner, Bank: FinTS-Produktnummer; je Konto weiter im Konto-Dialog), Haushalt, Konten und Banken, Kategorien und Regeln, Berechnung (70 Werte in aufklappbaren Gruppen, Ändern im Dialog), Daten und Sicherung (inkl. Notfall). Alte Adressen und Sprünge aus dem Kern (`?seite=ki&reiter=paperless`, `…&reiter=ordner`, `anbindung-und-kosten`) müssen weiter zum richtigen Ort führen (Weiterleitung in `bereiche.ts`/`unterseite.ts` oder Kern-Texte anpassen). Darstellung liegt im Haushaltsmenü (Dialog) – `einstellungen/Darstellung.tsx` dafür ohne eigene Karte/Spalten. Neue Seite **Hilfe** (`seiten/Hilfe.tsx`, in `App.tsx` statt Platzhalter): kurze Fragen und Antworten in Abschnitten (Bedienung, Daten und Sicherheit, „Was heißt vorläufig?“, Tastatur), keine Fantasiezahlen. Gestaltungstests in `regeln.spec.ts` um neue Regeln ergänzen: höchstens ein roter Knopf je Seite **und je Dialog**, keine schwarz gefüllten Knöpfe, Eingabefelder getönt, keine Reiter-Zeile als oberste Ebene. | 1434 |
| V7 Abnahme | Zusammenführen, alle Bilder neu, Durchgang hell/dunkel/900 px/Tastatur | Zusammenführung |

## Wem welche Datei gehört

| Paket | Dateien |
|---|---|
| V3 | `seiten/Start.tsx`, `seiten/Eingang.tsx`, `teile/ZuErledigen.tsx`, `teile/NeuDialog.tsx`, `teile/Suche.tsx`, `teile/ImportZuordnung.tsx`, `aufgaben/`, `eingang/`, `import/`, `bankabruf/Abruf.tsx`, `bankabruf/AbrufDialog.tsx`, `paperless/PaperlessStand.tsx`, `ordner/OrdnerStand.tsx`; Tests `aufgaben`, `eingang`, `import`, `energie-foto` (nur Eingang-Teil) |
| V4 | `seiten/Geld.tsx`, `Konten.tsx`, `Buchungen.tsx`, `Vorschau.tsx`, `Monatsabschluss.tsx`, `seiten/Plan.tsx`, `buchungen/`, `abschluss/`, `kurse/`, `plan/`; Tests `buchungen`, `abschluss`, `plan`, `kurse` |
| V5 | `seiten/Vertraege.tsx`, `Besitz.tsx`, `Steuern.tsx`, `vertraege/`, `besitz/`, `nebenkosten/`, `steuern/`, `steuermappe/`, `betrieb/`, `teile/SchreibenEntwurf.tsx`; Tests `vertraege`, `besitz`, `nebenkosten`, `steuermappe`, `betrieb`, `kleinigkeiten`, `energie-foto` (Besitz-Teil) |
| V6 | `seiten/Ki.tsx`, `Einstellungen.tsx`, `KontenUndBanken.tsx`, `KategorienUndRegeln.tsx`, `Sicherung.tsx`, neu `seiten/Hilfe.tsx`, `ki/`, `einstellungen/`, `paperless/PaperlessEinstellungen.tsx`, `ordner/OrdnerEinstellungen.tsx`, `bankabruf/Bankzugang.tsx`, `psd2/`, `notfall/`; in `bereiche.ts` nur Gruppe „system“, `HILFE` und Weiterleitungen alter Adressen; `App.tsx` nur die Zeile der Hilfe-Seite; Kern nur `einstellungen/orte.rs`-Texte, falls Orte umziehen; Tests `ki`, `einstellungen`, `paperless`, `ordner`, `bankabruf`, `notfall`, `regeln` |
| Zusammenführung | `App.tsx` (sonst), `teile/Kopfleiste.tsx`, `teile/Seitenleiste.tsx`, `teile/Dialog.tsx`, `teile/Abschnitt.tsx`, `teile/Hilfe.tsx`, `teile/Kennzahl.tsx`, `teile/Sortieren.tsx`, `teile/ImKopf.tsx`, `teile/Seitenpanel.tsx`, `teile/Rechenweg.tsx`, `unterseite.ts`, `stil/`, `tests/ui/hilfen.ts`, `bedienung.spec.ts`, `bilder.spec.ts` |

Braucht ein Paket eine Änderung an einem gemeinsamen Baustein: nur kleine, rein ergänzende Änderung (neue Eigenschaft mit Standard, der das bisherige Verhalten behält) und im Bericht nennen. CSS für die eigene Seite in der eigenen CSS-Datei des Ordners.
