# Schritt 5 · Lücken schließen

Ziel: die letzten Funktionen aus den Anforderungen, bevor das Programm auf einem echten PC mit echten Daten getestet wird. Grundlage: `docs/PLAN-SCHRITT-1.md` bis `docs/PLAN-SCHRITT-4.md` und `AGENTS.md`.

## Annahmen (bitte widersprechen, wenn falsch)

| Thema | Festlegung |
|---|---|
| Zwei Geräte | Bleibt wie in Schritt 0 entschieden: ein PC schreibt, ein zweiter kann nur ansehen oder übernehmen (Sperre). Keine Datenbank auf dem NAS. |
| Excel-Exporte | `.xlsx` wird wie eine CSV-Tabelle behandelt (gleiche Profile, gleiche Zuordnung von Spalten); gelesen mit den vorhandenen Bausteinen (`zip`, `quick-xml`), ohne neue Bibliothek. Altes `.xls` (Binärformat): ehrlicher Hinweis „bitte als CSV oder .xlsx exportieren“. |
| Zählerfoto | Texterkennung von Windows (wie bei Belegen); der Stand wird nur übernommen, wenn genau ein plausibler Wert gefunden wird (nicht kleiner als der letzte Stand, Sprung im üblichen Rahmen). Sonst Rückfrage mit Vorschlag. KI nur optional, rechnet nichts. |
| Handy → Eingang | Ein **beobachteter Ordner** (z. B. der Kamera-Upload von OneDrive/Dropbox oder ein Netzwerkordner): neue Dateien werden regelmäßig kopiert, nie verändert oder gelöscht. Paperless bleibt der zweite Weg. Keine eigene Handy-App. |
| Marktrecherche | Bleibt von Hand mit Quelle (Schritt 4). |

## Arbeitspakete

| Paket | Inhalt | Wer |
|---|---|---|
| AP0 | Schema-Plätze v24–v27, Modul `ordner`, Dokumentart „Foto eines Zählerstands“ mit Haken `energie::dokument_abgelegt`, Plätze in Einstellungen und `lib.rs` | Zusammenführung |
| U1 | **Excel-Exporte** (`.xlsx`) im Import: Tabelle lesen (Text, Zahl, Datum als Seriennummer, gemeinsame Zeichenketten, mehrere Blätter → das mit Umsätzen), dann wie CSV | Unteragent (Fable) |
| U2 | **Zählerstand per Foto**: im Eingang (Art „Foto eines Zählerstands“) und direkt beim Zähler („Foto ablesen“); Zähler erkennen (Zählernummer im Bild, sonst Rückfrage), Stand lesen, Plausibilität, Foto als Beleg der Ablesung | Unteragent (Opus) |
| U3 | **Beobachteter Ordner**: Einstellung Ordner + Abstand, nur neue Dateien (seit Einschalten), je Datei einmal (Prüfsumme), über `eingang::aufnehmen_mit` (Quelle „ordner“), Stand im Eingang, Faden wie Paperless (nie unter der Haushaltssperre lesen) | Unteragent (Fable) |
| U4 | **Kleinigkeiten**: `sicherung.automatisch`, `ki.zeitlimit_sekunden`, `psd2.erinnern_tage_vorher` an ihrem Ort änderbar; „Notwendige Budgets“ als Mehrfachauswahl mit Kategorienamen; „Wirkung messen“ beziffert wegfallende Raten bei Sondertilgung/Ablösen | Unteragent (Opus) |
| AP6 | Zusammenführen, Prüfen, Push | Zusammenführung |

## Wem welche Datei gehört

| | U1 Excel | U2 Zählerfoto | U3 Ordner | U4 Kleinigkeiten |
|---|---|---|---|---|
| Kern | `import/` (neu `import/xlsx.rs`), `import.rs` nur Dateityp-Weiche | `energie.rs`, `energie/` (neu) | `ordner.rs` (+ Ordner) | `einstellungen/` (Seite, Orte), `sicherung.rs`, `ki/` nur Zeitlimit-Eingabe, `psd2.rs` nur Einstellung, `plan/` nur Budgets-Einstellung, `vertraege/massnahmen.rs` |
| Schema | `v24.sql` | `v25.sql` | `v26.sql` | `v27.sql` |
| Befehle/Vertrag/Vorschau | `befehle/import*`, `vertrag.ts`-Teil Import nur falls nötig | `befehle/besitz.rs` (Energie), `vertrag/besitz.ts`, `vorschau/besitz.ts` | `befehle/ordner.rs`, `vertrag/ordner.ts`, `vorschau/ordner.ts`, `vorschau_daten/ordner.rs` | jeweils die Befehlsdateien der berührten Bereiche |
| Oberfläche | Import-Ansicht nur Hinweise/Dateiauswahl (`.xlsx` zulassen) | `app/src/besitz/Energie*` | neuer Ordner `app/src/ordner/` (Karte im Eingang `OrdnerStand.tsx`, Einstellungen-Abschnitt) – Einbindung im Bericht beschreiben | `app/src/einstellungen/`, `seiten/Sicherung.tsx`, `seiten/Ki.tsx`, `app/src/psd2/`, `app/src/vertraege/Massnahmen.tsx` |
| Markierte Plätze | Blöcke U1 | Blöcke U2 | Blöcke U3 (Faden in `src-tauri/src/lib.rs` erlaubt) | Blöcke U4 |

**Nicht ändern** (AP0/AP6): `datei.rs`, `aufgaben.rs`, `eingang.rs`, `dokumente.rs`, `erfassen/zu_erledigen.rs`, `beispiel/mod.rs`, `vorschau_daten/mod.rs`, `vertrag.ts`, `vorschau.ts`, `App.tsx`, `seiten/Eingang.tsx`, Bilder anderer Pakete.

## Ergebnis (01.12.2026)

Alle vier Pakete sind zusammengeführt. Rust-Tests, Clippy, 255 Oberflächentests mit Bildvergleich grün; 238 Befehle zwischen Oberfläche und Kern gegengeprüft.

- **Excel-Exporte** (`.xlsx`) laufen durch dieselben Profile, Zuordnungen, Dubletten- und Saldenprüfung wie CSV; Rechenreste aus Excel werden genaue Cent.
- **Zählerstand per Foto** im Eingang und beim Zähler („Foto ablesen“), mit Plausibilität, Aufnahmedatum aus dem Foto und Rückfrage, wenn nicht eindeutig.
- **Beobachteter Ordner** (KI und Automatik › Ordner, Zeile im Eingang): neue Dateien kommen von selbst in den Eingang, der Ordner wird nie verändert.
- **Kleinigkeiten**: alle Einstellungen an ihrem Ort änderbar (ein Test prüft jede), „Notwendige Budgets“ als Auswahl mit Kategorienamen, „Wirkung messen“ beziffert wegfallende Raten und eingesparte Zinsen bei Sondertilgung, Ablösen und Umschulden.

Offen (braucht den echten PC): Texterkennung echter Zählerfotos, Ordnerdialog und Netzlaufwerk unter Windows, echte Excel-Exporte der eigenen Banken. Die KI bekommt bei Fotos nur den erkannten Text, nicht das Bild.
